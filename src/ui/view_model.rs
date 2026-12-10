//! Window state, built only from `Event`s (Art. 6.2), plus UI-local state (edit buffers,
//! which window is open).

use std::time::{Duration, Instant};

use crate::core::error::{CoreError, HotkeyState};
use crate::core::events::{Command, Event};
use crate::core::{catalog, version, whats_new};
use crate::core::types::{rtf, ActiveDevice, CaptureInfo, DownloadJob, FileCheck, MetricsSnapshot, ModelStatus, Settings};
use crate::ui::components::download_indicator::DownloadProgress;

/// Audio levels kept for the meter (more than its bars).
pub const LEVEL_HISTORY: usize = 64;
/// How long a notice ("Copied") stays visible.
pub const NOTICE_TIME: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq)]
pub enum ModelState {
    NotLoaded,
    Loading,
    Ready { engine: String, load_secs: f32 },
    /// STT unloaded after idle time; a recording wakes it.
    Sleeping { engine: String },
    /// A recording is running while the STT model loads.
    Waking { engine: String },
    /// Loading failed; `files_missing` tells absent files from files that did not load.
    Failed { error: CoreError, files_missing: bool },
}

#[derive(Debug, Clone, PartialEq)]
pub enum DownloadState {
    Hidden,
    /// Install was pressed in the Models section: the files of `model` await confirmation.
    Offer { model: String, jobs: Vec<DownloadJob> },
    Running(DownloadProgress),
}

#[derive(Debug, Clone, PartialEq)]
pub enum SessionState {
    Idle,
    Recording(CaptureInfo),
    Finishing,
    /// The LLM is rewriting the transcript.
    Processing,
}

/// What the window shows as its overall state (amber plan, section 3: state map).
#[derive(Debug, Clone, PartialEq)]
pub enum AppStatus {
    ModelsLoading,
    /// The model of the current speech language is downloading.
    Downloading(DownloadProgress),
    /// Model files are missing; the reason.
    ModelsMissing(CoreError),
    /// Model files exist but failed to load; the reason.
    ModelsFailed(CoreError),
    Ready,
    Recording,
    Finishing,
    Processing,
    TextReady,
    /// The shown text was rewritten by the LLM.
    Processed,
    /// The last error; the transcript is kept.
    Error(CoreError),
}

/// Short-lived confirmations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    Copied,
    DownloadComplete,
}

/// Sections of the settings window (UI-local state).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    General,
    Language,
    Audio,
    Models,
    PostProcessing,
    Hotkeys,
    Widget,
    Advanced,
    About,
}

impl SettingsSection {
    pub const ALL: [SettingsSection; 9] = [
        Self::General,
        Self::Language,
        Self::Audio,
        Self::Models,
        Self::PostProcessing,
        Self::Hotkeys,
        Self::Widget,
        Self::Advanced,
        Self::About,
    ];
}

/// Model catalog filter of the Models section (UI-local state).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CatalogFilter {
    #[default]
    All,
    Installed,
    NotInstalled,
}

/// UI-local text fields; committed to settings by an explicit action.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Edits {
    pub hotkey: String,
    pub cancel_hotkey: String,
    pub models_root: String,
    pub llm_base_url: String,
    pub llm_model: String,
}

#[derive(Debug, Clone)]
pub struct ViewModel {
    pub settings: Option<Settings>,
    pub model: ModelState,
    pub download: DownloadState,
    /// Installed state of the catalog models, from `Event::Catalog`.
    pub catalog: Vec<ModelStatus>,
    pub catalog_filter: CatalogFilter,
    pub session: SessionState,

    /// The shown text: the transcript, or the LLM's version of it.
    pub transcript: String,
    /// The transcript while `transcript` holds the processed text.
    original: Option<String>,
    pub audio_secs: f32,
    pub decode_secs: f32,
    pub last_rtf: Option<f32>,

