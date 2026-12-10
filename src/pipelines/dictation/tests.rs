//! Pipeline tests on fake providers (Art. 10.2).

use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::core::bus::{CommandSender, EventBus};
use crate::core::error::CoreError;
use crate::core::events::{Command, Event};
use crate::core::interfaces::{
    CaptureMsg, CaptureProvider, ModelStore, ResamplerProvider, SttProvider, VadProvider,
};
use crate::core::types::{AudioFrame, CaptureInfo, DeviceSource, DownloadJob, FolderReport, Phrase, Segment, Settings};

use super::ProviderFactory;

/// Sends its frames on start (then an error when `fail`), keeps the channel open until `stop`.
/// Reports the device it was asked for ("default" for the system default).
struct FakeCapture {
    frames: Vec<f32>,
    fail: bool,
    device: String,
    sink: Option<Sender<CaptureMsg>>,
}

impl CaptureProvider for FakeCapture {
    fn start(&mut self, sink: Sender<CaptureMsg>) -> Result<CaptureInfo, CoreError> {
        for v in &self.frames {
            let frame = AudioFrame { samples: vec![*v; 4], channels: 1, sample_rate: 16_000 };
            sink.send(CaptureMsg::Frame(frame)).unwrap();
        }
        if self.fail {
            sink.send(CaptureMsg::Error(CoreError::InputDeviceDisconnected("fake".into()))).unwrap();
        }
        self.sink = Some(sink);
        let device_name = if self.device.is_empty() { "default".into() } else { self.device.clone() };
        Ok(CaptureInfo { device_name, sample_rate: 16_000, channels: 1 })
    }
    fn stop(&mut self) {
        self.sink = None;
    }
}

/// A muted microphone: keeps sending silent frames every 20 ms until `stop`.
struct MutedCapture {
    running: Arc<std::sync::atomic::AtomicBool>,
}

