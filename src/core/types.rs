//! Data that flows through the dictation pipeline and the event bus.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::catalog::{self, CatalogModel};

/// Sample rate required by the STT and VAD models.
pub const MODEL_SAMPLE_RATE: u32 = 16_000;

/// Raw audio from the capture device, interleaved, at the device rate.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioFrame {
    pub samples: Vec<f32>,
    pub channels: u16,
    pub sample_rate: u32,
}

/// Result of starting audio capture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureInfo {
    pub device_name: String,
    pub sample_rate: u32,
    pub channels: u16,
}

/// One speech segment cut by the VAD: mono, 16 kHz.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub samples_16k: Vec<f32>,
    /// Silence since the previous segment of the session; 0 after a cut at the maximum duration.
    pub pause_before_secs: f32,
}

impl Segment {
    pub fn duration_secs(&self) -> f32 {
        self.samples_16k.len() as f32 / MODEL_SAMPLE_RATE as f32
    }
}

/// Recognized text of one segment.
#[derive(Debug, Clone, PartialEq)]
pub struct Phrase {
    pub text: String,
    pub audio_secs: f32,
    pub decode_secs: f32,
    /// From the segment: silence before this phrase.
    pub pause_before_secs: f32,
}

impl Phrase {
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

/// Resource usage sample.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MetricsSnapshot {
    /// Process CPU, % of all logical cores (0..=100).
    pub process_cpu: f32,
    /// System CPU, % of all logical cores (0..=100).
    pub system_cpu: f32,
    /// Process resident memory, MiB.
    pub process_mem_mib: f32,
}

/// A file to download, only after user confirmation (Art. 8.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadJob {
    pub url: String,
    /// The file, or the model folder when `unpack` is not empty.
    pub dest: PathBuf,
    /// Expected SHA-256 (hex); a mismatch rejects the download.
    pub sha256: Option<String>,
    pub bytes: Option<u64>,
    /// Archive: names of the files taken from it into `dest`; empty = a plain file.
    pub unpack: Vec<String>,
}

impl DownloadJob {
    pub fn file(url: &str, dest: PathBuf) -> Self {
        Self { url: url.into(), dest, sha256: None, bytes: None, unpack: Vec::new() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadStage {
    Downloading,
    Verifying,
    Installing,
}

/// One model file compared with the officially supported release (hashes in `catalog`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileCheck {
    /// Matches the official SHA-256.
    Official,
    /// Differs from the official file: the user's own copy, used at their own risk.
    Different { sha256: String },
    Missing,
    /// The catalog has no official hash for this file.
    NoReference { sha256: String },
}

/// What the models folder looks like before anything is downloaded into it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FolderReport {
    pub exists: bool,
    /// Not empty and without the models layout (`stt`, `vad`): probably not a models folder.
    pub foreign: bool,
    /// Files can be created there (or in its nearest existing parent).
    pub writable: bool,
    /// Free space on its drive; `None` when unknown.
    pub free_bytes: Option<u64>,
}

/// Installed state of one catalog model (or the VAD model, `catalog::VAD_ID`) and what its
/// Install would download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelStatus {
    pub id: String,
    pub installed: bool,
    /// Every file matches the official SHA-256 of the supported release.
    pub verified: bool,
    pub downloads: Vec<DownloadJob>,
}

