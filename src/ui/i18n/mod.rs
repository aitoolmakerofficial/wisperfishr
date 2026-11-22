//! Interface strings in Russian and English (decision Q1). Every user-facing label comes from
//! `Strings`; both languages must fill every field, so a missing translation does not compile.
//! The language is read from settings each frame, so switching needs no restart.

mod en;
mod ru;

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

    // Status
    pub status_models_loading: &'static str,
    pub status_models_missing: &'static str,
    pub status_ready: &'static str,
    pub status_recording: &'static str,
    pub status_finishing: &'static str,
    pub status_text_ready: &'static str,
    pub status_model_ready: &'static str,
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
    pub footer_local: &'static str,
    pub footer_hotkey: &'static str,
    pub footer_hotkey_off: &'static str,

    // Download dialog
    pub download_title: &'static str,
    pub download_question: &'static str,
    pub download_network_note: &'static str,
    pub download_or_cancel: &'static str,
    pub download: &'static str,
    pub cancel: &'static str,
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
}
