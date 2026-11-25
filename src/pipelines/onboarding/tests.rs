use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::core::bus::EventBus;
use crate::core::error::CoreError;
use crate::core::events::Event;
use crate::core::interfaces::{CaptureMsg, CaptureProvider, ModelStore, ResamplerProvider};
use crate::core::onboarding::{
    DownloadPhase, ModelsChoice, OnboardingCommand, OnboardingSender, OnboardingState, OnboardingStep,
};
use crate::core::types::{AudioFrame, CaptureInfo, DownloadJob, FolderReport, Settings};

use super::{OnboardingFactory, OnboardingStart};

struct FakeStore {
    installed: Arc<Mutex<bool>>,
}

impl ModelStore for FakeStore {
    fn installed(&self, _root: &Path, _id: &str) -> bool {
        *self.installed.lock().unwrap()
    }
    fn verified(&self, root: &Path, id: &str) -> bool {
        self.installed(root, id)
    }
    fn check(&self, _root: &Path, _id: &str) -> Vec<(String, crate::core::types::FileCheck)> {
        Vec::new()
    }
    fn install_jobs(&self, root: &Path, _id: &str) -> Vec<DownloadJob> {
        if *self.installed.lock().unwrap() {
            return Vec::new();
        }
        vec![DownloadJob::file("u", root.join("f"))]
    }
    fn inspect(&self, root: &Path) -> FolderReport {
        FolderReport { exists: true, foreign: root.ends_with("photos"), writable: true, free_bytes: None }
    }
}

struct FakeCapture {
    device: String,
    sink: Option<Sender<CaptureMsg>>,
}

impl CaptureProvider for FakeCapture {
    fn start(&mut self, sink: Sender<CaptureMsg>) -> Result<CaptureInfo, CoreError> {
        if self.device == "broken" {
            return Err(CoreError::InputDeviceNotFound(self.device.clone()));
        }
        let frame = AudioFrame { samples: vec![0.5; 1600], channels: 1, sample_rate: 16_000 };
        let _ = sink.send(CaptureMsg::Frame(frame));
        self.sink = Some(sink);
        Ok(CaptureInfo { device_name: self.device.clone(), sample_rate: 16_000, channels: 1 })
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

struct Run {
    bus: EventBus,
    events: Receiver<Event>,
    cmd: OnboardingSender,
    installed: Arc<Mutex<bool>>,
}

fn start(system_language: Option<&str>) -> Run {
    let installed = Arc::new(Mutex::new(false));
    let factory = OnboardingFactory {
        capture: Arc::new(|s: &Settings| {
            Ok(Box::new(FakeCapture { device: s.capture.device.clone(), sink: None }) as Box<dyn CaptureProvider>)
        }),
        resampler: Arc::new(|| Box::new(PassResampler)),
        list_devices: Arc::new(|| vec!["USB".into()]),
        models: Arc::new(FakeStore { installed: installed.clone() }),
    };
    let bus = EventBus::new();
    let events = bus.subscribe();
    let (cmd, rx) = OnboardingSender::channel();
    let begin = OnboardingStart {
        system_language: system_language.map(str::to_owned),
        default_root: PathBuf::from("models"),
        version: "9.9.9".into(),
    };
    super::spawn(begin, factory, bus.clone(), rx).unwrap();
    Run { bus, events, cmd, installed }
}

impl Run {
    fn next_event(&self, pred: impl Fn(&Event) -> bool) -> Event {
        loop {
            let ev = self.events.recv_timeout(Duration::from_secs(5)).expect("event timeout");
            if pred(&ev) {
                return ev;
            }
        }
    }

    fn state(&self) -> OnboardingState {
        match self.next_event(|e| matches!(e, Event::Onboarding(_))) {
            Event::Onboarding(s) => s,
            _ => unreachable!(),
        }
    }

    fn send(&self, cmd: OnboardingCommand) -> OnboardingState {
        self.cmd.send(cmd);
        self.state()
    }
}

#[test]
fn starts_on_the_language_step_with_the_system_language() {
    let run = start(Some("de"));
    let s = run.state();
    assert_eq!(s.step, OnboardingStep::Language);
    assert_eq!(s.language, "de");
    assert_eq!(s.root, PathBuf::from("models"));
    assert!(!s.catalog.is_empty());
    assert_eq!(start(Some("fr")).state().language, "en");
}

#[test]
fn subfolder_for_a_foreign_folder() {
    let run = start(None);
    run.state();
    let s = run.send(OnboardingCommand::SetModelsRoot(PathBuf::from("photos")));
    assert!(s.folder.foreign);
    let s = run.send(OnboardingCommand::UseSubfolder);
    assert_eq!(s.root, PathBuf::from("photos").join(crate::core::onboarding::MODELS_SUBFOLDER));
    assert!(!s.folder.foreign);
}

#[test]
fn download_is_approved_then_finished() {
    let run = start(None);
    run.state();
    run.cmd.send(OnboardingCommand::Download);
    let ev = run.next_event(|e| matches!(e, Event::DownloadApproved(_)));
    assert_eq!(ev, Event::DownloadApproved(vec![DownloadJob::file("u", PathBuf::from("models/f"))]));
    assert_eq!(run.state().download, DownloadPhase::Running);

    run.bus.publish(Event::DownloadFailed(CoreError::Download("x".into())));
    assert_eq!(run.state().download, DownloadPhase::Failed(CoreError::Download("x".into())));
    run.send(OnboardingCommand::Download);
    *run.installed.lock().unwrap() = true;
    run.bus.publish(Event::DownloadFinished);
    let s = run.state();
    assert_eq!(s.download, DownloadPhase::Finished);
    assert!(s.installed("parakeet"));
}

#[test]
fn microphone_step_publishes_levels_and_reports_a_broken_device() {
    let run = start(None);
    run.state();
    for _ in 0..3 {
        run.send(OnboardingCommand::Next);
    }
    run.next_event(|e| matches!(e, Event::AudioLevel(l) if *l > 0.4));
    let s = run.send(OnboardingCommand::SelectDevice("broken".into()));
    assert_eq!(s.step, OnboardingStep::Microphone);
    assert_eq!(s.devices, vec!["USB".to_owned()]);
    assert!(s.mic_error.is_some());
}

#[test]
fn finish_publishes_the_settings() {
    let run = start(Some("ru"));
    run.state();
    run.send(OnboardingCommand::ChooseModels(ModelsChoice::Manual));
    run.send(OnboardingCommand::SelectDevice("USB".into()));
    run.cmd.send(OnboardingCommand::Finish);
    let Event::OnboardingFinished(s) = run.next_event(|e| matches!(e, Event::OnboardingFinished(_))) else {
        unreachable!()
    };
    assert_eq!((s.ui.language.as_str(), s.created_with.as_str(), s.capture.device.as_str()), ("ru", "9.9.9", "USB"));
}

#[test]
fn cancel_is_requested_and_resets_the_download() {
    let run = start(None);
    run.state();
    run.send(OnboardingCommand::Download);
    run.cmd.send(OnboardingCommand::CancelDownload);
    run.next_event(|e| *e == Event::DownloadCancelRequested);
    run.bus.publish(Event::DownloadCancelled);
    run.next_event(|e| matches!(e, Event::Onboarding(s) if s.download == DownloadPhase::NotStarted));
}