// ---------------------------------------------------------------------------
// Settings (Art. 7). Plain data; persistence lives in features/settings.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// App version that created the config on first launch; empty for older configs.
    pub created_with: String,
    /// Last release whose release notes the user has seen; empty for configs from 2.0.0 and older.
    pub last_seen_version: String,
    /// Expected spoken language (ISO 639-1). Metadata only for engines without a language hint.
    pub expected_language: String,
    /// Selected speech languages (ISO 639-1): offered on the main screen and as the current
    /// (expected) language. Empty = all.
    pub selected_languages: Vec<String>,
    pub ui: UiSettings,
    pub capture: CaptureSettings,
    pub stt: SttSettings,
    pub vad: VadSettings,
    pub postprocess: PostProcessSettings,
    pub clipboard: ClipboardSettings,
    pub hotkey: HotkeySettings,
    pub llm: LlmSettings,
    pub models: ModelsSettings,
    pub sound_cues: SoundCuesSettings,
    pub logging: LoggingSettings,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoundCuesSettings {
    pub enabled: bool,
    /// "synth" now; "wav_files" later.
    pub provider: String,
    /// Tick after the transcript was copied.
    pub on_copied: bool,
    pub on_error: bool,
    /// 0.0 ..= 1.0
    pub volume: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoggingSettings {
    /// Log file path; empty = no file log. Never contains transcript text or audio (Art. 8.1).
    pub path: PathBuf,
    /// "error", "warn", "info", "debug".
    pub level: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UiSettings {
    pub clear_on_start: bool,
    /// The koi illustration behind the transcript.
    pub background_art: bool,
    /// Interface language: "ru", "en", "de", "el" or "sk".
    pub language: String,
    pub color_scheme: ColorScheme,
    pub paragraphs: ParagraphSettings,
    /// Optional color overrides file; relative = next to the config. Empty = none.
    pub theme_file: PathBuf,
    /// Overrides read from `theme_file` at startup; not written back to the config.
    pub theme_colors: ThemeColors,
    pub widget: WidgetSettings,
}

/// How recognized phrases are split into paragraphs; taken when a recording starts.
#[derive(Debug, Clone, PartialEq)]
pub struct ParagraphSettings {
    pub enabled: bool,
    pub mode: ParagraphMode,
    pub pause_secs: f32,
    pub sentences: u32,
    pub words: u32,
}

impl ParagraphSettings {
    pub const PAUSE_SECS: (f32, f32) = (0.5, 10.0);
    pub const SENTENCES: (u32, u32) = (1, 20);
    pub const WORDS: (u32, u32) = (10, 500);

    pub fn clamped(mut self) -> Self {
        self.pause_secs = self.pause_secs.clamp(Self::PAUSE_SECS.0, Self::PAUSE_SECS.1);
        self.sentences = self.sentences.clamp(Self::SENTENCES.0, Self::SENTENCES.1);
        self.words = self.words.clamp(Self::WORDS.0, Self::WORDS.1);
        self
    }
}

impl Default for ParagraphSettings {
    fn default() -> Self {
        Self { enabled: false, mode: ParagraphMode::Pauses, pause_secs: 1.5, sentences: 3, words: 60 }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ParagraphMode {
    #[default]
    Pauses,
    Sentences,
    Words,
}

impl ParagraphMode {
    pub const ALL: [ParagraphMode; 3] = [Self::Pauses, Self::Sentences, Self::Words];

    pub fn code(self) -> &'static str {
        match self {
            Self::Pauses => "pauses",
            Self::Sentences => "sentences",
            Self::Words => "words",
        }
    }

    /// Unknown codes fall back to the default.
    pub fn from_code(code: &str) -> Self {
        Self::ALL.into_iter().find(|m| m.code() == code).unwrap_or_default()
    }
}

/// A predefined palette of the whole interface.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ColorScheme {
    #[default]
    Amber,
    Graphite,
    Paper,
    Light,
    Contrast,
}

impl ColorScheme {
    pub const ALL: [ColorScheme; 5] = [Self::Amber, Self::Graphite, Self::Paper, Self::Light, Self::Contrast];

    pub fn code(self) -> &'static str {
        match self {
            Self::Amber => "amber",
            Self::Graphite => "graphite",
            Self::Paper => "paper",
            Self::Light => "light",
            Self::Contrast => "contrast",
        }
    }

    /// Unknown codes fall back to the default.
    pub fn from_code(code: &str) -> Self {
        Self::ALL.into_iter().find(|s| s.code() == code).unwrap_or_default()
    }
}

/// The floating widget: a small window with the record button and the audio level.
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetSettings {
    pub enabled: bool,
    pub always_on_top: bool,
    /// Top-left corner on the desktop, logical points; `None` = next to the main window.
    pub position: Option<[f32; 2]>,
}

impl Default for WidgetSettings {
    fn default() -> Self {
        Self { enabled: false, always_on_top: true, position: None }
    }
}

/// Default name of the optional theme file next to the config.
pub const DEFAULT_THEME_FILE: &str = "theme.toml";

/// Color roles of the UI theme that `theme.toml` may override (amber token catalog names).
pub const THEME_COLOR_ROLES: [&str; 20] = [
    "desktop",
    "window",
    "surface",
    "surface-raised",
    "surface-hover",
    "border",
    "border-strong",
    "text",
    "muted",
    "faint",
    "accent",
    "accent-hover",
    "accent-ink",
    "accent-soft",
    "danger",
    "danger-soft",
    "danger-border",
    "success",
    "overlay",
    "illustration",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    /// Parses `#rrggbb`.
    pub fn from_hex(s: &str) -> Option<Self> {
        let hex = s.strip_prefix('#')?;
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        Some(Self { r: byte(0)?, g: byte(2)?, b: byte(4)? })
    }
}

/// Theme color overrides: only the overridden roles (from `THEME_COLOR_ROLES`), validated.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThemeColors(pub BTreeMap<String, Rgb>);

#[derive(Debug, Clone, PartialEq)]
pub struct CaptureSettings {
    pub provider: String,
    /// Input device chosen by the user (the current one); empty = system default.
    pub device: String,
    /// Favorite input device; used whenever it is connected. Empty = none.
    pub favorite_device: String,
}

/// Why an input device is the one the next recording uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceSource {
    Favorite,
    Current,
    SystemDefault,
}

