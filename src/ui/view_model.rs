//! Window state, built only from `Event`s (Art. 6.2), plus UI-local edit buffers.

use crate::core::events::{Command, Event};
use crate::core::types::{rtf, CaptureInfo, DownloadJob, MetricsSnapshot, Settings};

#[derive(Debug, Clone, PartialEq)]
pub enum ModelState {
    NotLoaded,
    Loading,
    Ready { engine: String, load_secs: f32 },
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum DownloadState {
    Hidden,
    Offer(Vec<DownloadJob>),
    Running(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum SessionState {
    Idle,
    Recording(CaptureInfo),
    Finishing,
}

/// UI-local text fields; committed to settings by an explicit action.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Edits {
    pub hotkey: String,
    pub model_dir: String,
    pub vad_model: String,
}

#[derive(Debug, Clone)]
pub struct ViewModel {
    pub settings: Option<Settings>,
    pub model: ModelState,
    pub download: DownloadState,
    pub session: SessionState,
    pub speech: bool,

    pub transcript: String,
    pub audio_secs: f32,
    pub decode_secs: f32,
    pub last_rtf: Option<f32>,

    pub devices: Vec<String>,
    pub hotkey_active: bool,
    pub hotkey_status: String,
    pub edits: Edits,

    pub metrics: MetricsSnapshot,
    pub status: String,
}

impl Default for ViewModel {
    fn default() -> Self {
        Self {
            settings: None,
            model: ModelState::NotLoaded,
            download: DownloadState::Hidden,
            session: SessionState::Idle,
            speech: false,
            transcript: String::new(),
            audio_secs: 0.0,
            decode_secs: 0.0,
            last_rtf: None,
            devices: Vec::new(),
            hotkey_active: false,
            hotkey_status: String::new(),
            edits: Edits::default(),
            metrics: MetricsSnapshot::default(),
            status: String::new(),
        }
    }
}

impl ViewModel {
    pub fn recording(&self) -> bool {
        matches!(self.session, SessionState::Recording(_))
    }

    pub fn busy(&self) -> bool {
        !matches!(self.session, SessionState::Idle)
    }

    pub fn models_ready(&self) -> bool {
        matches!(self.model, ModelState::Ready { .. })
    }

    pub fn rtf_total(&self) -> Option<f32> {
        (self.audio_secs > 0.0).then(|| rtf(self.decode_secs, self.audio_secs))
    }

    /// A settings change goes through the controller (Art. 7.2).
    pub fn change_settings(&self, change: impl FnOnce(&mut Settings)) -> Option<Command> {
        let mut s = self.settings.clone()?;
        change(&mut s);
        (Some(&s) != self.settings.as_ref()).then_some(Command::ApplySettings(s))
    }

    pub fn apply(&mut self, event: Event) {
        match event {
            Event::ModelsLoading => self.model = ModelState::Loading,
            Event::ModelsReady { engine, load_secs } => {
                self.model = ModelState::Ready { engine, load_secs }
            }
            Event::ModelsFailed(e) => self.model = ModelState::Failed(e),
            Event::DownloadOffer(jobs) => self.download = DownloadState::Offer(jobs),
            Event::DownloadApproved(_) => self.download = DownloadState::Running("starting…".into()),
            Event::DownloadProgress { name, done, total } => {
                let mib = |b: u64| b as f64 / 1_048_576.0;
                self.download = DownloadState::Running(match total {
                    Some(t) => format!("{name}: {:.1} / {:.1} MiB", mib(done), mib(t)),
                    None => format!("{name}: {:.1} MiB", mib(done)),
                });
            }
            Event::DownloadFinished => {
                self.download = DownloadState::Hidden;
                self.status = "download complete".into();
            }
            Event::DownloadFailed(e) => {
                self.download = DownloadState::Hidden;
                self.model = ModelState::Failed(format!("download failed: {e}"));
            }
            Event::SettingsChanged(s) => {
                self.edits = Edits {
                    hotkey: s.hotkey.binding.clone(),
                    model_dir: s.stt.model_dir.display().to_string(),
                    vad_model: s.vad.model.display().to_string(),
                };
                self.settings = Some(s);
            }
            Event::Devices(d) => self.devices = d,
            Event::HotkeyStatus { active, message } => {
                self.hotkey_active = active;
                self.hotkey_status = message;
            }
            Event::SessionStarted(info) => {
                self.status = format!("recording: {} @ {} Hz", info.device_name, info.sample_rate);
                self.session = SessionState::Recording(info);
            }
            Event::SpeechActive(s) => self.speech = s,
            Event::PhraseReady(p) => {
                if !self.transcript.is_empty() {
                    self.transcript.push(' ');
                }
                self.transcript.push_str(&p.text);
                self.audio_secs += p.audio_secs;
                self.decode_secs += p.decode_secs;
                self.last_rtf = Some(p.rtf());
            }
            Event::SessionFinishing => {
                self.session = SessionState::Finishing;
                self.status = "finishing transcription…".into();
            }
            Event::SessionStopped { .. } => {
                self.session = SessionState::Idle;
                self.speech = false;
                self.status = "done".into();
            }
            Event::TranscriptCleared => {
                self.transcript.clear();
                self.audio_secs = 0.0;
                self.decode_secs = 0.0;
                self.last_rtf = None;
            }
            Event::CopyRequested { .. } => {}
            Event::Copied => self.status = "transcript copied to clipboard".into(),
            Event::Metrics(m) => self.metrics = m,
            Event::Error(e) => self.status = e,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::types::Phrase;

    fn phrase(t: &str) -> Event {
        Event::PhraseReady(Phrase { text: t.into(), audio_secs: 2.0, decode_secs: 0.5 })
    }

    #[test]
    fn session_lifecycle_and_transcript() {
        let mut vm = ViewModel::default();
        let info = CaptureInfo { device_name: "mic".into(), sample_rate: 48_000, channels: 1 };
        vm.apply(Event::SessionStarted(info));
        assert!(vm.recording());
        vm.apply(phrase("hello"));
        vm.apply(phrase("world"));
        assert_eq!(vm.transcript, "hello world");
        assert_eq!(vm.rtf_total(), Some(0.25));
        vm.apply(Event::SessionFinishing);
        assert!(vm.busy() && !vm.recording());
        vm.apply(Event::SessionStopped { transcript: "hello world".into() });
        assert!(!vm.busy());
        vm.apply(Event::TranscriptCleared);
        assert!(vm.transcript.is_empty());
        assert_eq!(vm.rtf_total(), None);
    }

    #[test]
    fn settings_fill_edits_and_change_produces_command() {
        let mut vm = ViewModel::default();
        assert!(vm.change_settings(|s| s.clipboard.auto_copy = true).is_none());
        vm.apply(Event::SettingsChanged(Settings::default()));
        assert_eq!(vm.edits.hotkey, "Ctrl+Shift+Space");
        assert!(matches!(
            vm.change_settings(|s| s.clipboard.auto_copy = true),
            Some(Command::ApplySettings(s)) if s.clipboard.auto_copy
        ));
        // No-op change sends nothing.
        assert!(vm.change_settings(|_| {}).is_none());
    }
}
