//! Interface strings in Russian and English (decision Q1). Every user-facing label comes from
//! `Strings`; both languages must fill every field, so a missing translation does not compile.
//! The language is read from settings each frame, so switching needs no restart.

mod en;
mod ru;

/// Interface languages: code and endonym.
pub const UI_LANGUAGES: &[(&str, &str)] = &[("ru", "Русский"), ("en", "English")];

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
}

impl Lang {
    /// `[ui] language`; anything unknown falls back to Russian (the default).
    pub fn from_code(code: &str) -> Self {
        match code.trim().to_ascii_lowercase().as_str() {
            "en" => Self::En,
            _ => Self::Ru,
        }
    }

    pub fn strings(self) -> &'static Strings {
        match self {
            Self::Ru => &ru::STRINGS,
            Self::En => &en::STRINGS,
        }
    }
}

/// Plural forms: one, few, many (Russian); English uses one, other, other.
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
    pub speech_language: &'static str,
    pub widget_show: &'static str,
    pub widget_hide: &'static str,
    /// Second line of the widget button tooltip: double click brings the widget back.
    pub widget_reset_hint: &'static str,
    pub widget_title: &'static str,
    pub widget_open_main: &'static str,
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
    pub transcript: &'static str,
    pub mode: &'static str,
    pub words: Forms,
    pub chars: Forms,
    pub empty_loading_title: &'static str,
    pub empty_loading_body: &'static str,
    pub empty_missing_title: &'static str,
    pub empty_missing_action: &'static str,
    pub empty_failed_title: &'static str,
    pub empty_ready_title: &'static str,
    pub empty_ready_body: &'static str,
    pub empty_recording_title: &'static str,
    pub empty_recording_body: &'static str,
    pub empty_finishing_title: &'static str,
    pub empty_finishing_body: &'static str,
    pub empty_downloading_title: &'static str,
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

    // Download dialog
    pub download_title: &'static str,
    pub download_question: &'static str,
    pub download_network_note: &'static str,
    pub download_or_cancel: &'static str,
    pub download: &'static str,
    pub cancel: &'static str,

    pub settings_window: SettingsStrings,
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
    pub model_dir: &'static str,
    pub model_dir_desc: &'static str,
    pub vad_model: &'static str,
    pub vad_model_desc: &'static str,
    pub load: &'static str,
    pub busy_hint: &'static str,

    pub hotkeys: &'static str,
    pub hotkeys_desc: &'static str,
    pub hotkey: &'static str,
    pub hotkey_desc: &'static str,
    pub hotkey_hint: &'static str,
    pub apply: &'static str,

    pub advanced: &'static str,
    pub advanced_desc: &'static str,
    pub log_level: &'static str,
    pub log_level_desc: &'static str,
    pub threads: &'static str,
    pub threads_desc: &'static str,
    pub unload_after: &'static str,
    pub unload_after_desc: &'static str,
    pub never: &'static str,
    pub seconds_short: &'static str,
    pub minutes_short: &'static str,
    pub auto: &'static str,

    pub widget: &'static str,
    pub widget_desc: &'static str,
    pub widget_enabled: &'static str,
    pub widget_enabled_desc: &'static str,
    pub always_on_top: &'static str,
    pub always_on_top_desc: &'static str,
}

impl Strings {
    /// `3 слова`, `5 words`.
    pub fn count(&self, n: usize, forms: &Forms) -> String {
        format!("{n} {}", forms[plural_index(self.lang, n)])
    }
}

fn plural_index(lang: Lang, n: usize) -> usize {
    match lang {
        Lang::En => usize::from(n != 1),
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
        let (ru, en) = (Lang::Ru.strings(), Lang::En.strings());
        assert_ne!(ru.record_start, en.record_start);
        assert_ne!(ru.transcript, en.transcript);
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
