//! Interface strings in Russian, English, German, Greek and Slovak. Every user-facing label comes
//! from `Strings`; every language must fill every field, so a missing translation does not compile.
//! The language is read from settings each frame, so switching needs no restart.

use std::path::Path;

use crate::core::error::CoreError;

mod de;
mod el;
mod en;
mod ru;
mod sk;

/// Interface languages: code and endonym.
pub const UI_LANGUAGES: &[(&str, &str)] = &[
    ("ru", "Русский"),
    ("en", "English"),
    ("de", "Deutsch"),
    ("sk", "Slovenčina"),
    ("el", "Ελληνικά"),
];

/// Expected speech languages offered by the app: the operator's working set out of the 25
/// languages Parakeet TDT 0.6B v3 knows. Code and endonym (no translation needed).
pub const SPEECH_LANGUAGES: &[(&str, &str)] = &[
    ("ru", "Русский"),
    ("en", "English"),
    ("de", "Deutsch"),
    ("es", "Español"),
    ("hu", "Magyar"),
    ("sk", "Slovenčina"),
    ("el", "Ελληνικά"),
];

/// Choices for the current speech language (main screen and settings): the selected languages
/// in list order, plus the current one when it is not selected (so the box shows the truth);
/// all languages when none is selected. Unknown codes are shown by their code.
pub fn quick_languages(favorites: &[String], current: &str) -> Vec<(String, String)> {
    let pair = |(c, n): &(&str, &str)| ((*c).to_owned(), (*n).to_owned());
    if favorites.is_empty() {
        return SPEECH_LANGUAGES.iter().map(pair).collect();
    }
    let mut out: Vec<(String, String)> = SPEECH_LANGUAGES
        .iter()
        .filter(|(c, _)| favorites.iter().any(|f| f == c) || *c == current)
        .map(pair)
        .collect();
    let unknown = favorites.iter().map(String::as_str).chain(std::iter::once(current));
    for code in unknown {
        if !code.is_empty() && !out.iter().any(|(c, _)| c == code) {
            out.push((code.to_owned(), code.to_owned()));
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ru,
    En,
    De,
    El,
    Sk,
}

impl Lang {
    #[cfg(test)]
    pub const ALL: [Self; 5] = [Self::Ru, Self::En, Self::De, Self::El, Self::Sk];

    /// `[ui] language`; anything unknown falls back to Russian (the default).
    pub fn from_code(code: &str) -> Self {
        match code.trim().to_ascii_lowercase().as_str() {
            "en" => Self::En,
            "de" => Self::De,
            "el" => Self::El,
            "sk" => Self::Sk,
            _ => Self::Ru,
        }
    }

    pub fn strings(self) -> &'static Strings {
        match self {
            Self::Ru => &ru::STRINGS,
            Self::En => &en::STRINGS,
            Self::De => &de::STRINGS,
            Self::El => &el::STRINGS,
            Self::Sk => &sk::STRINGS,
        }
    }
}

/// Plural forms: one, few, many (Russian, Slovak); English, German and Greek use one, other, other.
pub type Forms = [&'static str; 3];

pub struct Strings {
    pub lang: Lang,

    // Header
    pub app_name: &'static str,
    pub tagline: &'static str,
    pub settings: &'static str,

    // Action bar
    pub record_start: &'static str,
    pub record_stop: &'static str,
    pub llm_enable: &'static str,
    pub llm_disable: &'static str,
    pub speech_language: &'static str,
    pub widget_show: &'static str,
    pub widget_hide: &'static str,
    /// Second line of the widget button tooltip: double click brings the widget back.
    pub widget_reset_hint: &'static str,
    pub status_processing: &'static str,
    pub status_processed: &'static str,
    pub empty_processing_body: &'static str,
    pub widget_title: &'static str,
    pub widget_open_main: &'static str,
    /// Release notes: overlay title, version caption prefix, close button, badge hover,
    /// the About link and the subtitle of the history.
    pub updates_title: &'static str,
    pub updates_version: &'static str,
    pub updates_ok: &'static str,
    pub updates_badge: &'static str,
    pub updates_all: &'static str,
    pub updates_history_desc: &'static str,
    /// Prefix of the active microphone in the status hint.
    pub microphone: &'static str,

    // Status
    pub status_models_loading: &'static str,
    pub status_models_missing: &'static str,
    pub status_models_failed: &'static str,
    pub status_ready: &'static str,
    pub status_recording: &'static str,
    pub status_finishing: &'static str,
    pub status_text_ready: &'static str,
    pub status_model_ready: &'static str,
    pub status_model_sleeping: &'static str,
    pub status_model_sleeping_hint: &'static str,
    pub status_downloading: &'static str,

    // Transcript
    pub words: Forms,
    pub chars: Forms,
    pub empty_loading_title: &'static str,
    pub empty_loading_body: &'static str,
    pub empty_missing_title: &'static str,
    pub empty_missing_body: &'static str,
    pub empty_missing_action: &'static str,
    pub empty_failed_title: &'static str,
    pub empty_ready_title: &'static str,
    pub empty_ready_body: &'static str,
    pub empty_recording_title: &'static str,
    pub empty_recording_body: &'static str,
    pub empty_finishing_title: &'static str,
    pub empty_finishing_body: &'static str,
    pub empty_downloading_title: &'static str,
    pub empty_downloading_body: &'static str,
    pub empty_error_title: &'static str,

    // Bottom bar
    pub copy: &'static str,
    pub clear: &'static str,
    pub copied: &'static str,
    pub download_complete: &'static str,
    pub metric_cpu: &'static str,
    pub metric_ram: &'static str,
    pub metric_rtf: &'static str,
    pub metrics_hint: &'static str,

    // Download confirmation in the Models section
    pub download_question: &'static str,
    pub download_network_note: &'static str,
    pub download: &'static str,
    pub cancel: &'static str,
    pub download_stage_downloading: &'static str,
    pub download_stage_verifying: &'static str,
    pub download_stage_installing: &'static str,

    pub errors: ErrorStrings,
    pub settings_window: SettingsStrings,
    pub onboarding: &'static OnboardingStrings,
}

/// First-launch screen; `{0}`, `{1}` are filled in.
pub struct OnboardingStrings {
    pub step_of: &'static str,
    pub steps: [&'static str; 5],
    pub back: &'static str,
    pub next: &'static str,
    pub start: &'static str,
    pub language_title: &'static str,
    pub language_body: &'static str,
    pub speech_note: &'static str,
    pub models_title: &'static str,
    pub models_body: &'static str,
    pub choice_download: &'static str,
    pub choice_download_desc: &'static str,
    pub choice_have: &'static str,
    pub choice_have_desc: &'static str,
    pub choice_manual: &'static str,
    pub choice_manual_desc: &'static str,
    pub download_what: &'static str,
    pub download_space: &'static str,
    pub download_release: &'static str,
    pub download_original: &'static str,
    pub download_running: &'static str,
    pub download_failed: &'static str,
    pub download_done: &'static str,
    pub retry: &'static str,
    pub folder_label: &'static str,
    pub folder_new: &'static str,
    pub folder_foreign: &'static str,
    pub folder_subfolder: &'static str,
    pub folder_not_writable: &'static str,
    pub folder_low_space: &'static str,
    pub recheck: &'static str,
    pub mark_installed: &'static str,
    pub mark_missing: &'static str,
    pub have_body: &'static str,
    pub manual_body: &'static str,
    pub howto_title: &'static str,
    pub howto_body: &'static str,
    pub howto_hotkey: &'static str,
    pub howto_defaults: &'static str,
    pub howto_widget: &'static str,
    pub howto_settings: &'static str,
    pub mic_title: &'static str,
    pub mic_body: &'static str,
    pub done_title: &'static str,
    pub done_body: &'static str,
    pub done_language: &'static str,
    pub done_models: &'static str,
    pub done_mic: &'static str,
    pub done_hotkey: &'static str,
    pub done_models_downloading: &'static str,
    pub done_models_ready: &'static str,
    pub done_models_missing: &'static str,
    pub done_models_failed: &'static str,
}

/// User-facing error messages, one per `CoreError` variant; `{0}`, `{1}` are filled in.
pub struct ErrorStrings {
    pub config: &'static str,
    pub settings_save: &'static str,
    pub theme: &'static str,
    pub log_open: &'static str,
    pub unknown_provider: &'static str,
    pub model_file_missing: &'static str,
    pub model_load: &'static str,
    pub vad_load: &'static str,
    pub models_not_loaded: &'static str,
    pub pipeline_not_ready: &'static str,
    pub segmenter_crashed: &'static str,
    pub busy_recording: &'static str,
    pub no_input_device: &'static str,
    pub input_device_not_found: &'static str,
    pub input_device_disconnected: &'static str,
    pub audio: &'static str,
    pub stt: &'static str,
    pub download: &'static str,
    pub download_incomplete: &'static str,
    pub clipboard: &'static str,
    pub hotkey_invalid: &'static str,
    pub hotkey_taken: &'static str,
    pub hotkey_unsupported: &'static str,
    pub io: &'static str,
    pub checksum_mismatch: &'static str,
    pub unsafe_archive: &'static str,
    pub archive_incomplete: &'static str,
    pub llm_unreachable: &'static str,
    pub llm_http: &'static str,
    pub llm_timeout: &'static str,
    pub llm_malformed: &'static str,
    pub llm_empty: &'static str,
    pub llm_wrong_script: &'static str,
    pub llm_refused: &'static str,
}

/// Settings window: section titles and descriptions, row titles and hints.
pub struct SettingsStrings {
    pub subtitle: &'static str,
    pub sections_caption: &'static str,
    pub close: &'static str,
    pub done: &'static str,
    pub footer_note: &'static str,

    pub general: &'static str,
    pub general_desc: &'static str,
    pub auto_copy: &'static str,
    pub auto_copy_desc: &'static str,
    pub clear_on_start: &'static str,
    pub clear_on_start_desc: &'static str,
    pub background_art: &'static str,
    pub background_art_desc: &'static str,
    pub color_scheme: &'static str,
    pub color_scheme_desc: &'static str,
    /// Names in `ColorScheme::ALL` order.
    pub color_schemes: [&'static str; 5],
    pub paragraphs: &'static str,
    pub paragraphs_desc: &'static str,
    pub paragraph_mode: &'static str,
    /// Names in `ParagraphMode::ALL` order.
    pub paragraph_modes: [&'static str; 3],
    /// Parameter labels in `ParagraphMode::ALL` order.
    pub paragraph_params: [&'static str; 3],
    pub sounds: &'static str,
    pub sounds_desc: &'static str,
    pub sound_on_copied: &'static str,
    pub sound_on_error: &'static str,

    pub language: &'static str,
    pub language_desc: &'static str,
    pub ui_language: &'static str,
    pub ui_language_desc: &'static str,
    pub speech_language: &'static str,
    pub speech_language_desc: &'static str,
    pub selected_languages: &'static str,
    pub selected_languages_desc: &'static str,

    pub audio: &'static str,
    pub audio_desc: &'static str,
    pub microphone: &'static str,
    pub microphone_desc: &'static str,
    pub system_default: &'static str,
    pub refresh_devices: &'static str,
    pub favorite_microphone: &'static str,
    pub favorite_microphone_desc: &'static str,
    pub no_favorite: &'static str,
    pub not_connected: &'static str,
    pub device_using: &'static str,
    pub device_tag_favorite: &'static str,
    pub device_tag_current: &'static str,
    pub device_system_default: &'static str,
    pub device_favorite_missing: &'static str,
    pub device_selected_missing: &'static str,

    pub models: &'static str,
    pub models_desc: &'static str,
    pub models_folder: &'static str,
    pub models_folder_desc: &'static str,
    pub languages_models: &'static str,
    pub languages_models_desc: &'static str,
    pub model_ready: &'static str,
    pub model_missing: &'static str,
    pub model_installed_mark: &'static str,
    pub install: &'static str,
    pub place_files: &'static str,
    pub catalog: &'static str,
    pub catalog_desc: &'static str,
    pub filter_all: &'static str,
    pub filter_installed: &'static str,
    pub filter_not_installed: &'static str,
    pub catalog_empty: &'static str,
    pub hint_parakeet: &'static str,
    pub hint_qwen3: &'static str,
    pub vad_hint: &'static str,
    pub load: &'static str,
    pub busy_hint: &'static str,

    pub hotkeys: &'static str,
    pub hotkeys_desc: &'static str,
    pub hotkey: &'static str,
    pub hotkey_desc: &'static str,
    pub hotkey_hint: &'static str,
    pub apply: &'static str,
    pub hotkey_active: &'static str,
    pub hotkey_off: &'static str,

    pub advanced: &'static str,
    pub advanced_desc: &'static str,
    pub log_level: &'static str,
    pub log_level_desc: &'static str,
    /// Labels of error, warn, info, debug.
    pub log_levels: [&'static str; 4],
    pub threads: &'static str,
    pub threads_desc: &'static str,
    pub unload_after: &'static str,
    pub unload_after_desc: &'static str,
    pub never: &'static str,
    pub seconds_short: &'static str,
    pub minutes_short: &'static str,
    pub auto: &'static str,

    pub about: &'static str,
    pub about_desc: &'static str,
    pub about_version: &'static str,
    pub about_description: &'static str,
    pub about_author: &'static str,
    pub about_repo: &'static str,
    pub about_license: &'static str,
    /// Free use and distribution, no sale, attribution welcome.
    pub about_license_lines: [&'static str; 3],
    pub about_license_full: &'static str,
    pub about_third_party: &'static str,

    pub widget: &'static str,
    pub widget_desc: &'static str,
    pub widget_enabled: &'static str,
    pub widget_enabled_desc: &'static str,
    pub always_on_top: &'static str,
    pub always_on_top_desc: &'static str,
    pub postprocessing: &'static str,
    pub postprocessing_desc: &'static str,
    pub llm_enabled: &'static str,
    pub llm_enabled_desc: &'static str,
    pub llm_show_button: &'static str,
    pub llm_show_button_desc: &'static str,
    pub llm_profile: &'static str,
    pub llm_profile_desc: &'static str,
    pub profile_for_human: &'static str,
    pub llm_prompt: &'static str,
    pub llm_prompt_desc: &'static str,
    pub llm_server: &'static str,
    pub llm_server_desc: &'static str,
    pub llm_model: &'static str,
    pub llm_model_desc: &'static str,
    pub llm_model_hint: &'static str,
    pub llm_reasoning: &'static str,
    pub llm_reasoning_desc: &'static str,
    pub llm_timeout: &'static str,
    pub llm_timeout_desc: &'static str,
    pub cancel_hotkey: &'static str,
    pub cancel_hotkey_desc: &'static str,
    pub open_card: &'static str,
    pub card_developer: &'static str,
    pub card_distribution: &'static str,
    pub card_parameters: &'static str,
    pub card_quantization: &'static str,
    pub card_engine: &'static str,
    pub card_runtime: &'static str,
    pub card_languages: &'static str,
    pub card_languages_value: &'static str,
    pub card_processing: &'static str,
    pub card_processing_value: &'static str,
    pub card_archive_size: &'static str,
    pub card_installed_size: &'static str,
    pub card_status: &'static str,
    pub card_status_verified: &'static str,
    pub card_status_unverified: &'static str,
    pub card_sha_expected: &'static str,
    pub card_sha_result: &'static str,
    pub card_sha_match: &'static str,
    pub card_sha_not_checked: &'static str,
    pub card_links: &'static str,
    pub link_original: &'static str,
    pub link_repo: &'static str,
    pub link_release: &'static str,
    pub link_runtime: &'static str,
    pub card_licenses: &'static str,
    pub license_model: &'static str,
    pub license_engine: &'static str,
    pub license_runtime: &'static str,
    pub mb: &'static str,
    pub verify: &'static str,
    pub verifying: &'static str,
    pub check_official: &'static str,
    pub check_different: &'static str,
    pub check_missing: &'static str,
    pub check_no_reference: &'static str,
}

impl Strings {
    /// `3 слова`, `5 words`.
    pub fn count(&self, n: usize, forms: &Forms) -> String {
        format!("{n} {}", forms[plural_index(self.lang, n)])
    }
}

impl Strings {
    /// The error in the interface language; the log keeps the English `Display`.
    pub fn error(&self, e: &CoreError) -> String {
        let t = &self.errors;
        let path = |p: &Path| p.display().to_string();
        match e {
            CoreError::Config(_) => t.config.to_owned(),
            CoreError::SettingsSave(_) => t.settings_save.to_owned(),
            CoreError::Theme { path: p, .. } => fill(t.theme, &[&path(p)]),
            CoreError::LogOpen { path: p, .. } => fill(t.log_open, &[&path(p)]),
            CoreError::UnknownProvider(kind, name) => fill(t.unknown_provider, &[kind, name]),
            CoreError::ModelFileMissing(p) => fill(t.model_file_missing, &[&path(p)]),
            CoreError::ModelLoad(p) => fill(t.model_load, &[&path(p)]),
            CoreError::VadLoad(p) => fill(t.vad_load, &[&path(p)]),
            CoreError::ModelsNotLoaded => t.models_not_loaded.to_owned(),
            CoreError::PipelineNotReady => t.pipeline_not_ready.to_owned(),
            CoreError::SegmenterCrashed => t.segmenter_crashed.to_owned(),
            CoreError::BusyRecording => t.busy_recording.to_owned(),
            CoreError::NoInputDevice => t.no_input_device.to_owned(),
            CoreError::InputDeviceNotFound(name) => fill(t.input_device_not_found, &[name]),
            CoreError::InputDeviceDisconnected(name) => fill(t.input_device_disconnected, &[name]),
            CoreError::Audio(_) => t.audio.to_owned(),
            CoreError::Stt(_) => t.stt.to_owned(),
            CoreError::Download(_) => t.download.to_owned(),
            CoreError::DownloadIncomplete { name, .. } => fill(t.download_incomplete, &[name]),
            CoreError::ChecksumMismatch(name) => fill(t.checksum_mismatch, &[name]),
            CoreError::UnsafeArchive(_) => t.unsafe_archive.to_owned(),
            CoreError::ArchiveIncomplete(name) => fill(t.archive_incomplete, &[name]),
            CoreError::Clipboard(_) => t.clipboard.to_owned(),
            CoreError::HotkeyInvalid { binding, .. } => fill(t.hotkey_invalid, &[binding]),
            CoreError::HotkeyTaken(binding) => fill(t.hotkey_taken, &[binding]),
            CoreError::HotkeyUnsupported => t.hotkey_unsupported.to_owned(),
            CoreError::Io(_) => t.io.to_owned(),
            CoreError::LlmUnreachable(url) => fill(t.llm_unreachable, &[url]),
            CoreError::LlmHttp(code) => fill(t.llm_http, &[&code.to_string()]),
            CoreError::LlmTimeout(secs) => fill(t.llm_timeout, &[&secs.to_string()]),
            CoreError::LlmMalformed(_) => t.llm_malformed.to_owned(),
            CoreError::LlmEmpty => t.llm_empty.to_owned(),
            CoreError::LlmWrongScript => t.llm_wrong_script.to_owned(),
            CoreError::LlmRefused => t.llm_refused.to_owned(),
        }
    }
}

pub fn fill(template: &str, args: &[&str]) -> String {
    args.iter().enumerate().fold(template.to_owned(), |text, (i, arg)| text.replace(&format!("{{{i}}}"), arg))
}

fn plural_index(lang: Lang, n: usize) -> usize {
    match lang {
        Lang::En | Lang::De | Lang::El => usize::from(n != 1),
        Lang::Sk => match n {
            1 => 0,
            2..=4 => 1,
            _ => 2,
        },
        Lang::Ru => {
            let (m10, m100) = (n % 10, n % 100);
            if m10 == 1 && m100 != 11 {
                0
            } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
                1
            } else {
                2
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_codes() {
        assert_eq!(Lang::from_code("en"), Lang::En);
        assert_eq!(Lang::from_code(" EN "), Lang::En);
        assert_eq!(Lang::from_code("ru"), Lang::Ru);
        assert_eq!(Lang::from_code("xx"), Lang::Ru);
        assert_eq!(Lang::Ru.strings().lang, Lang::Ru);
        assert_eq!(Lang::En.strings().lang, Lang::En);
        for (code, _) in UI_LANGUAGES {
            let lang = Lang::from_code(code);
            assert_eq!(lang.strings().lang, lang, "{code}");
            assert!(*code == "ru" || lang != Lang::Ru, "{code} falls back to Russian");
        }
    }

    fn every_error() -> Vec<CoreError> {
        let p = || std::path::PathBuf::from("models/x.onnx");
        let d = || "TECH-DETAIL".to_owned();
        vec![
            CoreError::Config(d()),
            CoreError::SettingsSave(d()),
            CoreError::Theme { path: p(), problems: vec![d()] },
            CoreError::LogOpen { path: p(), detail: d() },
            CoreError::UnknownProvider("stt", "whisper".into()),
            CoreError::ModelFileMissing(p()),
            CoreError::ModelLoad(p()),
            CoreError::VadLoad(p()),
            CoreError::ModelsNotLoaded,
            CoreError::PipelineNotReady,
            CoreError::SegmenterCrashed,
            CoreError::BusyRecording,
            CoreError::NoInputDevice,
            CoreError::InputDeviceNotFound("USB Mic".into()),
            CoreError::InputDeviceDisconnected("USB Mic".into()),
            CoreError::Audio(d()),
            CoreError::Stt(d()),
            CoreError::Download(d()),
            CoreError::DownloadIncomplete { name: "tokens.txt".into(), done: 1, total: 2 },
            CoreError::ChecksumMismatch("model.tar.bz2".into()),
            CoreError::UnsafeArchive(d()),
            CoreError::ArchiveIncomplete("tokens.txt".into()),
            CoreError::Clipboard(d()),
            CoreError::HotkeyInvalid { binding: "Ctrl+Banana".into(), reason: d() },
            CoreError::HotkeyTaken("F9".into()),
            CoreError::HotkeyUnsupported,
            CoreError::Io(d()),
        ]
    }

    #[test]
    fn every_error_is_translated() {
        let en = Lang::En.strings();
        for e in every_error() {
            for lang in Lang::ALL {
                let text = lang.strings().error(&e);
                assert!(!text.is_empty() && !text.contains('{'), "{lang:?} {e:?}: {text}");
                assert!(!text.contains("TECH-DETAIL"), "{lang:?} shows the technical detail: {text}");
                if lang != Lang::En {
                    assert_ne!(text, en.error(&e), "{lang:?} {e:?}");
                }
            }
        }
        let ru = Lang::Ru.strings();
        assert_eq!(ru.error(&CoreError::HotkeyTaken("F9".into())), "Сочетание F9 уже занято другой программой или запрещено.");
        assert_eq!(ru.error(&CoreError::UnknownProvider("stt", "whisper".into())), "Неизвестный провайдер stt: whisper.");
    }

    #[test]
    fn slovak_plurals() {
        let s = Lang::Sk.strings();
        for (n, want) in [(0, "slov"), (1, "slovo"), (2, "slová"), (4, "slová"), (5, "slov"), (21, "slov"), (22, "slov")] {
            assert_eq!(s.count(n, &s.words), format!("{n} {want}"), "{n}");
        }
    }

    #[test]
    fn german_and_greek_plurals() {
        let (de, el) = (Lang::De.strings(), Lang::El.strings());
        assert_eq!(de.count(1, &de.words), "1 Wort");
        assert_eq!(de.count(3, &de.words), "3 Wörter");
        assert_eq!(el.count(1, &el.words), "1 λέξη");
        assert_eq!(el.count(0, &el.chars), "0 χαρακτήρες");
    }

    #[test]
    fn russian_plurals() {
        let s = Lang::Ru.strings();
        let forms = ["слово", "слова", "слов"];
        for (n, want) in [(0, 2), (1, 0), (2, 1), (4, 1), (5, 2), (11, 2), (12, 2), (21, 0), (22, 1), (111, 2), (101, 0)] {
            assert_eq!(s.count(n, &s.words), format!("{n} {}", forms[want]), "{n}");
        }
    }

    #[test]
    fn english_plurals() {
        let s = Lang::En.strings();
        assert_eq!(s.count(1, &s.words), "1 word");
        assert_eq!(s.count(0, &s.words), "0 words");
        assert_eq!(s.count(2, &s.chars), "2 characters");
    }

    #[test]
    fn languages_differ() {
        for (i, a) in Lang::ALL.iter().enumerate() {
            for b in &Lang::ALL[i + 1..] {
                assert_ne!(a.strings().record_start, b.strings().record_start, "{a:?} {b:?}");
                assert_ne!(a.strings().settings, b.strings().settings, "{a:?} {b:?}");
            }
        }
        assert_eq!(UI_LANGUAGES.len(), Lang::ALL.len());
    }

    #[test]
    fn quick_languages_are_favorites_in_list_order() {
        let fav = vec!["en".to_owned(), "ru".to_owned()];
        let codes: Vec<_> = quick_languages(&fav, "ru").into_iter().map(|(c, _)| c).collect();
        assert_eq!(codes, ["ru", "en"]);
    }

    #[test]
    fn quick_languages_keep_the_current_one() {
        let fav = vec!["ru".to_owned()];
        let codes: Vec<_> = quick_languages(&fav, "de").into_iter().map(|(c, _)| c).collect();
        assert_eq!(codes, ["ru", "de"]);
        let codes: Vec<_> = quick_languages(&fav, "xx").into_iter().map(|(c, _)| c).collect();
        assert_eq!(codes, ["ru", "xx"]);
    }

    #[test]
    fn no_favorites_means_all() {
        assert_eq!(quick_languages(&[], "ru").len(), SPEECH_LANGUAGES.len());
        assert_eq!(SPEECH_LANGUAGES.len(), 7);
    }
}
