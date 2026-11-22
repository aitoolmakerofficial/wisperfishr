//! Window state, built only from `Event`s (Art. 6.2), plus UI-local edit buffers.

use std::time::{Duration, Instant};

use crate::core::events::{Command, Event};

/// Audio levels kept for the meter (more than its bars).
pub const LEVEL_HISTORY: usize = 64;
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

    /// Recent `AudioLevel` values of the current session, newest last.
    pub levels: Vec<f32>,
    /// Set by `SessionStarted`; cleared when capture stops.
    recording_since: Option<Instant>,
    /// Length of the last recording, shown after it stops.
    recorded: Duration,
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
            levels: Vec::new(),
            recording_since: None,
            recorded: Duration::ZERO,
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

    /// Recording time: running while capturing, frozen after Stop.
    pub fn elapsed_secs(&self, now: Instant) -> f32 {
        self.recording_since
            .map_or(self.recorded, |since| now.saturating_duration_since(since))
            .as_secs_f32()
    }

    pub fn apply(&mut self, event: Event) {
        self.apply_at(event, Instant::now());
    }

    /// `apply` with an explicit clock (tests).
    pub fn apply_at(&mut self, event: Event, now: Instant) {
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
                self.levels.clear();
                self.recording_since = Some(now);
                self.recorded = Duration::ZERO;
            }
            Event::AudioLevel(level) => {
                self.levels.push(level);
                let excess = self.levels.len().saturating_sub(LEVEL_HISTORY);
                self.levels.drain(..excess);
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
                self.stop_timer(now);
                self.session = SessionState::Finishing;
                self.status = "finishing transcription…".into();
            }
            Event::SessionStopped { .. } => {
                self.stop_timer(now);
                self.levels.clear();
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

    fn stop_timer(&mut self, now: Instant) {
        if let Some(since) = self.recording_since.take() {
            self.recorded = now.saturating_duration_since(since);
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
    fn timer_runs_from_session_start_and_freezes_on_stop() {
        let mut vm = ViewModel::default();
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let info = CaptureInfo { device_name: "mic".into(), sample_rate: 48_000, channels: 1 };
        assert_eq!(vm.elapsed_secs(at(0)), 0.0);
        vm.apply_at(Event::SessionStarted(info.clone()), at(10));
        assert_eq!(vm.elapsed_secs(at(75)), 65.0);
        vm.apply_at(Event::SessionFinishing, at(80));
        vm.apply_at(Event::SessionStopped { transcript: String::new() }, at(82));
        assert_eq!(vm.elapsed_secs(at(500)), 70.0);
        // A new session starts from zero.
        vm.apply_at(Event::SessionStarted(info), at(600));
        assert_eq!(vm.elapsed_secs(at(600)), 0.0);
    }

    #[test]
    fn levels_keep_a_bounded_window_per_session() {
        let mut vm = ViewModel::default();
        for i in 0..(LEVEL_HISTORY + 10) {
            vm.apply(Event::AudioLevel(i as f32 / 100.0));
        }
        assert_eq!(vm.levels.len(), LEVEL_HISTORY);
        assert_eq!(vm.levels.last(), Some(&((LEVEL_HISTORY + 9) as f32 / 100.0)));
        let info = CaptureInfo { device_name: "mic".into(), sample_rate: 48_000, channels: 1 };
        vm.apply(Event::SessionStarted(info));
        assert!(vm.levels.is_empty());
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
