//! TEMPORARY (plan step 2): legacy worker on top of the new providers.
//! Replaced by `pipelines/dictation` in step 3.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::core::interfaces::{CaptureMsg, ResamplerProvider, SttProvider, VadProvider};
use crate::core::types::{Phrase, Settings};
use crate::features;

pub enum Command {
    Load(Settings),
    Start { audio: Receiver<CaptureMsg> },
    Stop,
}

#[derive(Debug)]
pub enum Event {
    Loading,
    Loaded { engine: String, load_secs: f32 },
    LoadFailed(String),
    Speech(bool),
    Segment(Phrase),
    SessionDone,
    Error(String),
}

pub struct Worker {
    pub commands: Sender<Command>,
    pub events: Receiver<Event>,
}

pub fn spawn(on_event: impl Fn() + Send + 'static) -> Worker {
    let (cmd_tx, cmd_rx) = mpsc::channel();
    let (ev_tx, ev_rx) = mpsc::channel();
    thread::Builder::new()
        .name("stt-worker".into())
        .spawn(move || run(cmd_rx, ev_tx, on_event))
        .expect("spawn stt worker thread");
    Worker { commands: cmd_tx, events: ev_rx }
}

struct Engines {
    stt: Box<dyn SttProvider>,
    vad: Box<dyn VadProvider>,
}

struct Session {
    audio: Receiver<CaptureMsg>,
    resampler: Box<dyn ResamplerProvider>,
    speech: bool,
}

fn run(cmds: Receiver<Command>, events: Sender<Event>, notify: impl Fn()) {
    let send = |e: Event| {
        let _ = events.send(e);
        notify();
    };
    let mut engines: Option<Engines> = None;
    let mut session: Option<Session> = None;

    loop {
        let cmd = if session.is_some() {
            match cmds.try_recv() {
                Ok(c) => Some(c),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => return,
            }
        } else {
            match cmds.recv() {
                Ok(c) => Some(c),
                Err(_) => return,
            }
        };

        match cmd {
            Some(Command::Load(s)) => {
                session = None;
                send(Event::Loading);
                let t = Instant::now();
                let loaded = features::vad::create(&s.vad)
                    .and_then(|vad| Ok(Engines { stt: features::stt::create(&s.stt)?, vad }));
                match loaded {
                    Ok(e) => {
                        let engine = e.stt.name().to_owned();
                        engines = Some(e);
                        send(Event::Loaded { engine, load_secs: t.elapsed().as_secs_f32() });
                    }
                    Err(e) => {
                        engines = None;
                        send(Event::LoadFailed(e.to_string()));
                    }
                }
            }
            Some(Command::Start { audio }) => {
                let Some(e) = engines.as_mut() else {
                    send(Event::Error("model is not loaded".into()));
                    continue;
                };
                e.vad.reset();
                session = Some(Session { audio, resampler: features::preprocess::create(), speech: false });
            }
            Some(Command::Stop) => {
                if let (Some(mut s), Some(e)) = (session.take(), engines.as_mut()) {
                    while let Ok(msg) = s.audio.try_recv() {
                        s.handle(msg, e, &send);
                    }
                    s.finish(e, &send);
                }
                send(Event::SessionDone);
            }
            None => {}
        }

        if let (Some(s), Some(e)) = (session.as_mut(), engines.as_mut()) {
            match s.audio.recv_timeout(Duration::from_millis(20)) {
                Ok(msg) => s.handle(msg, e, &send),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    if let Some(mut s) = session.take() {
                        s.finish(e, &send);
                    }
                }
            }
        }
    }
}

impl Session {
    fn handle(&mut self, msg: CaptureMsg, e: &mut Engines, send: &impl Fn(Event)) {
        match msg {
            CaptureMsg::Frame(frame) => match self.resampler.process(&frame) {
                Ok(s16) => {
                    e.vad.push(&s16);
                    let detected = e.vad.speech_active();
                    if detected != self.speech {
                        self.speech = detected;
                        send(Event::Speech(detected));
                    }
                    drain(e, send);
                }
                Err(err) => send(Event::Error(err.to_string())),
            },
            CaptureMsg::Error(err) => send(Event::Error(format!("audio: {err}"))),
        }
    }

    fn finish(&mut self, e: &mut Engines, send: &impl Fn(Event)) {
        let tail = self.resampler.flush();
        e.vad.push(&tail);
        e.vad.flush();
        drain(e, send);
        if self.speech {
            send(Event::Speech(false));
        }
    }
}

fn drain(e: &mut Engines, send: &impl Fn(Event)) {
    while let Some(seg) = e.vad.pop_segment() {
        match e.stt.transcribe(&seg) {
            Ok(p) if !p.text.is_empty() => send(Event::Segment(p)),
            Ok(_) => {}
            Err(err) => send(Event::Error(err.to_string())),
        }
    }
}
