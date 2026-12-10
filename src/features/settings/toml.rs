//! `config.toml` persistence (Art. 7). The file format is a DTO; the app works with
//! `core::Settings`.
//!
//! v2 (current): `[ui]` and one `[features.<feature>]` section per feature.
//! v1 (MVP, flat): read once, backed up to `config.toml.bak`, rewritten as v2.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::catalog;
use crate::core::error::CoreError;
use crate::core::types::{
    CaptureSettings, ClipboardSettings, HotkeySettings, LlmSettings, LoggingSettings,
    ModelsSettings, PostProcessSettings, Settings, SoundCuesSettings, SttSettings, ThemeColors,
    ColorScheme, ParagraphMode, ParagraphSettings, UiSettings, VadSettings, DEFAULT_THEME_FILE, WidgetSettings,
};

const VERSION: u32 = 2;

pub struct TomlProvider {
    path: PathBuf,
}

impl TomlProvider {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Missing file = defaults. A v1 file is migrated to v2 (original kept as `.bak`).
    pub fn load(&self) -> Result<Settings, CoreError> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Settings::default()),
            Err(e) => return Err(e.into()),
        };
        let (settings, format) = parse(&text)?;
        if format == Format::V1 {
            migrate(&self.path, &text, &settings)?;
        }
        Ok(settings)
    }

    /// Reads the optional `[ui] theme_file` (relative = next to the config) into
    /// `settings.ui.theme_colors`. Problems come back as one `CoreError::Theme`; the
    /// affected roles keep their default colors.
    pub fn load_theme(&self, settings: &mut Settings) -> Option<CoreError> {
        let file = &settings.ui.theme_file;
        if file.as_os_str().is_empty() {
            return None;
        }
        let path = match self.path.parent() {
            Some(dir) if file.is_relative() => dir.join(file),
            _ => file.clone(),
        };
        let optional = file == Path::new(DEFAULT_THEME_FILE);
        let (colors, problem) = super::theme::load(&path, optional);
        settings.ui.theme_colors = colors;
        problem
    }

    pub fn save(&self, s: &Settings) -> Result<(), CoreError> {
        if let Some(parent) = self.path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&self.path, to_toml(s)?)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    V1,
    V2,
}

fn config_err(e: impl std::fmt::Display) -> CoreError {
    CoreError::Config(e.to_string())
}

fn parse(text: &str) -> Result<(Settings, Format), CoreError> {
    let table: ::toml::Table = ::toml::from_str(text).map_err(config_err)?;
    let is_v2 = table.contains_key("features") || table.contains_key("version");
    if is_v2 {
        let f: FileV2 = ::toml::from_str(text).map_err(config_err)?;
        if f.version > VERSION {
            return Err(CoreError::Config(format!(
                "config version {} is newer than supported ({VERSION})",
                f.version
            )));
        }
        Ok((f.into(), Format::V2))
    } else {
        let f: FileV1 = ::toml::from_str(text).map_err(config_err)?;
        Ok((f.into(), Format::V1))
    }
}

fn migrate(path: &Path, original: &str, s: &Settings) -> Result<(), CoreError> {
    let mut bak = path.as_os_str().to_owned();
    bak.push(".bak");
    std::fs::write(PathBuf::from(bak), original)?;
    std::fs::write(path, to_toml(s)?)?;
    log::info!("config migrated from v1 to v2 (backup: config.toml.bak)");
    Ok(())
}

#[cfg(test)]
fn from_toml(text: &str) -> Result<Settings, CoreError> {
    parse(text).map(|(s, _)| s)
}

pub fn to_toml(s: &Settings) -> Result<String, CoreError> {
    ::toml::to_string_pretty(&FileV2::from(s)).map_err(config_err)
}

