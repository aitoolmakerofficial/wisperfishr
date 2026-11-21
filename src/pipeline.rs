//! Background worker: resample to 16 kHz, segment speech with Silero VAD,
//! transcribe each segment and report text progressively to the UI.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use sherpa_onnx::{LinearResampler, SileroVadModelConfig, VadModelConfig, VoiceActivityDetector};

use crate::audio::AudioMsg;
use crate::config::{Config, MODEL_SAMPLE_RATE};
use crate::engine::{ParakeetEngine, SttEngine};
use crate::error::{AppError, Result};

/// Silero VAD window at 16 kHz.
const VAD_WINDOW: usize = 512;

pub enum Command {
    /// (Re)load model and VAD with the given config.
    Load(Config),
    /// Begin a session; audio arrives on the given receiver at `input_rate`.
    Start {
        input_rate: u32,
        audio: Receiver<AudioMsg>,
    },
    /// Finish the session: flush buffered speech and transcribe it.
    Stop,
}

#[derive(Debug)]
pub enum Event {
    Loading,
    Loaded { engine: String, load_secs: f32 },
    LoadFailed(String),
    /// Speech currently detected (for a live indicator).
    Speech(bool),
    Segment(SegmentResult),
    SessionDone,
    Error(String),
}

#[derive(Debug, Clone)]
pub struct SegmentResult {
    pub text: String,
    pub audio_secs: f32,
    pub decode_secs: f32,
}

impl SegmentResult {
    /// Real-time factor: decode time / audio duration (< 1 is faster than real time).
    pub fn rtf(&self) -> f32 {
        rtf(self.decode_secs, self.audio_secs)
    }
}

pub fn rtf(decode_secs: f32, audio_secs: f32) -> f32 {
    if audio_secs > 0.0 {
        decode_secs / audio_secs
    } else {
        0.0
    }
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
    Worker {
        commands: cmd_tx,
        events: ev_rx,
    }
}

struct Loaded {
    engine: ParakeetEngine,
    vad_cfg: VadModelConfig,
}

struct Session {
    audio: Receiver<AudioMsg>,
    resampler: Option<LinearResampler>,
    vad: VoiceActivityDetector,
    pending: Vec<f32>,
    speech: bool,
}

fn run(cmds: Receiver<Command>, events: Sender<Event>, notify: impl Fn()) {
    let send = |e: Event| {
        let _ = events.send(e);
        notify();
    };
    let mut loaded: Option<Loaded> = None;
    let mut session: Option<Session> = None;

    loop {
        // Commands first; while a session is active poll audio between commands.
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
            Some(Command::Load(cfg)) => {
                session = None;
                send(Event::Loading);
                let t = Instant::now();
                match load(&cfg) {
                    Ok(l) => {
                        let engine = l.engine.name().to_owned();
                        loaded = Some(l);
                        send(Event::Loaded {
                            engine,
                            load_secs: t.elapsed().as_secs_f32(),
                        });
                    }
                    Err(e) => {
                        loaded = None;
                        send(Event::LoadFailed(e.to_string()));
                    }
                }
            }
            Some(Command::Start { input_rate, audio }) => {
                let Some(l) = loaded.as_ref() else {
                    send(Event::Error("model is not loaded".into()));
                    continue;
                };
                match Session::new(l, input_rate, audio) {
                    Ok(s) => session = Some(s),
                    Err(e) => send(Event::Error(e.to_string())),
                }
            }
            Some(Command::Stop) => {
                if let (Some(mut s), Some(l)) = (session.take(), loaded.as_ref()) {
                    // Drain whatever audio is already queued, then flush.
                    while let Ok(msg) = s.audio.try_recv() {
                        s.handle(msg, &l.engine, &send);
                    }
                    s.finish(&l.engine, &send);
                }
                send(Event::SessionDone);
            }
            None => {}
        }

        if let (Some(s), Some(l)) = (session.as_mut(), loaded.as_ref()) {
            match s.audio.recv_timeout(Duration::from_millis(20)) {
                Ok(msg) => s.handle(msg, &l.engine, &send),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    // Capture dropped (UI is about to send Stop, which reports SessionDone).
                    if let Some(mut s) = session.take() {
                        s.finish(&l.engine, &send);
                    }
                }
            }
        }
    }
}

