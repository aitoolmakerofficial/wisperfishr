//! `DictationController`: the single entry point for commands (Art. 4.1, 4.3).
//!
//! Owns the session state and the session transcript (source of truth), loads models,
//! starts/stops sessions and publishes everything that happens to the bus.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Instant;

use crate::core::bus::EventBus;
use crate::core::error::CoreError;
use crate::core::events::{Command, Event};
use crate::core::interfaces::{PostProcessProvider, SttProvider, VadProvider};
use crate::core::types::{Phrase, Settings};

use super::session::Session;
use super::stages::{self, RecIn, SegmenterParts, StageOut};
use super::ProviderFactory;

enum Inbox {
    Command(Command),
    Stage(StageOut),
    ModelsLoaded { result: Result<Engines, CoreError>, secs: f32 },
}

struct Engines {
    stt: Box<dyn SttProvider>,
    vad: Box<dyn VadProvider>,
    chain: Vec<Box<dyn PostProcessProvider>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Idle,
    Recording,
    Finishing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Models {
    NotLoaded,
    Loading,
    Ready,
    Failed,
}

struct Controller {
    settings: Settings,
    factory: ProviderFactory,
    bus: EventBus,
    inbox: Sender<Inbox>,

    state: State,
    models: Models,
    /// Resampler + VAD while idle; moved into the segmenter during a session.
    parts: Option<SegmenterParts>,
    session: Option<Session>,
    /// Input of the long-lived recognizer thread (exists while models are loaded).
    recognizer: Option<Sender<RecIn>>,
    transcript: String,
    /// A reload was requested while loading; run it when the current load finishes.
    reload_pending: bool,
}

/// Start the controller thread.
/// On start it publishes the settings and device list, then loads the models.
///
/// `commands` is the receiving end of a `CommandSender::channel()` created by the caller, so
/// listeners can hold a `CommandSender` before the controller starts publishing.
pub fn spawn(
    settings: Settings,
    factory: ProviderFactory,
    bus: EventBus,
    commands: Receiver<Command>,
) -> std::io::Result<()> {
    let (inbox_tx, inbox_rx) = mpsc::channel();

    let forward = inbox_tx.clone();
    thread::Builder::new().name("commands".into()).spawn(move || {
        for cmd in commands {
            if forward.send(Inbox::Command(cmd)).is_err() {
                return;
            }
        }
    })?;

    let mut c = Controller {
        settings,
        factory,
        bus,
        inbox: inbox_tx,
        state: State::Idle,
        models: Models::NotLoaded,
        parts: None,
        session: None,
        recognizer: None,
        transcript: String::new(),
        reload_pending: false,
    };
    thread::Builder::new().name("dictation".into()).spawn(move || {
        c.bus.publish(Event::SettingsChanged(c.settings.clone()));
        c.bus.publish(Event::Devices((c.factory.list_devices)()));
        c.reload_models();
        c.run(inbox_rx);
    })?;
    Ok(())
}

impl Controller {
    fn run(&mut self, inbox: Receiver<Inbox>) {
        for msg in inbox {
            match msg {
                Inbox::Command(cmd) => self.on_command(cmd),
                Inbox::Stage(StageOut::Phrase(p)) => self.on_phrase(p),
                Inbox::Stage(StageOut::SessionEnded) => self.on_session_ended(),
                Inbox::ModelsLoaded { result, secs } => self.on_models_loaded(result, secs),
            }
        }
    }

    fn on_command(&mut self, cmd: Command) {
        match cmd {
            Command::Start => self.start(),
            Command::Stop => self.stop(),
            Command::Toggle => match self.state {
                State::Idle => self.start(),
                State::Recording => self.stop(),
                State::Finishing => {}
            },
            Command::Clear => {
                if self.state == State::Idle {
                    self.clear();
                }
            }
            Command::ReloadModels => self.reload_models(),
            Command::DownloadModels => {
                let jobs = self.settings.missing_downloads();
                if !jobs.is_empty() {
                    self.bus.publish(Event::DownloadApproved(jobs));
                }
            }
            Command::CopyTranscript => {
                self.bus.publish(Event::CopyRequested { transcript: self.transcript.clone() });
            }
            Command::RefreshDevices => {
                self.bus.publish(Event::Devices((self.factory.list_devices)()));
            }
            Command::ApplySettings(s) => self.apply_settings(s),
        }
    }

    fn error(&self, msg: impl Into<String>) {
        self.bus.publish(Event::Error(msg.into()));
    }

    fn clear(&mut self) {
        self.transcript.clear();
        self.bus.publish(Event::TranscriptCleared);
    }

    fn start(&mut self) {
        if self.state != State::Idle {
            return;
        }
        if self.models != Models::Ready {
            return self.error("models are not loaded");
        }
        let (Some(parts), Some(recognizer)) = (self.parts.take(), self.recognizer.clone()) else {
            return self.error("pipeline is not ready; reload models");
        };
        if self.settings.ui.clear_on_start {
            self.clear();
        }
        let capture = match (self.factory.capture)(&self.settings) {
            Ok(c) => c,
            Err(e) => {
                self.parts = Some(parts);
                return self.error(e.to_string());
            }
        };
        match Session::start(capture, parts, recognizer, self.bus.clone()) {
            Ok((session, info)) => {
                self.session = Some(session);
                self.state = State::Recording;
                self.bus.publish(Event::SessionStarted(info));
            }
            Err((e, parts)) => {
                self.parts = parts;
                if self.parts.is_none() {
                    self.models = Models::NotLoaded;
                }
                self.error(e.to_string());
            }
        }
    }