impl CaptureProvider for MutedCapture {
    fn start(&mut self, sink: Sender<CaptureMsg>) -> Result<CaptureInfo, CoreError> {
        use std::sync::atomic::Ordering;
        self.running.store(true, Ordering::SeqCst);
        let running = self.running.clone();
        std::thread::spawn(move || {
            while running.load(Ordering::SeqCst) {
                let frame = AudioFrame { samples: vec![0.0; 320], channels: 1, sample_rate: 16_000 };
                if sink.send(CaptureMsg::Frame(frame)).is_err() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        Ok(CaptureInfo { device_name: "muted".into(), sample_rate: 16_000, channels: 1 })
    }
    fn stop(&mut self) {
        self.running.store(false, std::sync::atomic::Ordering::SeqCst);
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
            self.ready.push(Segment { samples_16k: std::mem::take(&mut self.current), pause_before_secs: 0.0 });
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
        Ok(Phrase { text: format!("w{v}"), audio_secs: 1.0, decode_secs: 0.1, pause_before_secs: seg.pause_before_secs })
    }
}

type Devices = Arc<Mutex<Vec<String>>>;

fn factory(frames: Vec<f32>) -> ProviderFactory {
    factory_with(frames, false, Arc::new(Mutex::new(vec!["fake".into()])))
}

fn factory_with(frames: Vec<f32>, fail: bool, devices: Devices) -> ProviderFactory {
    ProviderFactory {
        capture: Arc::new(move |s: &Settings| {
            let device = s.capture.device.clone();
            Ok(Box::new(FakeCapture { frames: frames.clone(), fail, device, sink: None }) as Box<dyn CaptureProvider>)
        }),
        resampler: Arc::new(|| Box::new(PassResampler)),
        vad: Arc::new(|_s: &Settings| Ok(Box::new(FakeVad::default()) as Box<dyn VadProvider>)),
        stt: Arc::new(|_s: &Settings| Ok(Box::new(FakeStt) as Box<dyn SttProvider>)),
        postprocess: Arc::new(|_s: &Settings| Ok(Vec::new())),
        list_devices: Arc::new(move || devices.lock().unwrap().clone()),
        models: Arc::new(FakeStore),
    }
}

struct FakeStore;

impl ModelStore for FakeStore {
    fn installed(&self, _root: &std::path::Path, _id: &str) -> bool {
        true
    }
    fn verified(&self, _root: &std::path::Path, _id: &str) -> bool {
        true
    }
    fn check(&self, _root: &std::path::Path, _id: &str) -> Vec<(String, crate::core::types::FileCheck)> {
        Vec::new()
    }
    fn install_jobs(&self, _root: &std::path::Path, _id: &str) -> Vec<DownloadJob> {
        Vec::new()
    }
    fn inspect(&self, _root: &std::path::Path) -> FolderReport {
        FolderReport::default()
    }
}

fn start_with(settings: Settings, f: ProviderFactory) -> (CommandSender, Receiver<Event>) {
    let bus = EventBus::new();
    let events = bus.subscribe();
    let (commands, rx) = CommandSender::channel();
    super::spawn(settings, f, bus, rx).unwrap();
    wait_for(&events, |e| matches!(e, Event::ModelsReady { .. }));
    (commands, events)
}

fn session_device(cmd: &CommandSender, ev: &Receiver<Event>) -> String {
    cmd.send(Command::Start);
    let seen = wait_for(ev, |e| matches!(e, Event::SessionStarted(_)));
    cmd.send(Command::Stop);
    wait_for(ev, |e| matches!(e, Event::SessionStopped { .. }));
    match seen.last() {
        Some(Event::SessionStarted(info)) => info.device_name.clone(),
        other => panic!("{other:?}"),
    }
}

/// Events that arrive within `time`.
fn quiet(rx: &Receiver<Event>, time: Duration) -> Vec<Event> {
    let deadline = Instant::now() + time;
    let mut seen = Vec::new();
    while let Ok(ev) = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        seen.push(ev);
    }
    seen
}

fn mic_settings() -> Settings {
    let mut s = Settings::default();
    s.capture.favorite_device = "Mic (USB)".into();
    s.capture.device = "Realtek".into();
    s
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
            Event::PhraseReady { phrase: p, .. } => Some(p.text.clone()),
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
    assert!(seen.iter().any(|e| matches!(e, Event::Error(CoreError::Stt(m)) if m.contains("boom"))));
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
    wait_for(&events, |e| matches!(e, Event::ModelsFailed { .. }));
    cmd.send(Command::Start);
    wait_for(&events, |e| matches!(e, Event::Error(CoreError::ModelsNotLoaded)));
}

#[test]
fn favorite_then_current_then_system_default() {
    let devices: Devices = Arc::new(Mutex::new(vec!["Realtek".into(), "Mic (2- USB)".into()]));
    let (cmd, ev) = start_with(mic_settings(), factory_with(vec![1.0], false, devices.clone()));
    // The favorite is found in another port.
    assert_eq!(session_device(&cmd, &ev), "Mic (2- USB)");
    devices.lock().unwrap().retain(|d| d != "Mic (2- USB)");
    assert_eq!(session_device(&cmd, &ev), "Realtek");
    devices.lock().unwrap().clear();
    assert_eq!(session_device(&cmd, &ev), "default");
}

#[test]
fn polling_publishes_devices_only_on_change() {
    let devices: Devices = Arc::new(Mutex::new(vec!["Realtek".into()]));
    let (_cmd, ev) = start_with(mic_settings(), factory_with(vec![], false, devices.clone()));
    let is_devices = |e: &Event| matches!(e, Event::Devices { .. });
    assert!(!quiet(&ev, Duration::from_millis(300)).iter().any(is_devices), "no change, no event");

    devices.lock().unwrap().push("Mic (USB)".into());
    let seen = wait_for(&ev, is_devices);
    match seen.last() {
        Some(Event::Devices { names, active }) => {
            assert_eq!(names.len(), 2);
            assert_eq!((active.name.as_str(), active.source), ("Mic (USB)", DeviceSource::Favorite));
        }
        other => panic!("{other:?}"),
    }
    assert!(!quiet(&ev, Duration::from_millis(300)).iter().any(is_devices));
}

#[test]
fn favorite_plugged_in_during_recording_is_used_next_time() {
    let devices: Devices = Arc::new(Mutex::new(vec!["Realtek".into()]));
    let (cmd, ev) = start_with(mic_settings(), factory_with(vec![1.0], false, devices.clone()));
    cmd.send(Command::Start);
    wait_for(&ev, |e| matches!(e, Event::SessionStarted(info) if info.device_name == "Realtek"));
    devices.lock().unwrap().push("Mic (USB)".into());
    let during = quiet(&ev, Duration::from_millis(300));
    assert!(!during.iter().any(|e| matches!(e, Event::Devices { .. })), "device fixed during a session");
    cmd.send(Command::Stop);
    let after = wait_for(&ev, |e| matches!(e, Event::Devices { .. }));
    assert!(after.iter().any(|e| matches!(e, Event::SessionStopped { .. })));
    assert_eq!(session_device(&cmd, &ev), "Mic (USB)");
}

#[test]
fn unplugged_microphone_ends_the_session_and_keeps_the_text() {
    let devices: Devices = Arc::new(Mutex::new(vec!["fake".into()]));
    let (cmd, ev) = start_with(Settings::default(), factory_with(vec![1.0, 0.0, 2.0], true, devices));
    cmd.send(Command::Start);
    // No Stop: the capture error ends the session by itself.
    let seen = wait_for(&ev, |e| matches!(e, Event::SessionStopped { .. }));
    assert!(seen.iter().any(|e| matches!(e, Event::Error(CoreError::InputDeviceDisconnected(_)))));
    assert_eq!(transcript(&seen).as_deref(), Some("w1 w2"));
    // The pipeline is idle and ready again.
    assert_eq!(session_device(&cmd, &ev), "default");
}

#[test]
fn muted_microphone_keeps_recording() {
    let mut f = factory(vec![]);
    f.capture = Arc::new(|_s: &Settings| {
        let running = Arc::new(std::sync::atomic::AtomicBool::new(false));
        Ok(Box::new(MutedCapture { running }) as Box<dyn CaptureProvider>)
    });
    let (cmd, ev) = start_with(Settings::default(), f);
    cmd.send(Command::Start);
    wait_for(&ev, |e| matches!(e, Event::SessionStarted(_)));
    // Long silence: still recording, no error.
    let during = quiet(&ev, Duration::from_millis(1500));
    assert!(!during.iter().any(|e| matches!(e, Event::SessionStopped { .. } | Event::Error(_))), "{during:?}");
    cmd.send(Command::Stop);
    wait_for(&ev, |e| matches!(e, Event::SessionStopped { .. }));
}

fn sleepy(secs: u32) -> Settings {
    let mut s = Settings::default();
    s.stt.unload_after_secs = secs;
    s
}

fn counting_stt(f: &mut ProviderFactory, fail_after: usize) -> Arc<Mutex<usize>> {
    let loads = Arc::new(Mutex::new(0));
    let counter = loads.clone();
    f.stt = Arc::new(move |_s: &Settings| {
        let mut n = counter.lock().unwrap();
        *n += 1;
        if *n > fail_after {
            return Err(CoreError::ModelLoad("gone".into()));
        }
        Ok(Box::new(FakeStt) as Box<dyn SttProvider>)
    });
    loads
}

#[test]
fn idle_model_sleeps_and_recording_wakes_it_without_losing_words() {
    let mut f = factory(vec![1.0, 0.0, 2.0]);
    let loads = counting_stt(&mut f, usize::MAX);
    let (cmd, ev) = start_with(sleepy(1), f);
    wait_for(&ev, |e| *e == Event::ModelsSleeping);

    cmd.send(Command::Start);
    let started = wait_for(&ev, |e| matches!(e, Event::SessionStarted(_)));
    assert!(started.iter().any(|e| *e == Event::ModelsWaking), "{started:?}");
    cmd.send(Command::Stop);
    let seen = wait_for(&ev, |e| matches!(e, Event::SessionStopped { .. }));
    assert_eq!(transcript(&seen).as_deref(), Some("w1 w2"));
    assert_eq!(*loads.lock().unwrap(), 2);

    wait_for(&ev, |e| *e == Event::ModelsSleeping);
}

#[test]
fn zero_delay_never_unloads() {
    let (_cmd, ev) = start_with(sleepy(0), factory(vec![]));
    let seen = quiet(&ev, Duration::from_millis(300));
    assert!(!seen.iter().any(|e| *e == Event::ModelsSleeping), "{seen:?}");
}

#[test]
fn failed_wake_reports_and_ends_the_session() {
    let mut f = factory(vec![1.0]);
    counting_stt(&mut f, 1);
    let (cmd, ev) = start_with(sleepy(1), f);
    wait_for(&ev, |e| *e == Event::ModelsSleeping);
    cmd.send(Command::Start);
    let seen = wait_for(&ev, |e| matches!(e, Event::SessionStopped { .. }));
    assert!(seen.iter().any(|e| matches!(e, Event::ModelsFailed { .. })), "{seen:?}");
    cmd.send(Command::Start);
    wait_for(&ev, |e| matches!(e, Event::Error(CoreError::ModelsNotLoaded)));
}

#[test]
fn stt_settings_changed_while_sleeping_apply_on_wake() {
    let mut f = factory(vec![1.0]);
    let loads = counting_stt(&mut f, usize::MAX);
    let (cmd, ev) = start_with(sleepy(1), f);
    wait_for(&ev, |e| *e == Event::ModelsSleeping);
    let mut s = sleepy(1);
    s.stt.num_threads = 3;
    cmd.send(Command::ApplySettings(s));
    let seen = quiet(&ev, Duration::from_millis(200));
    assert!(!seen.iter().any(|e| *e == Event::ModelsLoading), "{seen:?}");
    assert_eq!(*loads.lock().unwrap(), 1);
    assert_eq!(session_device(&cmd, &ev), "default");
    assert_eq!(*loads.lock().unwrap(), 2);
}

// ---------------------------------------------------------------------------
// LLM processing and cancel
// ---------------------------------------------------------------------------

fn llm_settings() -> Settings {
    let mut s = Settings::default();
    s.llm.enabled = true;
    s.expected_language = "ru".into();
    s
}

/// Like `start_with`, but also hands out the bus to play the transcript processor.
fn start_with_bus(settings: Settings, frames: Vec<f32>) -> (CommandSender, Receiver<Event>, EventBus) {
    let bus = EventBus::new();
    let events = bus.subscribe();
    let (commands, rx) = CommandSender::channel();
    super::spawn(settings, factory(frames), bus.clone(), rx).unwrap();
    wait_for(&events, |e| matches!(e, Event::ModelsReady { .. }));
    (commands, events, bus)
}

fn record(cmd: &CommandSender, ev: &Receiver<Event>) -> Vec<Event> {
    cmd.send(Command::Start);
    wait_for(ev, |e| matches!(e, Event::SessionStarted(_)));
    cmd.send(Command::Stop);
    wait_for(ev, |e| matches!(e, Event::SessionStopped { .. }))
}

#[test]
fn without_llm_the_pipeline_finishes_with_the_transcript() {
    let (cmd, ev) = start(vec![1.0]);
    record(&cmd, &ev);
    let seen = wait_for(&ev, |e| matches!(e, Event::PipelineFinished { .. }));
    assert_eq!(seen.last(), Some(&Event::PipelineFinished { text: "w1".into() }));
    assert!(!seen.iter().any(|e| matches!(e, Event::ProcessingRequested { .. })));
}

#[test]
fn with_llm_stop_requests_processing_and_the_result_finishes_the_pipeline() {
    let (cmd, ev, bus) = start_with_bus(llm_settings(), vec![1.0]);
    record(&cmd, &ev);
    let seen = wait_for(&ev, |e| matches!(e, Event::ProcessingRequested { .. }));
    assert_eq!(
        seen.last(),
        Some(&Event::ProcessingRequested { transcript: "w1".into(), language: "ru".into(), profile: "for-human".into() })
    );
    // Start is refused while processing runs.
    cmd.send(Command::Start);
    let seen = quiet(&ev, Duration::from_millis(150));
    assert!(!seen.iter().any(|e| matches!(e, Event::SessionStarted(_)) || matches!(e, Event::PipelineFinished { .. })), "{seen:?}");

    bus.publish(Event::ProcessingFinished { text: "W1.".into() });
    wait_for(&ev, |e| *e == Event::PipelineFinished { text: "W1.".into() });
    cmd.send(Command::CopyTranscript);
    wait_for(&ev, |e| *e == Event::CopyRequested { transcript: "W1.".into() });
    cmd.send(Command::Clear);
    wait_for(&ev, |e| *e == Event::TranscriptCleared);
    cmd.send(Command::CopyTranscript);
    wait_for(&ev, |e| *e == Event::CopyRequested { transcript: String::new() });
}

#[test]
fn cancel_during_processing_and_a_failure_never_finish_the_pipeline() {
    let (cmd, ev, bus) = start_with_bus(llm_settings(), vec![1.0]);
    record(&cmd, &ev);
    wait_for(&ev, |e| matches!(e, Event::ProcessingRequested { .. }));
    cmd.send(Command::Cancel);
    wait_for(&ev, |e| *e == Event::ProcessingCancelRequested);
    bus.publish(Event::ProcessingCancelled);
    let seen = quiet(&ev, Duration::from_millis(150));
    assert!(!seen.iter().any(|e| matches!(e, Event::PipelineFinished { .. })), "{seen:?}");
    cmd.send(Command::CopyTranscript);
    wait_for(&ev, |e| *e == Event::CopyRequested { transcript: "w1".into() });

    record(&cmd, &ev);
    wait_for(&ev, |e| matches!(e, Event::ProcessingRequested { .. }));
    bus.publish(Event::ProcessingFailed(CoreError::LlmTimeout(120)));
    let seen = quiet(&ev, Duration::from_millis(150));
    assert!(!seen.iter().any(|e| matches!(e, Event::PipelineFinished { .. })), "{seen:?}");
    // Idle again: a new recording starts.
    cmd.send(Command::Start);
    wait_for(&ev, |e| matches!(e, Event::SessionStarted(_)));
}

#[test]
fn cancel_while_recording_skips_processing_and_auto_copy() {
    let (cmd, ev, _bus) = start_with_bus(llm_settings(), vec![1.0, 0.0, 2.0]);
    cmd.send(Command::Start);
    wait_for(&ev, |e| matches!(e, Event::SessionStarted(_)));
    cmd.send(Command::Cancel);
    let seen = wait_for(&ev, |e| matches!(e, Event::SessionStopped { .. }));
    assert!(seen.iter().any(|e| *e == Event::SessionFinishing));
    let after = quiet(&ev, Duration::from_millis(150));
    let all: Vec<&Event> = seen.iter().chain(after.iter()).collect();
    assert!(
        !all.iter().any(|e| matches!(e, Event::ProcessingRequested { .. } | Event::PipelineFinished { .. })),
        "{all:?}"
    );
}

#[test]
fn cancel_when_idle_does_nothing() {
    let (cmd, ev) = start(vec![1.0]);
    cmd.send(Command::Cancel);
    let seen = quiet(&ev, Duration::from_millis(100));
    assert!(!seen.iter().any(|e| matches!(e, Event::ProcessingCancelRequested | Event::SessionFinishing)), "{seen:?}");
}

#[test]
fn empty_transcript_with_llm_is_not_processed() {
    let (cmd, ev, _bus) = start_with_bus(llm_settings(), vec![]);
    record(&cmd, &ev);
    let seen = wait_for(&ev, |e| matches!(e, Event::PipelineFinished { .. }));
    assert!(!seen.iter().any(|e| matches!(e, Event::ProcessingRequested { .. })));
}