// ---------------------------------------------------------------------------
// v2
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct FileV2 {
    version: u32,
    #[serde(skip_serializing_if = "String::is_empty")]
    created_with: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    last_seen_version: String,
    expected_language: String,
    /// Read under its first name too (written for a few hours on 2026-11-22).
    #[serde(alias = "favorite_languages")]
    selected_languages: Vec<String>,
    ui: UiV2,
    features: FeaturesV2,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct UiV2 {
    clear_on_start: bool,
    background_art: bool,
    language: String,
    color_scheme: String,
    theme_file: PathBuf,
    /// `[ui.widget]`; a table, so it stays after the plain values.
    widget: WidgetV2,
    paragraphs: ParagraphsV2,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct ParagraphsV2 {
    enabled: bool,
    mode: String,
    pause_secs: f32,
    sentences: u32,
    words: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct WidgetV2 {
    enabled: bool,
    always_on_top: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    x: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    y: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct FeaturesV2 {
    capture: CaptureV2,
    stt: SttV2,
    vad: VadV2,
    postprocess: PostProcessV2,
    clipboard: ClipboardV2,
    hotkey: HotkeyV2,
    llm: LlmV2,
    sound_cues: SoundCuesV2,
    logging: LoggingV2,
    models: ModelsV2,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct CaptureV2 {
    provider: String,
    device: String,
    favorite_device: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct SttV2 {
    /// Earlier key; read once to find the models folder, never written.
    #[serde(default, skip_serializing)]
    model_dir: Option<PathBuf>,
    num_threads: u32,
    unload_after_secs: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct VadV2 {
    provider: String,
    threshold: f32,
    min_silence_duration: f32,
    min_speech_duration: f32,
    max_speech_duration: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct PostProcessV2 {
    chain: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct ClipboardV2 {
    auto_copy: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct HotkeyV2 {
    binding: String,
    cancel_binding: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct LlmV2 {
    enabled: bool,
    show_button: bool,
    profile: String,
    backend: String,
    base_url: String,
    model: String,
    reasoning: bool,
    timeout_secs: u32,
    block_recording: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct SoundCuesV2 {
    enabled: bool,
    provider: String,
    on_copied: bool,
    on_error: bool,
    volume: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct LoggingV2 {
    path: PathBuf,
    level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct ModelsV2 {
    /// Absent in files written before the models folder existed.
    #[serde(default)]
    root: Option<PathBuf>,
    languages: BTreeMap<String, String>,
}

/// The models folder; older files derive it from the Parakeet directory they pointed at.
fn models_root(root: Option<PathBuf>, old_parakeet_dir: Option<&Path>) -> PathBuf {
    root.or_else(|| old_parakeet_dir.and_then(catalog::root_from_parakeet_dir))
        .unwrap_or_else(|| Settings::default().models.root)
}

impl From<&Settings> for FileV2 {
    fn from(s: &Settings) -> Self {
        Self {
            version: VERSION,
            created_with: s.created_with.clone(),
            last_seen_version: s.last_seen_version.clone(),
            expected_language: s.expected_language.clone(),
            selected_languages: s.selected_languages.clone(),
            ui: UiV2 {
                clear_on_start: s.ui.clear_on_start,
                background_art: s.ui.background_art,
                language: s.ui.language.clone(),
                color_scheme: s.ui.color_scheme.code().to_owned(),
                theme_file: s.ui.theme_file.clone(),
                paragraphs: ParagraphsV2 {
                    enabled: s.ui.paragraphs.enabled,
                    mode: s.ui.paragraphs.mode.code().to_owned(),
                    pause_secs: s.ui.paragraphs.pause_secs,
                    sentences: s.ui.paragraphs.sentences,
                    words: s.ui.paragraphs.words,
                },
                widget: WidgetV2 {
                    enabled: s.ui.widget.enabled,
                    always_on_top: s.ui.widget.always_on_top,
                    x: s.ui.widget.position.map(|p| p[0]),
                    y: s.ui.widget.position.map(|p| p[1]),
                },
            },
            features: FeaturesV2 {
                capture: CaptureV2 {
                    provider: s.capture.provider.clone(),
                    device: s.capture.device.clone(),
                    favorite_device: s.capture.favorite_device.clone(),
                },
                stt: SttV2 {
                    model_dir: None,
                    num_threads: s.stt.num_threads,
                    unload_after_secs: s.stt.unload_after_secs,
                },
                vad: VadV2 {
                    provider: s.vad.provider.clone(),
                    threshold: s.vad.threshold,
                    min_silence_duration: s.vad.min_silence_duration,
                    min_speech_duration: s.vad.min_speech_duration,
                    max_speech_duration: s.vad.max_speech_duration,
                },
                postprocess: PostProcessV2 { chain: s.postprocess.chain.clone() },
                clipboard: ClipboardV2 { auto_copy: s.clipboard.auto_copy },
                hotkey: HotkeyV2 { binding: s.hotkey.binding.clone(), cancel_binding: s.hotkey.cancel_binding.clone() },
                llm: LlmV2 {
                    enabled: s.llm.enabled,
                    show_button: s.llm.show_button,
                    profile: s.llm.profile.clone(),
                    backend: s.llm.backend.clone(),
                    base_url: s.llm.base_url.clone(),
                    model: s.llm.model.clone(),
                    reasoning: s.llm.reasoning,
                    timeout_secs: s.llm.timeout_secs,
                    block_recording: s.llm.block_recording,
                },
                sound_cues: SoundCuesV2 {
                    enabled: s.sound_cues.enabled,
                    provider: s.sound_cues.provider.clone(),
                    on_copied: s.sound_cues.on_copied,
                    on_error: s.sound_cues.on_error,
                    volume: s.sound_cues.volume,
                },
                logging: LoggingV2 { path: s.logging.path.clone(), level: s.logging.level.clone() },
                models: ModelsV2 {
                    root: Some(s.models.root.clone()),
                    languages: s.models.languages.clone(),
                },
            },
        }
    }
}

impl From<FileV2> for Settings {
    fn from(f: FileV2) -> Self {
        let x = f.features;
        Settings {
            created_with: f.created_with,
            last_seen_version: f.last_seen_version,
            expected_language: f.expected_language,
            selected_languages: f.selected_languages,
            ui: UiSettings {
                clear_on_start: f.ui.clear_on_start,
                background_art: f.ui.background_art,
                language: f.ui.language,
                color_scheme: ColorScheme::from_code(&f.ui.color_scheme),
                paragraphs: ParagraphSettings {
                    enabled: f.ui.paragraphs.enabled,
                    mode: ParagraphMode::from_code(&f.ui.paragraphs.mode),
                    pause_secs: f.ui.paragraphs.pause_secs,
                    sentences: f.ui.paragraphs.sentences,
                    words: f.ui.paragraphs.words,
                }
                .clamped(),
                theme_file: f.ui.theme_file,
                theme_colors: ThemeColors::default(),
                widget: WidgetSettings {
                    enabled: f.ui.widget.enabled,
                    always_on_top: f.ui.widget.always_on_top,
                    position: f.ui.widget.x.zip(f.ui.widget.y).map(|(x, y)| [x, y]),
                },
            },
            capture: CaptureSettings {
                provider: x.capture.provider,
                device: x.capture.device,
                favorite_device: x.capture.favorite_device,
            },
            stt: SttSettings {
                num_threads: x.stt.num_threads,
                unload_after_secs: x.stt.unload_after_secs,
            },
            vad: VadSettings {
                provider: x.vad.provider,
                threshold: x.vad.threshold,
                min_silence_duration: x.vad.min_silence_duration,
                min_speech_duration: x.vad.min_speech_duration,
                max_speech_duration: x.vad.max_speech_duration,
            },
            postprocess: PostProcessSettings { chain: x.postprocess.chain },
            clipboard: ClipboardSettings { auto_copy: x.clipboard.auto_copy },
            hotkey: HotkeySettings { binding: x.hotkey.binding, cancel_binding: x.hotkey.cancel_binding },
            llm: LlmSettings {
                enabled: x.llm.enabled,
                show_button: x.llm.show_button,
                profile: x.llm.profile,
                backend: x.llm.backend,
                base_url: x.llm.base_url,
                model: x.llm.model,
                reasoning: x.llm.reasoning,
                timeout_secs: x.llm.timeout_secs,
                block_recording: x.llm.block_recording,
            },
            models: ModelsSettings {
                root: models_root(x.models.root, x.stt.model_dir.as_deref()),
                languages: x.models.languages,
            },
            sound_cues: SoundCuesSettings {
                enabled: x.sound_cues.enabled,
                provider: x.sound_cues.provider,
                on_copied: x.sound_cues.on_copied,
                on_error: x.sound_cues.on_error,
                volume: x.sound_cues.volume,
            },
            logging: LoggingSettings { path: x.logging.path, level: x.logging.level },
        }
    }
}

/// Every v2 section defaults to the matching part of `Settings::default()`.
macro_rules! default_from_settings {
    ($($ty:ty => |$f:ident| $e:expr;)*) => {$(
        impl Default for $ty {
            fn default() -> Self {
                let $f = FileV2::from(&Settings::default());
                $e
            }
        }
    )*};
}

default_from_settings! {
    FileV2 => |f| f;
    UiV2 => |f| f.ui;
    WidgetV2 => |f| f.ui.widget;
    ParagraphsV2 => |f| f.ui.paragraphs;
    FeaturesV2 => |f| f.features;
    CaptureV2 => |f| f.features.capture;
    SttV2 => |f| f.features.stt;
    VadV2 => |f| f.features.vad;
    ClipboardV2 => |f| f.features.clipboard;
    HotkeyV2 => |f| f.features.hotkey;
    LlmV2 => |f| f.features.llm;
    SoundCuesV2 => |f| f.features.sound_cues;
    LoggingV2 => |f| f.features.logging;
    ModelsV2 => |f| f.features.models;
}

// ---------------------------------------------------------------------------
// v1 (flat, as written by the MVP). Read-only: used for migration.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
struct FileV1 {
    model_dir: PathBuf,
    vad_model: PathBuf,
    expected_language: String,
    num_threads: u32,
    input_device: String,
    auto_copy: bool,
    clear_on_start: bool,
    hotkey: String,
    vad: VadV1,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
struct VadV1 {
    threshold: f32,
    min_silence_duration: f32,
    min_speech_duration: f32,
    max_speech_duration: f32,
}

impl Default for FileV1 {
    fn default() -> Self {
        let s = Settings::default();
        Self {
            model_dir: PathBuf::new(),
            vad_model: PathBuf::new(),
            expected_language: s.expected_language,
            num_threads: s.stt.num_threads,
            input_device: s.capture.device,
            auto_copy: s.clipboard.auto_copy,
            clear_on_start: s.ui.clear_on_start,
            hotkey: s.hotkey.binding,
            vad: VadV1::default(),
        }
    }
}

impl Default for VadV1 {
    fn default() -> Self {
        let v = Settings::default().vad;
        Self {
            threshold: v.threshold,
            min_silence_duration: v.min_silence_duration,
            min_speech_duration: v.min_speech_duration,
            max_speech_duration: v.max_speech_duration,
        }
    }
}

impl From<FileV1> for Settings {
    fn from(f: FileV1) -> Self {
        let mut s = Settings::default();
        s.models.root = models_root(None, Some(&f.model_dir));
        s.stt.num_threads = f.num_threads;
        s.vad.threshold = f.vad.threshold;
        s.vad.min_silence_duration = f.vad.min_silence_duration;
        s.vad.min_speech_duration = f.vad.min_speech_duration;
        s.vad.max_speech_duration = f.vad.max_speech_duration;
        s.expected_language = f.expected_language;
        s.capture.device = f.input_device;
        s.clipboard.auto_copy = f.auto_copy;
        s.ui.clear_on_start = f.clear_on_start;
        s.hotkey.binding = f.hotkey;
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V1: &str = r#"
model_dir = 'Q:\models\parakeet'
vad_model = 'Q:\models\silero_vad.onnx'
expected_language = "ru"
num_threads = 4
input_device = "Mic"
auto_copy = true
clear_on_start = false
hotkey = "F9"

[vad]
min_silence_duration = 1.0
"#;

    #[test]
    fn v2_roundtrip() {
        let mut s = Settings::default();
        s.expected_language = "sk".into();
        s.stt.num_threads = 3;
        s.stt.unload_after_secs = 120;
        s.hotkey.binding = "F9".into();
        s.sound_cues.volume = 0.7;
        s.selected_languages = vec!["de".into(), "uk".into()];
        s.capture.favorite_device = "Микрофон (USB Audio)".into();
        s.ui.background_art = false;
        s.ui.color_scheme = ColorScheme::Contrast;
        s.ui.paragraphs = ParagraphSettings { enabled: true, mode: ParagraphMode::Words, pause_secs: 2.5, sentences: 4, words: 80 };
        s.ui.widget = WidgetSettings { enabled: true, always_on_top: false, position: Some([120.0, -40.5]) };
        s.models.root = PathBuf::from("M:/models");
        s.models.languages.insert("ru".into(), "qwen3".into());
        let text = to_toml(&s).unwrap();
        assert!(text.contains("[features.stt]") && text.contains("[features.models.languages]"));
        assert!(!text.contains("model_dir") && !text.contains("stt_files"));
        assert!(text.contains("selected_languages"));
        assert_eq!(parse(&text).unwrap(), (s, Format::V2));
    }

    #[test]
    fn unknown_color_scheme_falls_back_to_amber() {
        let text = to_toml(&Settings::default()).unwrap().replace("color_scheme = \"amber\"", "color_scheme = \"nope\"");
        assert!(text.contains("\"nope\""));
        assert_eq!(parse(&text).unwrap().0.ui.color_scheme, ColorScheme::Amber);
    }

    #[test]
    fn last_seen_version_is_kept_and_omitted_when_empty() {
        assert!(!to_toml(&Settings::default()).unwrap().contains("last_seen_version"));
        let mut s = Settings::default();
        s.last_seen_version = "2.1.0".into();
        let text = to_toml(&s).unwrap();
        assert!(text.contains("last_seen_version = \"2.1.0\""));
        assert_eq!(from_toml(&text).unwrap().last_seen_version, "2.1.0");
    }

    #[test]
    fn created_with_is_kept_and_omitted_when_empty() {
        assert!(!to_toml(&Settings::default()).unwrap().contains("created_with"));
        let mut s = Settings::default();
        s.created_with = "1.7.0".into();
        let text = to_toml(&s).unwrap();
        assert!(text.contains("created_with = \"1.7.0\""));
        assert_eq!(from_toml(&text).unwrap().created_with, "1.7.0");
    }

    #[test]
    fn v1_is_read_and_detected() {
        let (s, format) = parse(V1).unwrap();
        assert_eq!(format, Format::V1);
        assert_eq!(s.expected_language, "ru");
        assert_eq!(s.stt.num_threads, 4);
        assert_eq!(s.capture.device, "Mic");
        assert!(s.clipboard.auto_copy && !s.ui.clear_on_start);
        assert_eq!(s.hotkey.binding, "F9");
        assert_eq!(s.vad.min_silence_duration, 1.0);
        assert_eq!(s.vad.threshold, Settings::default().vad.threshold);
    }

    #[test]
    fn llm_section_defaults_and_roundtrip() {
        let s = from_toml("version = 2
").unwrap();
        assert_eq!(s.llm, LlmSettings::default());
        assert!(!s.llm.enabled && s.llm.show_button && s.llm.timeout_secs == 120 && s.llm.block_recording);
        assert_eq!(s.hotkey.cancel_binding, "Ctrl+Shift+X");

        let s = from_toml("version = 2
[features.llm]
enabled = true
show_button = false
timeout_secs = 30
[features.hotkey]
cancel_binding = \"\"
").unwrap();
        assert!(s.llm.enabled && !s.llm.show_button);
        assert_eq!(s.llm.timeout_secs, 30);
        assert_eq!(s.llm.base_url, "http://127.0.0.1:1234");
        assert!(s.hotkey.cancel_binding.is_empty());
        assert_eq!(from_toml(&to_toml(&s).unwrap()).unwrap(), s);
    }

    #[test]
    fn partial_v2_uses_defaults() {
        let s = from_toml("version = 2\n[features.clipboard]\nauto_copy = true\n").unwrap();
        assert!(s.clipboard.auto_copy);
        assert_eq!(s.vad, Settings::default().vad);
        assert_eq!(s.selected_languages, Settings::default().selected_languages);
        assert_eq!(s.capture.favorite_device, "");
        assert_eq!(s.ui.widget, WidgetSettings::default());
    }

    #[test]
    fn models_folder_is_derived_from_the_old_parakeet_dir() {
        let old = PathBuf::from("M:/models").join(catalog::default_model().rel_dir);
        let text = format!(
            "version = 2
[features.stt]
provider = \"parakeet\"
model_dir = '{}'
[features.vad]
model = 'x.onnx'
[features.models]
vad_url = \"u\"
",
            old.display()
        );
        let s = from_toml(&text).unwrap();
        assert_eq!(s.models.root, PathBuf::from("M:/models"));
        assert_eq!(s.models.languages, Settings::default().models.languages);
        let unrelated = from_toml("version = 2
[features.stt]
model_dir = 'somewhere'
").unwrap();
        assert_eq!(unrelated.models.root, Settings::default().models.root);
    }

    #[test]
    fn old_favorite_languages_key_is_read() {
        let s = from_toml("version = 2\nfavorite_languages = [\"hu\"]\n").unwrap();
        assert_eq!(s.selected_languages, ["hu"]);
    }

    #[test]
    fn invalid_and_future_versions_are_errors() {
        assert!(from_toml("num_threads = \"x\"").is_err());
        assert!(from_toml("version = 99\n").is_err());
    }

    #[test]
    fn load_migrates_v1_with_backup() {
        let dir = std::env::temp_dir().join(format!("rustyfish-cfg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, V1).unwrap();

        let s = TomlProvider::new(path.clone()).load().unwrap();
        assert_eq!(s.hotkey.binding, "F9");
        assert_eq!(std::fs::read_to_string(dir.join("config.toml.bak")).unwrap(), V1);
        let rewritten = std::fs::read_to_string(&path).unwrap();
        assert!(rewritten.contains("version = 2"));
        assert_eq!(from_toml(&rewritten).unwrap(), s);

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn theme_file_is_read_next_to_the_config() {
        let dir = std::env::temp_dir().join(format!("rustyfish-theme-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = TomlProvider::new(dir.join("config.toml"));

        // Default name, no file: no overrides, no message.
        let mut s = Settings::default();
        assert_eq!(store.load_theme(&mut s), None);
        assert!(s.ui.theme_colors.0.is_empty());

        std::fs::write(dir.join("theme.toml"), "[colors]\naccent = \"#4fc3f7\"\nbogus = \"#000000\"\n")
            .unwrap();
        let problem = store.load_theme(&mut s);
        assert!(problem.is_some_and(|p| p.to_string().contains("bogus")));
        assert_eq!(s.ui.theme_colors.0.keys().collect::<Vec<_>>(), ["accent"]);

        // A custom name that does not exist is reported.
        s.ui.theme_file = PathBuf::from("mine.toml");
        assert!(store.load_theme(&mut s).is_some());
        assert!(s.ui.theme_colors.0.is_empty());

        // Theme colors are not written into config.toml; theme_file is.
        let mut with_colors = Settings::default();
        store.load_theme(&mut with_colors);
        let text = to_toml(&with_colors).unwrap();
        assert!(text.contains("theme_file = \"theme.toml\"") && !text.contains("4fc3f7"));

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
