//! `DictationController`: the single entry point for commands (Art. 4.1, 4.3).
//!
//! Owns the session state and the session transcript (source of truth), loads models,
//! starts/stops sessions and publishes everything that happens to the bus.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::core::bus::EventBus;
use crate::core::error::CoreError;
use crate::core::events::{Command, Event};
use crate::core::interfaces::{PostProcessProvider, SttProvider, VadProvider};
use crate::core::paragraphs::Paragrapher;
use crate::core::types::{ActiveDevice, ParagraphSettings, Phrase, Settings};

use super::devices;
use super::session::Session;
use super::stages::{self, LoadStt, PostIn, RecIn, SegmenterParts, StageOut};
use super::ProviderFactory;

enum Inbox {
    Command(Command),
    Stage(StageOut),
    ModelsLoaded { result: Result<Engines, CoreError>, secs: f32 },
    /// The recognizer finished loading the STT model after a wake.
    SttWoke { result: Result<String, CoreError>, secs: f32 },
    /// Time to look for connected or disconnected input devices.
    DevicesTick,
    /// Result of the LLM processing of the transcript.
    Processing(Event),
}

/// How often input devices are listed while idle (cpal has no plug-in notifications).
const DEVICE_POLL: Duration = if cfg!(test) { Duration::from_millis(50) } else { Duration::from_secs(2) };