    pub devices: Vec<String>,
    /// The input device the next recording uses (from the pipeline).
    pub active_device: ActiveDevice,
    /// `None` until the binder reports.
    pub hotkey: Option<HotkeyState>,
    pub edits: Edits,
    /// Open settings window and its section.
    pub settings_window: Option<SettingsSection>,
    /// The model card shown over the whole settings window.
    pub model_card: Option<&'static str>,
    /// The card was just opened: start at its top.
    pub model_card_fresh: bool,
    /// Model being re-hashed by Verify.
    pub verifying: Option<String>,
    /// Last Verify result per model, file by file.
    pub checks: std::collections::HashMap<String, Vec<(String, FileCheck)>>,
    /// The widget button was double-clicked: bring the widget back to the main window.
    pub widget_reset: bool,
    pub release_notes: ReleaseNotesUi,

    pub metrics: MetricsSnapshot,
    last_error: Option<CoreError>,
    notice: Option<(Notice, Instant)>,

    /// Recent `AudioLevel` values of the current session, newest last.
    pub levels: Vec<f32>,
    /// Set by `SessionStarted`; cleared when capture stops.
    recording_since: Option<Instant>,
    /// Length of the last recording, shown after it stops.
    recorded: Duration,
}

#[derive(Debug, Clone, Default)]
pub struct ReleaseNotesUi {
    /// The overlay over the transcript.
    pub open: bool,
    /// The history modal over the settings window, and whether it starts at its top.
    pub history: bool,
    pub history_fresh: bool,
    checked: bool,
    seen_by_recording: bool,
}

