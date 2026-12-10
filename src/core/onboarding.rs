//! First launch (onboarding): steps, state and the settings it produces.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

use super::{catalog, whats_new};
use super::error::CoreError;
use super::types::{FolderReport, ModelStatus, Settings};

/// Interface languages the app is translated to.
pub const UI_LANGUAGE_CODES: [&str; 5] = ["ru", "en", "de", "el", "sk"];

/// Subfolder offered when the chosen folder does not look like a models folder.
pub const MODELS_SUBFOLDER: &str = "WhisperFish R models";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnboardingStep {
    Language,
    Models,
    HowTo,
    Microphone,
    Done,
}

impl OnboardingStep {
    pub const ALL: [Self; 5] = [Self::Language, Self::Models, Self::HowTo, Self::Microphone, Self::Done];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    pub fn next(self) -> Self {
        Self::ALL.get(self.index() + 1).copied().unwrap_or(self)
    }

    pub fn back(self) -> Self {
        self.index().checked_sub(1).map_or(self, |i| Self::ALL[i])
    }
}

/// How the user gets the models.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelsChoice {
    Download,
    HaveModels,
    Manual,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DownloadPhase {
    NotStarted,
    Running,
    Finished,
    Failed(CoreError),
}

/// Everything the onboarding screen shows; published as `Event::Onboarding`.
#[derive(Debug, Clone, PartialEq)]
pub struct OnboardingState {
    pub step: OnboardingStep,
    /// Interface language; the screen switches to it at once.
    pub language: String,
    pub choice: ModelsChoice,
    pub root: PathBuf,
    pub folder: FolderReport,
    /// Installed state of the catalog models in `root`.
    pub catalog: Vec<ModelStatus>,
    pub download: DownloadPhase,
    pub devices: Vec<String>,
    /// Chosen input device; empty = system default.
    pub device: String,
    /// The microphone check could not open the device.
    pub mic_error: Option<CoreError>,
}

impl OnboardingState {
    pub fn installed(&self, id: &str) -> bool {
        self.catalog.iter().any(|m| m.id == id && m.installed)
    }

    /// Bytes of the default download: the Parakeet archive and the VAD model.
    pub fn download_bytes() -> u64 {
        catalog::default_model().archive.as_ref().map_or(0, |a| a.bytes) + catalog::VAD_BYTES
    }

    /// Disk space after installation.
    pub fn installed_bytes() -> u64 {
        u64::from(catalog::default_model().installed_mb.unwrap_or(0)) * 1_000_000 + catalog::VAD_BYTES
    }

    /// Disk space while installing: the archive and the unpacked files.
    pub fn peak_bytes() -> u64 {
        Self::download_bytes() + Self::installed_bytes()
    }

    /// Not enough free space to install (unknown space never blocks).
    pub fn low_space(&self) -> bool {
        self.folder.free_bytes.is_some_and(|free| free < Self::peak_bytes())
    }
}

/// What the onboarding screen can ask of `OnboardingController`.
#[derive(Debug, Clone, PartialEq)]
pub enum OnboardingCommand {
    SetLanguage(String),
    Next,
    Back,
    ChooseModels(ModelsChoice),
    SetModelsRoot(PathBuf),
    /// Use `MODELS_SUBFOLDER` inside the chosen folder.
    UseSubfolder,
    /// The user agreed to download (Art. 8.2); also Retry after a failure.
    Download,
    CancelDownload,
    Recheck,
    SelectDevice(String),
    Finish,
}

/// Cloneable handle for sending commands to the onboarding controller.
#[derive(Clone)]
pub struct OnboardingSender {
    tx: Sender<OnboardingCommand>,
}

impl OnboardingSender {
    pub fn channel() -> (Self, Receiver<OnboardingCommand>) {
        let (tx, rx) = mpsc::channel();
        (Self { tx }, rx)
    }