    fn stop(&mut self) {
        if self.state != State::Recording {
            return;
        }
        if let Some(s) = self.session.as_mut() {
            s.stop();
        }
        self.state = State::Finishing;
        self.bus.publish(Event::SessionFinishing);
    }

    fn on_phrase(&mut self, p: Phrase) {
        if !self.transcript.is_empty() {
            self.transcript.push(' ');
        }
        self.transcript.push_str(&p.text);
        self.bus.publish(Event::PhraseReady(p));
    }

    fn on_session_ended(&mut self) {
        if let Some(session) = self.session.take() {
            self.parts = session.finish();
            if self.parts.is_none() {
                self.models = Models::NotLoaded;
                self.error("segmenter crashed; reload models");
            }
        }
        self.state = State::Idle;
        self.bus.publish(Event::SessionStopped { transcript: self.transcript.clone() });
    }

    fn reload_models(&mut self) {
        if self.state != State::Idle {
            return self.error("stop recording before reloading models");
        }
        if self.models == Models::Loading {
            self.reload_pending = true;
            return;
        }
        // Dropping the recognizer input ends the old recognizer and post-processing threads.
        self.recognizer = None;
        self.parts = None;
        self.models = Models::Loading;
        self.bus.publish(Event::ModelsLoading);

        // Load on a separate thread so commands keep flowing (Art. 5.3).
        let settings = self.settings.clone();
        let (make_vad, make_stt, make_post) = (
            self.factory.vad.clone(),
            self.factory.stt.clone(),
            self.factory.postprocess.clone(),
        );
        let inbox = self.inbox.clone();
        let spawned = thread::Builder::new().name("model-loader".into()).spawn(move || {
            let t = Instant::now();
            let result = (|| {
                let vad = make_vad(&settings)?;
                let stt = make_stt(&settings)?;
                let chain = make_post(&settings)?;
                Ok(Engines { stt, vad, chain })
            })();
            let _ = inbox.send(Inbox::ModelsLoaded { result, secs: t.elapsed().as_secs_f32() });
        });
        if let Err(e) = spawned {
            self.models = Models::Failed;
            self.bus.publish(Event::ModelsFailed(e.to_string()));
        }
    }

    fn on_models_loaded(&mut self, result: Result<Engines, CoreError>, secs: f32) {
        self.models = Models::NotLoaded;
        if std::mem::take(&mut self.reload_pending) {
            // Settings changed during loading: discard this result and load again.
            return self.reload_models();
        }
        let engines = match result {
            Ok(e) => e,
            Err(e) => {
                self.models = Models::Failed;
                self.bus.publish(Event::ModelsFailed(e.to_string()));
                let jobs = self.settings.missing_downloads();
                if !jobs.is_empty() {
                    self.bus.publish(Event::DownloadOffer(jobs));
                }
                return;
            }
        };
        let mut engine = engines.stt.name().to_owned();
        if !engines.chain.is_empty() {
            let names: Vec<&str> = engines.chain.iter().map(|p| p.name()).collect();
            engine.push_str(&format!(" → {}", names.join(" → ")));
        }
        let (rec_tx, rec_rx) = mpsc::channel();
        let (post_tx, post_rx) = mpsc::channel();
        let (out_tx, out_rx) = mpsc::channel();

        let spawned = stages::spawn_postprocess(engines.chain, post_rx, out_tx)
            .and_then(|_| stages::spawn_recognizer(engines.stt, rec_rx, post_tx, self.bus.clone()));
        if let Err(e) = spawned {
            self.models = Models::Failed;
            self.bus.publish(Event::ModelsFailed(e.to_string()));
            return;
        }
        // Forward stage output into the controller inbox.
        let inbox = self.inbox.clone();
        let forwarded = thread::Builder::new().name("stage-out".into()).spawn(move || {
            for msg in out_rx {
                if inbox.send(Inbox::Stage(msg)).is_err() {
                    return;
                }
            }
        });
        if let Err(e) = forwarded {
            self.models = Models::Failed;
            self.bus.publish(Event::ModelsFailed(e.to_string()));
            return;
        }

        self.recognizer = Some(rec_tx);
        self.parts = Some(((self.factory.resampler)(), engines.vad));
        self.models = Models::Ready;
        self.bus.publish(Event::ModelsReady { engine, load_secs: secs });
    }

    fn apply_settings(&mut self, new: Settings) {
        let reload = new.stt != self.settings.stt
            || new.vad != self.settings.vad
            || new.postprocess != self.settings.postprocess;
        self.settings = new;
        self.bus.publish(Event::SettingsChanged(self.settings.clone()));
        if reload {
            self.reload_models();
        }
    }
}