/// One second of `unload_after_secs`; short in tests.
const SECOND: Duration = if cfg!(test) { Duration::from_millis(20) } else { Duration::from_secs(1) };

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
    /// The transcript is being rewritten by an LLM profile after Stop.
    Processing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Models {
    NotLoaded,
    Loading,
    Ready,
    /// STT unloaded after idle time; VAD, resampler and post-processing stay loaded.
    Sleeping,
    /// A recording started while sleeping; the recognizer is loading the STT model.
    Waking,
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
    /// Input of the long-lived recognizer thread (exists while models are loaded and awake).
    recognizer: Option<Sender<RecIn>>,
    /// Input of the post-processing thread; outlives the recognizer while sleeping.
    post: Option<Sender<PostIn>>,
    /// Since when the pipeline has been idle with the STT model loaded.
    idle_since: Instant,
    transcript: String,
    /// Paragraph rule of the current recording.
    paragrapher: Paragrapher,
    /// The text the LLM made of `transcript`; shown and copied instead of it.
    processed: Option<String>,
    /// Cancel during a recording: queued segments are skipped, late phrases dropped and the
    /// session ends without LLM processing and without auto-copy.
    cancelled: bool,
    discard: Arc<AtomicBool>,
    /// A reload was requested while loading; run it when the current load finishes.
    reload_pending: bool,
    /// Settings that need a reload changed during a recording; reload when it ends.
    reload_after_session: bool,
    /// Last published input devices and the device the next recording uses.
    devices: Vec<String>,
    active: ActiveDevice,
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

    let results = bus.subscribe();
    let processing = inbox_tx.clone();
    thread::Builder::new().name("processing-results".into()).spawn(move || {
        for ev in results {
            let wanted = matches!(
                ev,
                Event::ProcessingFinished { .. } | Event::ProcessingFailed(_) | Event::ProcessingCancelled
            );
            if wanted && processing.send(Inbox::Processing(ev)).is_err() {
                return;
            }
        }
    })?;

    let tick = inbox_tx.clone();
    thread::Builder::new().name("device-poll".into()).spawn(move || loop {
        thread::sleep(DEVICE_POLL);
        if tick.send(Inbox::DevicesTick).is_err() {
            return;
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
        post: None,
        idle_since: Instant::now(),
        transcript: String::new(),
        paragrapher: Paragrapher::new(&ParagraphSettings::default(), false),
        processed: None,
        cancelled: false,
        discard: Arc::new(AtomicBool::new(false)),
        reload_pending: false,
        reload_after_session: false,
        devices: Vec::new(),
        active: ActiveDevice::default(),
    };
    thread::Builder::new().name("dictation".into()).spawn(move || {
        c.bus.publish(Event::SettingsChanged(c.settings.clone()));
        c.refresh_devices(true);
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
                Inbox::SttWoke { result, secs } => self.on_stt_woke(result, secs),
                // During a session the device is fixed; changes show up after it ends.
                Inbox::DevicesTick if self.state == State::Idle => {
                    self.refresh_devices(false);
                    self.sleep_when_idle();
                }
                Inbox::DevicesTick => {}
                Inbox::Processing(ev) => self.on_processing_result(ev),
            }
        }
    }

    fn on_command(&mut self, cmd: Command) {
        match cmd {
            Command::Start => self.start(),
            Command::Stop => self.stop(),
            Command::Toggle => match self.state {
                State::Idle | State::Processing => self.start(),
                State::Recording => self.stop(),
                State::Finishing => {}
            },
            Command::Cancel => self.cancel(),
            Command::Clear => {
                if self.state == State::Idle {
                    self.clear();
                }
            }
            Command::ReloadModels => self.reload_models(),
            Command::DownloadModels(model) => {
                let jobs = self.factory.models.install_jobs(&self.settings.models.root, &model);
                if !jobs.is_empty() {
                    self.bus.publish(Event::DownloadApproved(jobs));
                }
            }
            Command::CopyTranscript => {
                self.bus.publish(Event::CopyRequested { transcript: self.shown().to_owned() });
            }
            Command::RefreshDevices => self.refresh_devices(true),
            Command::CancelDownload => self.bus.publish(Event::DownloadCancelRequested),
            Command::VerifyModel(id) => {
                self.bus.publish(Event::VerifyRequested { id, root: self.settings.models.root.clone() });
            }
            Command::ApplySettings(s) => self.apply_settings(s),
        }
    }

    /// Lists input devices, picks the one for the next recording and publishes both when
    /// anything changed (or always, when `force`).
    fn refresh_devices(&mut self, force: bool) {
        let names = (self.factory.list_devices)();
        let c = &self.settings.capture;
        let active = devices::resolve(&c.favorite_device, &c.device, &names);
        if force || names != self.devices || active != self.active {
            self.devices = names.clone();
            self.active = active.clone();
            self.bus.publish(Event::Devices { names, active });
        }
    }

    fn publish_catalog(&self) {
        self.bus.publish(Event::Catalog(self.factory.models.catalog_status(&self.settings.models.root)));
    }

    fn error(&self, e: CoreError) {
        self.bus.publish(Event::Error(e));
    }

    fn clear(&mut self) {
        self.transcript.clear();
        self.processed = None;
        self.bus.publish(Event::TranscriptCleared);
    }

    fn shown(&self) -> &str {
        self.processed.as_deref().unwrap_or(&self.transcript)
    }

    fn start(&mut self) {
        if self.state == State::Processing {
            if self.settings.llm.block_recording {
                return;
            }
            self.bus.publish(Event::ProcessingCancelRequested);
            self.state = State::Idle;
        }
        if self.state != State::Idle {
            return;
        }
        if self.models == Models::Sleeping {
            self.wake();
        }
        if !matches!(self.models, Models::Ready | Models::Waking) {
            return self.error(CoreError::ModelsNotLoaded);
        }
        let (Some(parts), Some(recognizer)) = (self.parts.take(), self.recognizer.clone()) else {
            return self.error(CoreError::PipelineNotReady);
        };
        if self.settings.ui.clear_on_start {
            self.clear();
        }
        // Favorite, then current, then system default, from a fresh device list.
        self.refresh_devices(false);
        let mut session_settings = self.settings.clone();
        session_settings.capture.device = self.active.name.clone();
        let capture = match (self.factory.capture)(&session_settings) {
            Ok(c) => c,
            Err(e) => {
                self.parts = Some(parts);
                return self.error(e);
            }
        };
        self.processed = None;
        self.cancelled = false;
        self.paragrapher = Paragrapher::new(&self.settings.ui.paragraphs, !self.transcript.is_empty());
        self.discard.store(false, Ordering::Relaxed);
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
                self.error(e);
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

    /// Cancel hotkey: a recording ends without its tail, processing is aborted; nothing is
    /// copied automatically in either case.
    fn cancel(&mut self) {
        match self.state {
            State::Recording | State::Finishing => {
                self.cancelled = true;
                self.discard.store(true, Ordering::Relaxed);
                if self.state == State::Recording {
                    if let Some(s) = self.session.as_mut() {
                        s.stop();
                    }
                    self.state = State::Finishing;
                    self.bus.publish(Event::SessionFinishing);
                }
            }
            State::Processing => self.bus.publish(Event::ProcessingCancelRequested),
            State::Idle => {}
        }
    }

    fn on_phrase(&mut self, p: Phrase) {
        if self.cancelled {
            return;
        }
        let appended = self.paragrapher.append(&self.transcript, &p);
        self.transcript.push_str(&appended);
        self.bus.publish(Event::PhraseReady { phrase: p, appended });
    }

    fn on_session_ended(&mut self) {
        if let Some(session) = self.session.take() {
            self.parts = session.finish();
            if self.parts.is_none() {
                self.models = Models::NotLoaded;
                self.error(CoreError::SegmenterCrashed);
            }
        }
        self.state = State::Idle;
        self.idle_since = Instant::now();
        self.discard.store(false, Ordering::Relaxed);
        self.bus.publish(Event::SessionStopped { transcript: self.transcript.clone() });
        let cancelled = std::mem::take(&mut self.cancelled);
        if !cancelled && self.settings.llm.enabled && !self.transcript.trim().is_empty() {
            self.state = State::Processing;
            self.bus.publish(Event::ProcessingRequested {
                transcript: self.transcript.clone(),
                language: self.settings.expected_language.clone(),
                profile: self.settings.llm.profile.clone(),
            });
        } else if !cancelled {
            self.bus.publish(Event::PipelineFinished { text: self.transcript.clone() });
        }
        self.refresh_devices(false);
        if self.state == State::Idle && std::mem::take(&mut self.reload_after_session) {
            self.reload_models();
        }
    }

    fn on_processing_result(&mut self, ev: Event) {
        if self.state != State::Processing {
            return;
        }
        self.state = State::Idle;
        self.idle_since = Instant::now();
        if let Event::ProcessingFinished { text } = ev {
            self.processed = Some(text.clone());
            self.bus.publish(Event::PipelineFinished { text });
        }
        if std::mem::take(&mut self.reload_after_session) {
            self.reload_models();
        }
    }

    fn reload_models(&mut self) {
        if self.state != State::Idle {
            return self.error(CoreError::BusyRecording);
        }
        if self.models == Models::Loading {
            self.reload_pending = true;
            return;
        }
        // Dropping the recognizer input ends the old recognizer and post-processing threads.
        self.recognizer = None;
        self.post = None;
        self.parts = None;
        self.models = Models::Loading;
        self.publish_catalog();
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
            self.bus.publish(Event::ModelsFailed { error: e.into(), files_missing: false });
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
            Err(e) => return self.load_failed(e),
        };
        let mut engine = engines.stt.name().to_owned();
        if !engines.chain.is_empty() {
            let names: Vec<&str> = engines.chain.iter().map(|p| p.name()).collect();
            engine.push_str(&format!(" → {}", names.join(" → ")));
        }
        let (rec_tx, rec_rx) = mpsc::channel();
        let (post_tx, post_rx) = mpsc::channel();
        let (out_tx, out_rx) = mpsc::channel();

        let stt = engines.stt;
        let spawned = stages::spawn_postprocess(engines.chain, post_rx, out_tx).and_then(|_| {
            stages::spawn_recognizer(
                Box::new(move || Ok(stt)),
                |_, _| {},
                rec_rx,
                post_tx.clone(),
                self.bus.clone(),
                self.discard.clone(),
            )
        });
        if let Err(e) = spawned {
            self.models = Models::Failed;
            self.bus.publish(Event::ModelsFailed { error: e.into(), files_missing: false });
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
            self.bus.publish(Event::ModelsFailed { error: e.into(), files_missing: false });
            return;
        }

        self.recognizer = Some(rec_tx);
        self.post = Some(post_tx);
        self.parts = Some(((self.factory.resampler)(), engines.vad));
        self.models = Models::Ready;
        self.idle_since = Instant::now();
        self.bus.publish(Event::ModelsReady { engine, load_secs: secs });
    }

    fn load_failed(&mut self, e: CoreError) {
        self.models = Models::Failed;
        let files_missing = self.factory.models.files_missing(&self.settings);
        self.bus.publish(Event::ModelsFailed { error: e, files_missing });
    }

    /// Unloads the STT model once the pipeline has been idle for `unload_after_secs`.
    /// Dropping the recognizer input ends its thread, which frees the model.
    fn sleep_when_idle(&mut self) {
        let secs = self.settings.stt.unload_after_secs;
        if secs == 0 || self.models != Models::Ready || self.idle_since.elapsed() < SECOND * secs {
            return;
        }
        self.recognizer = None;
        self.models = Models::Sleeping;
        self.bus.publish(Event::ModelsSleeping);
    }

    /// Starts a recognizer that loads the STT model. The session starts right away; its
    /// segments wait in the recognizer input until the model is loaded.
    fn wake(&mut self) {
        let Some(post) = self.post.clone() else {
            self.models = Models::NotLoaded;
            return;
        };
        let (make, settings, inbox) = (self.factory.stt.clone(), self.settings.clone(), self.inbox.clone());
        let load: LoadStt = Box::new(move || make(&settings));
        let report = move |result, secs| {
            let _ = inbox.send(Inbox::SttWoke { result, secs });
        };
        let (rec_tx, rec_rx) = mpsc::channel();
        match stages::spawn_recognizer(load, report, rec_rx, post, self.bus.clone(), self.discard.clone()) {
            Ok(_) => {
                self.recognizer = Some(rec_tx);
                self.models = Models::Waking;
                self.bus.publish(Event::ModelsWaking);
            }
            Err(e) => self.error(e.into()),
        }
    }

    fn on_stt_woke(&mut self, result: Result<String, CoreError>, secs: f32) {
        if self.models != Models::Waking {
            return;
        }
        match result {
            Ok(engine) => {
                self.models = Models::Ready;
                self.idle_since = Instant::now();
                self.bus.publish(Event::ModelsReady { engine, load_secs: secs });
            }
            Err(e) => {
                self.recognizer = None;
                self.load_failed(e);
                self.stop();
            }
        }
    }

    fn apply_settings(&mut self, new: Settings) {
        let stt_changed = !new.same_stt(&self.settings);
        let rest_changed = new.vad != self.settings.vad
            || new.vad_path() != self.settings.vad_path()
            || new.postprocess != self.settings.postprocess;
        let capture_changed = new.capture != self.settings.capture;
        let root_changed = new.models.root != self.settings.models.root;
        self.settings = new;
        self.bus.publish(Event::SettingsChanged(self.settings.clone()));
        if root_changed {
            self.publish_catalog();
        }
        if capture_changed && self.state == State::Idle {
            self.refresh_devices(false);
        }
        // A sleeping model loads with the new STT settings when it wakes.
        if rest_changed || (stt_changed && self.models != Models::Sleeping) {
            if self.state == State::Idle {
                self.reload_models();
            } else {
                self.reload_after_session = true;
            }
        }
    }
}