impl Default for ViewModel {
    fn default() -> Self {
        Self {
            settings: None,
            model: ModelState::NotLoaded,
            download: DownloadState::Hidden,
            catalog: Vec::new(),
            catalog_filter: CatalogFilter::All,
            session: SessionState::Idle,
            transcript: String::new(),
            original: None,
            audio_secs: 0.0,
            decode_secs: 0.0,
            last_rtf: None,
            devices: Vec::new(),
            active_device: ActiveDevice::default(),
            hotkey: None,
            edits: Edits::default(),
            settings_window: None,
            model_card: None,
            model_card_fresh: false,
            verifying: None,
            checks: std::collections::HashMap::new(),
            widget_reset: false,
            release_notes: ReleaseNotesUi::default(),
            metrics: MetricsSnapshot::default(),
            last_error: None,
            notice: None,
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

    pub fn processing(&self) -> bool {
        self.session == SessionState::Processing
    }

    pub fn processed(&self) -> bool {
        self.original.is_some()
    }

    pub fn models_ready(&self) -> bool {
        matches!(self.model, ModelState::Ready { .. })
    }

    pub fn models_sleeping(&self) -> bool {
        matches!(self.model, ModelState::Sleeping { .. })
    }

    /// Record is available with loaded or sleeping models and no session running or finishing;
    /// while the LLM processes, only when the hidden `block_recording` setting is off.
    pub fn can_record(&self) -> bool {
        let blocked = self.settings.as_ref().is_none_or(|s| s.llm.block_recording);
        let free = !self.busy() || (self.processing() && !blocked);
        (self.models_ready() || self.models_sleeping()) && free
    }

    pub fn status(&self) -> AppStatus {
        match (&self.session, &self.model, &self.download) {
            (SessionState::Recording(_), ..) => AppStatus::Recording,
            (SessionState::Finishing, ..) => AppStatus::Finishing,
            (SessionState::Processing, ..) => AppStatus::Processing,
            (_, _, DownloadState::Running(p)) if self.for_current_model(p) => AppStatus::Downloading(p.clone()),
            (_, ModelState::Failed { error, files_missing: true }, _) => AppStatus::ModelsMissing(error.clone()),
            (_, ModelState::Failed { error, files_missing: false }, _) => AppStatus::ModelsFailed(error.clone()),
            (_, ModelState::NotLoaded | ModelState::Loading, _) => AppStatus::ModelsLoading,
            _ => match &self.last_error {
                Some(e) => AppStatus::Error(e.clone()),
                None if self.processed() => AppStatus::Processed,
                None if !self.transcript.is_empty() => AppStatus::TextReady,
                None => AppStatus::Ready,
            },
        }
    }

    /// The download feeds the current language's model or the VAD model (unknown = yes).
    fn for_current_model(&self, p: &DownloadProgress) -> bool {
        let (Some(dest), Some(s)) = (&p.dest, &self.settings) else {
            return true;
        };
        dest.starts_with(s.stt_dir()) || *dest == catalog::vad_path(&s.models.root)
    }

    /// The current notice, if still fresh.
    pub fn notice(&self, now: Instant) -> Option<Notice> {
        self.notice
            .filter(|(_, at)| now.saturating_duration_since(*at) < NOTICE_TIME)
            .map(|(n, _)| n)
    }

    pub fn rtf_total(&self) -> Option<f32> {
        (self.audio_secs > 0.0).then(|| rtf(self.decode_secs, self.audio_secs))
    }

    pub fn model_status(&self, id: &str) -> Option<&ModelStatus> {
        self.catalog.iter().find(|m| m.id == id)
    }

    pub fn installed(&self, id: &str) -> bool {
        self.model_status(id).is_some_and(|m| m.installed)
    }

    pub fn verified(&self, id: &str) -> bool {
        self.model_status(id).is_some_and(|m| m.verified)
    }

    /// Install pressed: show the files to confirm, or nothing when nothing is missing.
    pub fn offer_install(&mut self, model: &str) {
        let jobs = self.model_status(model).map(|m| m.downloads.clone()).unwrap_or_default();
        if !jobs.is_empty() {
            self.download = DownloadState::Offer { model: model.to_owned(), jobs };
        }
    }

    fn ui_language(&self) -> &str {
        self.settings.as_ref().map_or("", |s| s.ui.language.as_str())
    }

    /// Release notes the user has not seen; empty until the settings arrive.
    pub fn unseen_notes(&self) -> Vec<whats_new::ReleaseNotes> {
        self.settings.as_ref().map_or_else(Vec::new, |s| whats_new::unseen(&s.last_seen_version, &s.ui.language))
    }

    pub fn notes_history(&self) -> Vec<whats_new::ReleaseNotes> {
        whats_new::history(self.ui_language())
    }

    /// Closes the overlay and stores the notes as seen.
    pub fn mark_notes_seen(&mut self) -> Option<Command> {
        self.release_notes.open = false;
        self.change_settings(|s| s.last_seen_version = whats_new::seen_mark(version::RELEASE))
    }

    /// The store command owed after a recording closed the notes.
    pub fn take_notes_seen_by_recording(&mut self) -> Option<Command> {
        std::mem::take(&mut self.release_notes.seen_by_recording).then(|| self.mark_notes_seen()).flatten()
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
            Event::ModelsSleeping => self.model = ModelState::Sleeping { engine: self.engine() },
            Event::ModelsWaking => self.model = ModelState::Waking { engine: self.engine() },
            Event::ModelsReady { engine, load_secs } => {
                self.model = ModelState::Ready { engine, load_secs };
                self.last_error = None;
            }
            Event::ModelsFailed { error, files_missing } => self.model = ModelState::Failed { error, files_missing },
            Event::Catalog(models) => self.catalog = models,
            Event::DownloadApproved(_) | Event::DownloadProgress { .. } => {
                if let Some(p) = DownloadProgress::from_event(&event) {
                    self.download = DownloadState::Running(p);
                }
            }
            Event::DownloadCancelled => self.download = DownloadState::Hidden,
            Event::DownloadCancelRequested => {}
            Event::VerifyRequested { id, .. } => self.verifying = Some(id),
            Event::ModelVerified { id, files } => {
                let official = !files.is_empty() && files.iter().all(|(_, c)| *c == FileCheck::Official);
                if let Some(m) = self.catalog.iter_mut().find(|m| m.id == id) {
                    m.verified = m.installed && official;
                }
                self.verifying = None;
                self.checks.insert(id, files);
            }
            Event::DownloadFinished => {
                self.download = DownloadState::Hidden;
                self.notice = Some((Notice::DownloadComplete, now));
            }
            Event::DownloadFailed(e) => {
                self.download = DownloadState::Hidden;
                // The files are still missing; the reason is the download error.
                self.model = ModelState::Failed { error: e, files_missing: true };
            }
            Event::SettingsChanged(s) => {
                self.edits = Edits {
                    hotkey: s.hotkey.binding.clone(),
                    cancel_hotkey: s.hotkey.cancel_binding.clone(),
                    models_root: s.models.root.display().to_string(),
                    llm_base_url: s.llm.base_url.clone(),
                    llm_model: s.llm.model.clone(),
                };
                self.settings = Some(s);
                if !std::mem::replace(&mut self.release_notes.checked, true) {
                    self.release_notes.open = !self.unseen_notes().is_empty();
                }
            }
            Event::Devices { names, active } => {
                self.devices = names;
                self.active_device = active;
            }
            Event::HotkeyStatus(state) => self.hotkey = Some(state),
            Event::SessionStarted(info) => {
                if let Some(original) = self.original.take() {
                    self.transcript = original;
                }
                self.session = SessionState::Recording(info);
                if !self.unseen_notes().is_empty() {
                    self.release_notes.open = false;
                    self.release_notes.seen_by_recording = true;
                }
                self.last_error = None;
                self.levels.clear();
                self.recording_since = Some(now);
                self.recorded = Duration::ZERO;
            }
            Event::AudioLevel(level) => {
                self.levels.push(level);
                let excess = self.levels.len().saturating_sub(LEVEL_HISTORY);
                self.levels.drain(..excess);
            }
            Event::SpeechActive(_) => {}
            Event::PhraseReady { phrase: p, appended } => {
                self.transcript.push_str(&appended);
                self.audio_secs += p.audio_secs;
                self.decode_secs += p.decode_secs;
                self.last_rtf = Some(p.rtf());
            }
            Event::SessionFinishing => {
                self.stop_timer(now);
                self.session = SessionState::Finishing;
            }
            Event::SessionStopped { .. } => {
                self.stop_timer(now);
                self.levels.clear();
                self.session = SessionState::Idle;
            }
            Event::TranscriptCleared => {
                self.transcript.clear();
                self.original = None;
                self.audio_secs = 0.0;
                self.decode_secs = 0.0;
                self.last_rtf = None;
                self.last_error = None;
            }
            Event::ProcessingRequested { .. } => {
                self.session = SessionState::Processing;
                self.last_error = None;
            }
            Event::ProcessingFinished { text } => {
                self.original = Some(std::mem::replace(&mut self.transcript, text));
                self.session = SessionState::Idle;
            }
            Event::ProcessingFailed(_) | Event::ProcessingCancelled => self.session = SessionState::Idle,
            Event::ProcessingStarted | Event::ProcessingCancelRequested | Event::PipelineFinished { .. } => {}
            Event::CopyRequested { .. } => {}
            Event::Copied => {
                self.notice = Some((Notice::Copied, now));
                self.last_error = None;
            }
            Event::Metrics(m) => self.metrics = m,
            Event::Error(e) => self.last_error = Some(e),
            Event::Onboarding(_) | Event::OnboardingFinished(_) => {}
        }
    }

    fn engine(&self) -> String {
        match &self.model {
            ModelState::Ready { engine, .. } | ModelState::Sleeping { engine } | ModelState::Waking { engine } => engine.clone(),
            _ => String::new(),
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
    use crate::core::types::{DownloadStage, Phrase};

    fn phrase(t: &str) -> Event {
        let text = t.to_owned();
        Event::PhraseReady { phrase: Phrase { text: text.clone(), audio_secs: 2.0, decode_secs: 0.5, pause_before_secs: 0.0 }, appended: text }
    }

    fn info() -> CaptureInfo {
        CaptureInfo { device_name: "mic".into(), sample_rate: 48_000, channels: 1 }
    }

    fn ready() -> ViewModel {
        let mut vm = ViewModel::default();
        vm.apply(Event::ModelsReady { engine: "e".into(), load_secs: 1.0 });
        vm
    }

    #[test]
    fn session_lifecycle_and_transcript() {
        let mut vm = ViewModel::default();
        vm.apply(Event::SessionStarted(info()));
        assert!(vm.recording());
        vm.apply(phrase("hello"));
        vm.apply(phrase(" world"));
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
    fn status_follows_the_state_map() {
        let mut vm = ViewModel::default();
        assert_eq!(vm.status(), AppStatus::ModelsLoading);
        assert!(!vm.can_record());
        let missing = CoreError::ModelFileMissing("m/encoder.onnx".into());
        vm.apply(Event::ModelsFailed { error: missing.clone(), files_missing: true });
        assert_eq!(vm.status(), AppStatus::ModelsMissing(missing));
        assert!(!vm.can_record());
        let bad = CoreError::ModelLoad("m".into());
        vm.apply(Event::ModelsFailed { error: bad.clone(), files_missing: false });
        assert_eq!(vm.status(), AppStatus::ModelsFailed(bad));
        assert!(!vm.can_record());

        let mut vm = ready();
        assert_eq!(vm.status(), AppStatus::Ready);
        assert!(vm.can_record());
        vm.apply(Event::SessionStarted(info()));
        assert_eq!(vm.status(), AppStatus::Recording);
        vm.apply(phrase("hi"));
        vm.apply(Event::SessionFinishing);
        assert_eq!(vm.status(), AppStatus::Finishing);
        assert!(!vm.can_record(), "no new recording while finishing");
        vm.apply(Event::SessionStopped { transcript: "hi".into() });
        assert_eq!(vm.status(), AppStatus::TextReady);
    }

    #[test]
    fn sleeping_model_still_records() {
        let mut vm = ready();
        vm.apply(Event::ModelsSleeping);
        assert_eq!(vm.model, ModelState::Sleeping { engine: "e".into() });
        assert_eq!(vm.status(), AppStatus::Ready);
        assert!(vm.can_record() && vm.models_sleeping());
        vm.apply(Event::ModelsWaking);
        vm.apply(Event::SessionStarted(info()));
        assert_eq!(vm.status(), AppStatus::Recording);
        assert!(!vm.models_sleeping());
        vm.apply(Event::ModelsReady { engine: "e".into(), load_secs: 1.5 });
        assert!(vm.models_ready());
    }

    #[test]
    fn errors_keep_the_transcript_and_clear_on_success() {
        let mut vm = ready();
        vm.apply(phrase("keep me"));
        vm.apply(Event::Error(CoreError::Clipboard("busy".into())));
        assert_eq!(vm.status(), AppStatus::Error(CoreError::Clipboard("busy".into())));
        assert_eq!(vm.transcript, "keep me");
        assert!(vm.can_record());
        vm.apply(Event::Copied);
        assert_eq!(vm.status(), AppStatus::TextReady);
    }

    #[test]
    fn notice_expires() {
        let mut vm = ready();
        let t0 = Instant::now();
        vm.apply_at(Event::Copied, t0);
        assert_eq!(vm.notice(t0 + Duration::from_secs(1)), Some(Notice::Copied));
        assert_eq!(vm.notice(t0 + NOTICE_TIME), None);
    }

    #[test]
    fn download_progress_is_a_status() {
        let mut vm = ViewModel::default();
        vm.apply(Event::DownloadApproved(Vec::new()));
        assert_eq!(vm.status(), AppStatus::Downloading(DownloadProgress::default()));
        let ev = Event::DownloadProgress { name: "a.onnx".into(), dest: "m/a.onnx".into(), stage: DownloadStage::Downloading, done: 1_048_576, total: None };
        vm.apply(ev.clone());
        assert_eq!(vm.status(), AppStatus::Downloading(DownloadProgress::from_event(&ev).unwrap()));
    }

    #[test]
    fn download_of_another_model_is_not_the_status() {
        let mut vm = ready();
        let s = Settings::default();
        vm.apply(Event::SettingsChanged(s.clone()));
        let other = catalog::model("qwen3").unwrap().dir(&s.models.root).join("encoder.int8.onnx");
        vm.apply(Event::DownloadProgress { name: "e".into(), dest: other, stage: DownloadStage::Downloading, done: 1, total: None });
        assert_ne!(std::mem::discriminant(&vm.status()), std::mem::discriminant(&AppStatus::Downloading(DownloadProgress::default())));
        let current = s.stt_dir().join("encoder.int8.onnx");
        vm.apply(Event::DownloadProgress { name: "e".into(), dest: current, stage: DownloadStage::Downloading, done: 1, total: None });
        assert!(matches!(vm.status(), AppStatus::Downloading(_)));
    }

    #[test]
    fn install_offers_only_missing_files() {
        let mut vm = ViewModel::default();
        let job = DownloadJob::file("u", "d".into());
        vm.apply(Event::Catalog(vec![
            ModelStatus { id: "parakeet".into(), installed: false, verified: false, downloads: vec![job.clone()] },
            ModelStatus { id: "qwen3".into(), installed: true, verified: false, downloads: Vec::new() },
        ]));
        assert!(vm.installed("qwen3") && !vm.installed("parakeet") && !vm.installed("nope"));
        vm.offer_install("qwen3");
        assert_eq!(vm.download, DownloadState::Hidden);
        vm.offer_install("parakeet");
        assert_eq!(vm.download, DownloadState::Offer { model: "parakeet".into(), jobs: vec![job] });
    }

    #[test]
    fn timer_runs_from_session_start_and_freezes_on_stop() {
        let mut vm = ViewModel::default();
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        assert_eq!(vm.elapsed_secs(at(0)), 0.0);
        vm.apply_at(Event::SessionStarted(info()), at(10));
        assert_eq!(vm.elapsed_secs(at(75)), 65.0);
        vm.apply_at(Event::SessionFinishing, at(80));
        vm.apply_at(Event::SessionStopped { transcript: String::new() }, at(82));
        assert_eq!(vm.elapsed_secs(at(500)), 70.0);
        // A new session starts from zero.
        vm.apply_at(Event::SessionStarted(info()), at(600));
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
        vm.apply(Event::SessionStarted(info()));
        assert!(vm.levels.is_empty());
    }

    #[test]
    fn release_notes_open_once_for_an_old_config_and_store_the_seen_mark() {
        let mut vm = ViewModel::default();
        vm.apply(Event::SettingsChanged(Settings::default()));
        assert_eq!(vm.release_notes.open, !whats_new::history("en").is_empty());
        let mark = whats_new::seen_mark(version::RELEASE);
        assert!(matches!(vm.mark_notes_seen(), Some(Command::ApplySettings(s)) if s.last_seen_version == mark));
        assert!(!vm.release_notes.open);
    }

    #[test]
    fn release_notes_stay_closed_when_seen() {
        let mut vm = ViewModel::default();
        let mut s = Settings::default();
        s.last_seen_version = whats_new::seen_mark(version::RELEASE);
        vm.apply(Event::SettingsChanged(s));
        assert!(!vm.release_notes.open);
        assert!(vm.unseen_notes().is_empty());
        vm.apply(Event::SessionStarted(info()));
        assert!(vm.take_notes_seen_by_recording().is_none());
    }

    #[test]
    fn recording_closes_release_notes_and_marks_them_seen() {
        let mut vm = ViewModel::default();
        vm.apply(Event::SettingsChanged(Settings::default()));
        if vm.unseen_notes().is_empty() {
            return;
        }
        vm.apply(Event::SessionStarted(info()));
        assert!(!vm.release_notes.open);
        assert!(matches!(vm.take_notes_seen_by_recording(), Some(Command::ApplySettings(_))));
        assert!(vm.take_notes_seen_by_recording().is_none());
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

    #[test]
    fn llm_processing_blocks_recording_and_shows_the_processed_text() {
        let mut vm = ready();
        vm.apply(Event::SettingsChanged(Settings::default()));
        vm.apply(Event::SessionStarted(info()));
        vm.apply(phrase("ну привет"));
        vm.apply(Event::SessionStopped { transcript: "ну привет".into() });
        vm.apply(Event::ProcessingRequested { transcript: "ну привет".into(), language: "ru".into(), profile: "for-human".into() });
        assert_eq!(vm.status(), AppStatus::Processing);
        assert!(!vm.can_record());

        vm.apply(Event::ProcessingFinished { text: "Привет.".into() });
        assert_eq!(vm.transcript, "Привет.");
        assert_eq!(vm.status(), AppStatus::Processed);
        assert!(vm.can_record());

        // A new recording continues the original transcript, not the processed text.
        vm.apply(Event::SessionStarted(info()));
        assert_eq!(vm.transcript, "ну привет");
        vm.apply(Event::TranscriptCleared);
        assert!(!vm.processed() && vm.transcript.is_empty());
    }

    #[test]
    fn failed_or_cancelled_processing_keeps_the_transcript() {
        for end in [Event::ProcessingCancelled, Event::ProcessingFailed(CoreError::LlmEmpty)] {
            let mut vm = ready();
            vm.apply(phrase("текст"));
            vm.apply(Event::ProcessingRequested { transcript: "текст".into(), language: "ru".into(), profile: "for-human".into() });
            vm.apply(end);
            assert_eq!(vm.transcript, "текст");
            assert!(!vm.processing() && !vm.processed());
        }
    }
}
