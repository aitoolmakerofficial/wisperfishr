//! `OnboardingController`: the single entry point for onboarding commands (Art. 4.1.1).

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use crate::core::bus::EventBus;
use crate::core::catalog;
use crate::core::error::CoreError;
use crate::core::events::Event;
use crate::core::onboarding::{
    self, DownloadPhase, ModelsChoice, OnboardingCommand, OnboardingState, OnboardingStep,
};
use crate::core::types::{FolderReport, Settings};

use super::mic::MicCheck;
use super::{OnboardingFactory, OnboardingStart};

enum Inbox {
    Command(OnboardingCommand),
    Bus(Event),
    MicFailed(CoreError),
    DevicesTick,
}

const DEVICE_POLL: Duration = if cfg!(test) { Duration::from_millis(50) } else { Duration::from_secs(2) };

struct Controller {
    state: OnboardingState,
    factory: OnboardingFactory,
    bus: EventBus,
    inbox: Sender<Inbox>,
    version: String,
    mic: Option<MicCheck>,
}

/// Start the controller thread; it publishes the first `Event::Onboarding` right away.
pub fn spawn(
    start: OnboardingStart,
    factory: OnboardingFactory,
    bus: EventBus,
    commands: Receiver<OnboardingCommand>,
) -> std::io::Result<()> {
    let (inbox_tx, inbox_rx) = mpsc::channel();

    let forward = inbox_tx.clone();
    thread::Builder::new().name("onboarding-commands".into()).spawn(move || {
        for cmd in commands {
            if forward.send(Inbox::Command(cmd)).is_err() {
                return;
            }
        }
    })?;

    let events = bus.subscribe();
    let forward = inbox_tx.clone();
    thread::Builder::new().name("onboarding-events".into()).spawn(move || {
        for ev in events {
            let wanted = matches!(ev, Event::DownloadFinished | Event::DownloadFailed(_) | Event::DownloadCancelled);
            if wanted && forward.send(Inbox::Bus(ev)).is_err() {
                return;
            }
        }
    })?;

    let tick = inbox_tx.clone();
    thread::Builder::new().name("onboarding-device-poll".into()).spawn(move || loop {
        thread::sleep(DEVICE_POLL);
        if tick.send(Inbox::DevicesTick).is_err() {
            return;
        }
    })?;

    let state = OnboardingState {
        step: OnboardingStep::Language,
        language: onboarding::interface_language(start.system_language.as_deref()),
        choice: ModelsChoice::Download,
        root: start.default_root,
        folder: FolderReport::default(),
        catalog: Vec::new(),
        download: DownloadPhase::NotStarted,
        devices: Vec::new(),
        device: String::new(),
        mic_error: None,
    };
    let mut c = Controller { state, factory, bus, inbox: inbox_tx, version: start.version, mic: None };
    thread::Builder::new().name("onboarding".into()).spawn(move || {
        c.recheck();
        c.publish();
        c.run(inbox_rx);
    })?;
    Ok(())
}

impl Controller {
    fn run(&mut self, inbox: Receiver<Inbox>) {
        for msg in inbox {
            let finished = match msg {
                Inbox::Command(OnboardingCommand::Finish) => true,
                Inbox::Command(cmd) => {
                    self.on_command(cmd);
                    false
                }
                Inbox::Bus(ev) => {
                    self.on_bus(ev);
                    false
                }
                Inbox::MicFailed(e) => {
                    self.mic = None;
                    self.state.mic_error = Some(e);
                    false
                }
                Inbox::DevicesTick => {
                    if self.state.step != OnboardingStep::Microphone || !self.refresh_devices() {
                        continue;
                    }
                    false
                }
            };
            if finished {
                return self.finish();
            }
            self.publish();
        }
    }

    fn publish(&self) {
        self.bus.publish(Event::Onboarding(self.state.clone()));
    }

    fn on_command(&mut self, cmd: OnboardingCommand) {
        match cmd {
            OnboardingCommand::SetLanguage(code) => self.state.language = code,
            OnboardingCommand::Next => self.go(self.state.step.next()),
            OnboardingCommand::Back => self.go(self.state.step.back()),
            OnboardingCommand::ChooseModels(choice) => {
                self.state.choice = choice;
                self.recheck();
            }
            OnboardingCommand::SetModelsRoot(root) => {
                if self.state.download != DownloadPhase::Running {
                    self.state.root = root;
                    self.recheck();
                }
            }
            OnboardingCommand::UseSubfolder => {
                if self.state.download != DownloadPhase::Running {
                    self.state.root = onboarding::subfolder(&self.state.root);
                    self.recheck();
                }
            }
            OnboardingCommand::Download => self.download(),
            OnboardingCommand::CancelDownload => self.bus.publish(Event::DownloadCancelRequested),
            OnboardingCommand::Recheck => self.recheck(),
            OnboardingCommand::SelectDevice(name) => {
                self.state.device = name;
                if self.state.step == OnboardingStep::Microphone {
                    self.start_mic();
                }
            }
            OnboardingCommand::Finish => {}
        }
    }

    fn on_bus(&mut self, ev: Event) {
        match ev {
            Event::DownloadFinished => {
                self.state.download = DownloadPhase::Finished;
                self.recheck();
            }
            Event::DownloadFailed(e) => {
                self.state.download = DownloadPhase::Failed(e);
                self.recheck();
            }
            Event::DownloadCancelled => {
                self.state.download = DownloadPhase::NotStarted;
                self.recheck();
            }
            _ => {}
        }
    }

    fn go(&mut self, step: OnboardingStep) {
        if step == self.state.step {
            return;
        }
        self.state.step = step;
        if step == OnboardingStep::Microphone {
            self.refresh_devices();
            self.start_mic();
        } else {
            self.mic = None;
        }
    }

    fn recheck(&mut self) {
        let root = &self.state.root;
        self.state.folder = self.factory.models.inspect(root);
        self.state.catalog = self.factory.models.catalog_status(root);
    }

    /// Consent given (Art. 8.2): the downloader listener fetches what is missing.
    fn download(&mut self) {
        if self.state.download == DownloadPhase::Running {
            return;
        }
        let jobs = self.factory.models.install_jobs(&self.state.root, catalog::default_model().id);
        if jobs.is_empty() {
            self.state.download = DownloadPhase::Finished;
            return self.recheck();
        }
        self.state.download = DownloadPhase::Running;
        self.bus.publish(Event::DownloadApproved(jobs));
    }

    /// Returns true when the list changed.
    fn refresh_devices(&mut self) -> bool {
        let names = (self.factory.list_devices)();
        if names == self.state.devices {
            return false;
        }
        self.state.devices = names;
        true
    }

    fn start_mic(&mut self) {
        self.mic = None;
        self.state.mic_error = None;
        let mut s = Settings::default();
        s.capture.device = self.state.device.clone();
        let started = (self.factory.capture)(&s).and_then(|capture| {
            let (tx, rx) = mpsc::channel();
            let inbox = self.inbox.clone();
            thread::Builder::new()
                .name("onboarding-mic-errors".into())
                .spawn(move || {
                    if let Ok(e) = rx.recv() {
                        let _ = inbox.send(Inbox::MicFailed(e));
                    }
                })?;
            MicCheck::start(capture, (self.factory.resampler)(), self.bus.clone(), tx)
        });
        match started {
            Ok(mic) => self.mic = Some(mic),
            Err(e) => self.state.mic_error = Some(e),
        }
    }

    fn finish(&mut self) {
        self.mic = None;
        let settings = onboarding::finished_settings(&self.state, &self.version);
        self.bus.publish(Event::OnboardingFinished(settings));
    }
}