    pub fn send(&self, cmd: OnboardingCommand) -> bool {
        self.tx.send(cmd).is_ok()
    }
}

/// The interface language for a system language code: it when translated, otherwise English.
pub fn interface_language(system: Option<&str>) -> String {
    system
        .map(|c| c.trim().to_ascii_lowercase())
        .filter(|c| UI_LANGUAGE_CODES.contains(&c.as_str()))
        .unwrap_or_else(|| "en".into())
}

/// Settings written when onboarding finishes.
pub fn finished_settings(state: &OnboardingState, created_with: &str) -> Settings {
    let mut s = Settings::default();
    s.created_with = created_with.to_owned();
    s.last_seen_version = whats_new::seen_mark(created_with);
    s.ui.language = state.language.clone();
    let speech = if catalog::default_model().recognizes(&state.language) { state.language.clone() } else { "en".into() };
    s.selected_languages = vec![speech.clone()];
    if speech != "en" {
        s.selected_languages.push("en".into());
    }
    s.expected_language = speech;
    s.models.root = state.root.clone();
    s.capture.device = state.device.clone();
    s.clipboard.auto_copy = true;
    s.sound_cues.enabled = true;
    s.ui.widget.enabled = false;
    s
}

/// `root` with the offered subfolder.
pub fn subfolder(root: &Path) -> PathBuf {
    root.join(MODELS_SUBFOLDER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_go_in_fixed_order() {
        assert_eq!(OnboardingStep::Language.back(), OnboardingStep::Language);
        assert_eq!(OnboardingStep::Language.next(), OnboardingStep::Models);
        assert_eq!(OnboardingStep::Models.next(), OnboardingStep::HowTo);
        assert_eq!(OnboardingStep::HowTo.next(), OnboardingStep::Microphone);
        assert_eq!(OnboardingStep::Microphone.next(), OnboardingStep::Done);
        assert_eq!(OnboardingStep::Done.next(), OnboardingStep::Done);
        assert_eq!(OnboardingStep::Done.back(), OnboardingStep::Microphone);
    }

    #[test]
    fn system_language_or_english() {
        assert_eq!(interface_language(Some("ru")), "ru");
        assert_eq!(interface_language(Some("SK")), "sk");
        assert_eq!(interface_language(Some("fr")), "en");
        assert_eq!(interface_language(None), "en");
    }

    fn state(lang: &str) -> OnboardingState {
        OnboardingState {
            step: OnboardingStep::Done,
            language: lang.into(),
            choice: ModelsChoice::Download,
            root: PathBuf::from("m"),
            folder: FolderReport::default(),
            catalog: Vec::new(),
            download: DownloadPhase::NotStarted,
            devices: Vec::new(),
            device: "USB".into(),
            mic_error: None,
        }
    }

    #[test]
    fn finished_settings_use_the_choices_and_defaults() {
        let s = finished_settings(&state("de"), "1.7.0");
        assert_eq!(s.created_with, "1.7.0");
        assert_eq!(s.last_seen_version, whats_new::seen_mark("1.7.0"));
        assert_eq!(s.ui.language, "de");
        assert_eq!(s.expected_language, "de");
        assert_eq!(s.selected_languages, vec!["de".to_owned(), "en".to_owned()]);
        assert_eq!(s.models.root, PathBuf::from("m"));
        assert_eq!(s.capture.device, "USB");
        assert!(s.clipboard.auto_copy && s.sound_cues.enabled && !s.ui.widget.enabled);
        assert_eq!(finished_settings(&state("en"), "x").selected_languages, vec!["en".to_owned()]);
    }

    #[test]
    fn low_space_only_when_known_and_short() {
        let mut st = state("en");
        assert!(!st.low_space());
        st.folder.free_bytes = Some(1);
        assert!(st.low_space());
        st.folder.free_bytes = Some(OnboardingState::peak_bytes());
        assert!(!st.low_space());
    }
}
