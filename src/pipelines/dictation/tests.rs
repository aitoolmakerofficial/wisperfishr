//! Pipeline tests on fake providers (Art. 10.2).

use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::core::bus::{CommandSender, EventBus};
use crate::core::error::CoreError;
use crate::core::events::{Command, Event};
use crate::core::interfaces::{
    CaptureMsg, CaptureProvider, ResamplerProvider, SttProvider, VadProvider,
};
use crate::core::types::{AudioFrame, CaptureInfo, Phrase, Segment, Settings};

use super::ProviderFactory;

/// Sends its frames on start, keeps the channel open until `stop`.
struct FakeCapture {
    frames: Vec<f32>,
    sink: Option<Sender<CaptureMsg>>,
}

impl CaptureProvider for FakeCapture {
    fn start(&mut self, sink: Sender<CaptureMsg>) -> Result<CaptureInfo, CoreError> {
        for v in &self.frames {
            let frame = AudioFrame { samples: vec![*v; 4], channels: 1, sample_rate: 16_000 };
            sink.send(CaptureMsg::Frame(frame)).unwrap();
        }
        self.sink = Some(sink);
        Ok(CaptureInfo { device_name: "fake".into(), sample_rate: 16_000, channels: 1 })
    }
    fn stop(&mut self) {
        self.sink = None;
    }
}

struct PassResampler;
impl ResamplerProvider for PassResampler {
    fn process(&mut self, frame: &AudioFrame) -> Result<Vec<f32>, CoreError> {
        Ok(frame.samples.clone())
    }
    fn flush(&mut self) -> Vec<f32> {
        Vec::new()
    }
}

/// Speech = non-zero samples; a zero frame closes the segment; flush closes the last one.
#[derive(Default)]
struct FakeVad {
    current: Vec<f32>,
    ready: Vec<Segment>,
}
impl FakeVad {
    fn close(&mut self) {
        if !self.current.is_empty() {
            self.ready.push(Segment { samples_16k: std::mem::take(&mut self.current) });
        }
    }
}
impl VadProvider for FakeVad {
    fn push(&mut self, samples: &[f32]) {
        if samples.iter().all(|s| *s == 0.0) {
            self.close();
        } else {
            self.current.extend_from_slice(samples);
        }
    }
    fn flush(&mut self) {
        self.close();
    }
    fn pop_segment(&mut self) -> Option<Segment> {
        if self.ready.is_empty() {
            None
        } else {
            Some(self.ready.remove(0))
        }
    }
    fn speech_active(&self) -> bool {
        !self.current.is_empty()
    }
    fn reset(&mut self) {
        self.current.clear();
        self.ready.clear();
    }
}

/// Text = "w<first sample>"; a segment of 9s fails.
struct FakeStt;
impl SttProvider for FakeStt {
    fn name(&self) -> &str {
        "fake-stt"
    }
    fn transcribe(&self, seg: &Segment) -> Result<Phrase, CoreError> {
        let v = seg.samples_16k[0] as i32;
        if v == 9 {
            return Err(CoreError::Stt("boom".into()));
        }
        Ok(Phrase { text: format!("w{v}"), audio_secs: 1.0, decode_secs: 0.1 })
    }
}

fn factory(frames: Vec<f32>) -> ProviderFactory {
    ProviderFactory {
        capture: Arc::new(move |_s: &Settings| {
            Ok(Box::new(FakeCapture { frames: frames.clone(), sink: None }) as Box<dyn CaptureProvider>)
        }),
        resampler: Arc::new(|| Box::new(PassResampler)),
        vad: Arc::new(|_s: &Settings| Ok(Box::new(FakeVad::default()) as Box<dyn VadProvider>)),
        stt: Arc::new(|_s: &Settings| Ok(Box::new(FakeStt) as Box<dyn SttProvider>)),
        postprocess: Arc::new(|_s: &Settings| Ok(Vec::new())),
        list_devices: Arc::new(|| vec!["fake".into()]),
    }
}

fn start(frames: Vec<f32>) -> (CommandSender, Receiver<Event>) {
    let bus = EventBus::new();
    let events = bus.subscribe();
    let (commands, rx) = CommandSender::channel();
    super::spawn(Settings::default(), factory(frames), bus, rx).unwrap();
    wait_for(&events, |e| matches!(e, Event::ModelsReady { .. }));
    (commands, events)
}

/// Collect events until `done` matches (inclusive). Panics after 5 s.
fn wait_for(rx: &Receiver<Event>, done: impl Fn(&Event) -> bool) -> Vec<Event> {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut seen = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let ev = rx.recv_timeout(left).unwrap_or_else(|_| panic!("timeout; seen: {seen:?}"));
        let stop = done(&ev);
        seen.push(ev);
        if stop {
            return seen;
        }
    }
}

fn phrases(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::PhraseReady(p) => Some(p.text.clone()),
            _ => None,
        })
        .collect()
}

fn transcript(events: &[Event]) -> Option<String> {
    events.iter().find_map(|e| match e {
        Event::SessionStopped { transcript } => Some(transcript.clone()),
        _ => None,
    })
}

#[test]
fn phrases_in_order_and_stop_keeps_the_tail() {
    let (cmd, ev) = start(vec![1.0, 0.0, 2.0]);
    cmd.send(Command::Start);
    wait_for(&ev, |e| matches!(e, Event::SessionStarted(_)));
    cmd.send(Command::Stop);
    let seen = wait_for(&ev, |e| matches!(e, Event::SessionStopped { .. }));
    // "w2" was still open when Stop came; it must not be lost.
    assert_eq!(phrases(&seen), ["w1", "w2"]);
    assert_eq!(transcript(&seen).as_deref(), Some("w1 w2"));
    assert!(seen.iter().any(|e| *e == Event::SessionFinishing));
}

#[test]
fn stt_error_is_reported_and_pipeline_survives() {
    let (cmd, ev) = start(vec![9.0, 0.0, 3.0]);
    cmd.send(Command::Toggle);
    wait_for(&ev, |e| matches!(e, Event::SessionStarted(_)));
    cmd.send(Command::Toggle);
    let seen = wait_for(&ev, |e| matches!(e, Event::SessionStopped { .. }));
    assert!(seen.iter().any(|e| matches!(e, Event::Error(m) if m.contains("boom"))));
    assert_eq!(phrases(&seen), ["w3"]);
}

#[test]
fn second_session_starts_clean_when_clear_on_start() {
    let (cmd, ev) = start(vec![5.0]);
    for _ in 0..2 {
        cmd.send(Command::Start);
        wait_for(&ev, |e| matches!(e, Event::SessionStarted(_)));
        cmd.send(Command::Stop);
        let seen = wait_for(&ev, |e| matches!(e, Event::SessionStopped { .. }));
        assert_eq!(transcript(&seen).as_deref(), Some("w5"));
    }
}

#[test]
fn start_before_models_is_rejected_without_crash() {
    let bus = EventBus::new();
    let events = bus.subscribe();
    let (cmd, rx) = CommandSender::channel();
    let mut f = factory(vec![]);
    f.stt = Arc::new(|_s: &Settings| Err(CoreError::ModelLoad("x".into())));
    super::spawn(Settings::default(), f, bus, rx).unwrap();
    wait_for(&events, |e| matches!(e, Event::ModelsFailed(_)));
    cmd.send(Command::Start);
    wait_for(&events, |e| matches!(e, Event::Error(m) if m.contains("not loaded")));
}