/// The input device the next recording uses, chosen by the dictation pipeline from the
/// favorite, the current choice and the connected devices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveDevice {
    /// Exact name of a connected device; empty = system default.
    pub name: String,
    pub source: DeviceSource,
    /// A favorite is set but not connected.
    pub favorite_missing: bool,
    /// A current device is set but not connected.
    pub current_missing: bool,
}

impl Default for ActiveDevice {
    fn default() -> Self {
        Self { name: String::new(), source: DeviceSource::SystemDefault, favorite_missing: false, current_missing: false }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SttSettings {
    /// 0 = logical cores / 2 (at least 1).
    pub num_threads: u32,
    /// Unload the model after this many idle seconds; 0 = keep it loaded.
    pub unload_after_secs: u32,
}

impl SttSettings {
    pub fn effective_threads(&self) -> i32 {
        if self.num_threads > 0 {
            return self.num_threads as i32;
        }
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        (cores / 2).max(1) as i32
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VadSettings {
    pub provider: String,
    pub threshold: f32,
    /// Silence (seconds) that closes a speech segment.
    pub min_silence_duration: f32,
    pub min_speech_duration: f32,
    /// Hard cap for one segment (seconds) when the speaker never pauses.
    pub max_speech_duration: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PostProcessSettings {
    /// Provider names applied in order. Empty = no post-processing.
    pub chain: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipboardSettings {
    /// Copy the full transcript once after Stop (Art. 4.6).
    pub auto_copy: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HotkeySettings {
    /// e.g. "Ctrl+Shift+Space" or "F9". Empty = off.
    pub binding: String,
    /// Cancel hotkey. Empty = off.
    pub cancel_binding: String,
}

/// LLM processing of the whole transcript after Stop.
#[derive(Debug, Clone, PartialEq)]
pub struct LlmSettings {
    pub enabled: bool,
    pub show_button: bool,
    /// Built-in profile id.
    pub profile: String,
    /// "openai_compat" now; "llama_cpp" later.
    pub backend: String,
    /// Server root; requests go to `<base_url>/v1/chat/completions`.
    pub base_url: String,
    /// Model id sent to the server; empty = the server's loaded model.
    pub model: String,
    pub reasoning: bool,
    pub timeout_secs: u32,
    /// Start is refused while processing runs. Not shown in the settings window.
    pub block_recording: bool,
}

impl Default for LlmSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            show_button: true,
            profile: "for-human".into(),
            backend: "openai_compat".into(),
            base_url: "http://127.0.0.1:1234".into(),
            model: String::new(),
            reasoning: false,
            timeout_secs: 120,
            block_recording: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelsSettings {
    /// The models folder; every model has a fixed place inside it (`core::catalog`).
    pub root: PathBuf,
    /// Language code → catalog model id, for `catalog::ASSIGNABLE_LANGUAGES`.
    pub languages: BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            created_with: String::new(),
            last_seen_version: String::new(),
            expected_language: "en".into(),
            selected_languages: vec!["ru".into(), "en".into()],
            ui: UiSettings {
                clear_on_start: true,
                background_art: true,
                language: "ru".into(),
                color_scheme: ColorScheme::Amber,
                paragraphs: ParagraphSettings::default(),
                theme_file: PathBuf::from(DEFAULT_THEME_FILE),
                theme_colors: ThemeColors::default(),
                widget: WidgetSettings::default(),
            },
            capture: CaptureSettings { provider: "cpal".into(), device: String::new(), favorite_device: String::new() },
            stt: SttSettings {
                num_threads: 0,
                unload_after_secs: 0,
            },
            vad: VadSettings {
                provider: "silero".into(),
                threshold: 0.5,
                min_silence_duration: 0.5,
                min_speech_duration: 0.25,
                max_speech_duration: 20.0,
            },
            postprocess: PostProcessSettings::default(),
            clipboard: ClipboardSettings { auto_copy: false },
            hotkey: HotkeySettings { binding: "Ctrl+Shift+Space".into(), cancel_binding: "Ctrl+Shift+X".into() },
            llm: LlmSettings::default(),
            models: ModelsSettings {
                root: PathBuf::from("models"),
                languages: catalog::ASSIGNABLE_LANGUAGES
                    .iter()
                    .map(|l| ((*l).to_owned(), catalog::DEFAULT_MODEL.to_owned()))
                    .collect(),
            },
            sound_cues: SoundCuesSettings {
                enabled: true,
                provider: "synth".into(),
                on_copied: true,
                on_error: true,
                volume: 0.3,
            },
            logging: LoggingSettings { path: PathBuf::from("rustyfish.log"), level: "info".into() },
        }
    }
}

impl Settings {
    /// The model assigned to `language`; Parakeet when unassigned or incompatible.
    pub fn model_for(&self, language: &str) -> &'static CatalogModel {
        self.models
            .languages
            .get(language)
            .and_then(|id| catalog::model(id))
            .filter(|m| m.recognizes(language))
            .unwrap_or_else(catalog::default_model)
    }

    /// The STT model of the current speech language.
    pub fn stt_model(&self) -> &'static CatalogModel {
        self.model_for(&self.expected_language)
    }

    pub fn stt_dir(&self) -> PathBuf {
        self.stt_model().dir(&self.models.root)
    }

    pub fn vad_path(&self) -> PathBuf {
        catalog::vad_path(&self.models.root)
    }

    /// Same STT model and engine options: changing only the unload delay needs no reload.
    pub fn same_stt(&self, other: &Self) -> bool {
        self.stt_dir() == other.stt_dir() && self.stt.num_threads == other.stt.num_threads
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threads_at_least_one() {
        assert!(Settings::default().stt.effective_threads() >= 1);
    }

    #[test]
    fn current_language_selects_the_assigned_model() {
        let mut s = Settings::default();
        s.models.languages.insert("ru".into(), "qwen3".into());
        s.expected_language = "ru".into();
        assert_eq!(s.stt_model().id, "qwen3");
        s.expected_language = "en".into();
        assert_eq!(s.stt_model().id, "parakeet");
        s.expected_language = "sk".into();
        s.models.languages.insert("sk".into(), "qwen3".into());
        assert_eq!(s.stt_model().id, "parakeet", "qwen3 does not recognize sk");
        let mut t = s.clone();
        t.expected_language = "ru".into();
        assert!(!s.same_stt(&t));
    }

    #[test]
    fn rtf_basic() {
        assert!((rtf(1.0, 4.0) - 0.25).abs() < 1e-6);
        assert_eq!(rtf(1.0, 0.0), 0.0);
    }

    #[test]
    fn rgb_from_hex() {
        assert_eq!(Rgb::from_hex("#ffb642"), Some(Rgb { r: 0xff, g: 0xb6, b: 0x42 }));
        assert_eq!(Rgb::from_hex("#FFB642"), Some(Rgb { r: 0xff, g: 0xb6, b: 0x42 }));
        for bad in ["ffb642", "#ffb64", "#ffb6420", "#ggb642", "", "#", "#ффb6"] {
            assert_eq!(Rgb::from_hex(bad), None, "{bad}");
        }
    }

    #[test]
    fn segment_duration() {
        let s = Segment { samples_16k: vec![0.0; 8_000], pause_before_secs: 0.0 };
        assert!((s.duration_secs() - 0.5).abs() < 1e-6);
    }
}