fn load(cfg: &Config) -> Result<Loaded> {
    if cfg.vad_missing() {
        return Err(AppError::ModelFileMissing(cfg.vad_model.clone()));
    }
    let vad_cfg = VadModelConfig {
        silero_vad: SileroVadModelConfig {
            model: Some(cfg.vad_model.to_string_lossy().into_owned()),
            threshold: cfg.vad.threshold,
            min_silence_duration: cfg.vad.min_silence_duration,
            min_speech_duration: cfg.vad.min_speech_duration,
            window_size: VAD_WINDOW as i32,
            max_speech_duration: cfg.vad.max_speech_duration,
        },
        sample_rate: MODEL_SAMPLE_RATE as i32,
        num_threads: 1,
        provider: Some("cpu".into()),
        ..Default::default()
    };
    // Validate VAD model once at load time.
    VoiceActivityDetector::create(&vad_cfg, 1.0)
        .ok_or_else(|| AppError::VadLoad(cfg.vad_model.clone()))?;
    let engine = ParakeetEngine::load(cfg)?;
    Ok(Loaded { engine, vad_cfg })
}

impl Session {
    fn new(l: &Loaded, input_rate: u32, audio: Receiver<AudioMsg>) -> Result<Self> {
        let resampler = if input_rate == MODEL_SAMPLE_RATE {
            None
        } else {
            Some(
                LinearResampler::create(input_rate as i32, MODEL_SAMPLE_RATE as i32).ok_or_else(
                    || AppError::Audio(format!("cannot resample {input_rate} Hz to 16 kHz")),
                )?,
            )
        };
        // Buffer must hold the longest possible segment plus slack.
        let buffer_secs = l.vad_cfg.silero_vad.max_speech_duration.max(1.0) + 10.0;
        let vad = VoiceActivityDetector::create(&l.vad_cfg, buffer_secs)
            .ok_or_else(|| AppError::VadLoad(l.vad_cfg.silero_vad.model.clone().unwrap_or_default().into()))?;
        Ok(Self {
            audio,
            resampler,
            vad,
            pending: Vec::with_capacity(VAD_WINDOW * 4),
            speech: false,
        })
    }

    fn handle(&mut self, msg: AudioMsg, engine: &dyn SttEngine, send: &impl Fn(Event)) {
        match msg {
            AudioMsg::Samples(s) => {
                let s16 = match &self.resampler {
                    Some(r) => r.resample(&s, false),
                    None => s,
                };
                self.feed(&s16, engine, send);
            }
            AudioMsg::Error(e) => send(Event::Error(format!("audio: {e}"))),
        }
    }

    fn feed(&mut self, samples: &[f32], engine: &dyn SttEngine, send: &impl Fn(Event)) {
        self.pending.extend_from_slice(samples);
        let full = self.pending.len() / VAD_WINDOW * VAD_WINDOW;
        for window in self.pending[..full].chunks_exact(VAD_WINDOW) {
            self.vad.accept_waveform(window);
        }
        self.pending.drain(..full);

        let detected = self.vad.detected();
        if detected != self.speech {
            self.speech = detected;
            send(Event::Speech(detected));
        }
        self.drain_segments(engine, send);
    }

    fn drain_segments(&mut self, engine: &dyn SttEngine, send: &impl Fn(Event)) {
        while let Some(seg) = self.vad.front() {
            let samples = seg.samples().to_vec();
            drop(seg);
            self.vad.pop();
            transcribe_segment(&samples, engine, send);
        }
    }

    fn finish(&mut self, engine: &dyn SttEngine, send: &impl Fn(Event)) {
        if let Some(r) = &self.resampler {
            let tail = r.resample(&[], true);
            self.pending.extend_from_slice(&tail);
        }
        if !self.pending.is_empty() {
            // Pad the last partial window with silence.
            self.pending.resize(VAD_WINDOW, 0.0);
            let last = std::mem::take(&mut self.pending);
            self.vad.accept_waveform(&last);
        }
        self.vad.flush();
        self.drain_segments(engine, send);
        if self.speech {
            send(Event::Speech(false));
        }
    }
}

fn transcribe_segment(samples: &[f32], engine: &dyn SttEngine, send: &impl Fn(Event)) {
    if samples.is_empty() {
        return;
    }
    let audio_secs = samples.len() as f32 / MODEL_SAMPLE_RATE as f32;
    let t = Instant::now();
    let text = engine.transcribe(samples);
    let decode_secs = t.elapsed().as_secs_f32();
    if !text.is_empty() {
        send(Event::Segment(SegmentResult {
            text,
            audio_secs,
            decode_secs,
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rtf_basic() {
        assert!((rtf(1.0, 4.0) - 0.25).abs() < 1e-6);
        assert_eq!(rtf(1.0, 0.0), 0.0);
    }
}
