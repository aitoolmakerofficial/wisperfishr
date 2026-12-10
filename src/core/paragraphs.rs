//! Joins recognized phrases into the transcript, with paragraph breaks by pause, sentence count
//! or word count. One instance per recording, built from the settings at its start.

use crate::core::types::{ParagraphMode, ParagraphSettings, Phrase};

pub const BREAK: &str = "\n\n";

pub struct Paragrapher {
    settings: ParagraphSettings,
    /// The next phrase starts a paragraph (a count was reached at the end of the previous one,
    /// or the recording appends to an earlier transcript).
    pending: bool,
    sentences: u32,
    words: u32,
}

impl Paragrapher {
    /// `appending`: the recording continues an earlier, non-empty transcript.
    pub fn new(settings: &ParagraphSettings, appending: bool) -> Self {
        let settings = settings.clone().clamped();
        let pending = settings.enabled && appending;
        Self { settings, pending, sentences: 0, words: 0 }
    }

    /// The exact text to append to `transcript` for `phrase`: separator included.
    pub fn append(&mut self, transcript: &str, phrase: &Phrase) -> String {
        let s = &self.settings;
        let mut out = String::new();
        if !transcript.is_empty() {
            let pause = s.mode == ParagraphMode::Pauses && phrase.pause_before_secs >= s.pause_secs;
            out.push_str(if s.enabled && (self.pending || pause) { BREAK } else { " " });
        }
        self.pending = false;
        if !s.enabled || s.mode == ParagraphMode::Pauses {
            out.push_str(&phrase.text);
            return out;
        }
        let mut break_next = false;
        let mut any_end = false;
        for (i, word) in phrase.text.split_whitespace().enumerate() {
            if i > 0 {
                out.push_str(if std::mem::take(&mut break_next) { BREAK } else { " " });
            }
            out.push_str(word);
            self.words += 1;
            if ends_sentence(word) {
                any_end = true;
                self.sentences += 1;
                let reached = match s.mode {
                    ParagraphMode::Sentences => self.sentences >= s.sentences,
                    _ => self.words >= s.words,
                };
                if reached {
                    break_next = true;
                    self.sentences = 0;
                    self.words = 0;
                }
            }
        }
        // Without punctuation the words mode falls back to phrase boundaries.
        if s.mode == ParagraphMode::Words && !any_end && self.words >= s.words {
            break_next = true;
            self.words = 0;
        }
        self.pending = break_next;
        out
    }
}

/// `.`, `!`, `?` or `…` at the end of a word, before closing quotes or brackets.
fn ends_sentence(word: &str) -> bool {
    let core = word.trim_end_matches(['"', '\'', '»', '”', '’', ')', ']']);
    core.ends_with(['.', '!', '?', '…'])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phrase(text: &str, pause: f32) -> Phrase {
        Phrase { text: text.into(), audio_secs: 1.0, decode_secs: 0.1, pause_before_secs: pause }
    }

    fn run(settings: ParagraphSettings, appending: &str, phrases: &[(&str, f32)]) -> String {
        let mut p = Paragrapher::new(&settings, !appending.is_empty());
        let mut t = appending.to_owned();
        for (text, pause) in phrases {
            let add = p.append(&t, &phrase(text, *pause));
            t.push_str(&add);
        }
        t
    }

    fn on(mode: ParagraphMode) -> ParagraphSettings {
        ParagraphSettings { enabled: true, mode, ..Default::default() }
    }

    #[test]
    fn off_joins_with_spaces() {
        let t = run(ParagraphSettings::default(), "Old.", &[("One.", 5.0), ("Two.", 5.0)]);
        assert_eq!(t, "Old. One. Two.");
    }

    #[test]
    fn pauses_break_on_long_silence_only() {
        let t = run(on(ParagraphMode::Pauses), "", &[("One.", 3.0), ("Two.", 0.6), ("Three.", 1.5), ("Four.", 0.0)]);
        assert_eq!(t, "One. Two.\n\nThree. Four.");
    }

    #[test]
    fn sentences_break_inside_a_phrase_never_inside_a_sentence() {
        let s = ParagraphSettings { sentences: 2, ..on(ParagraphMode::Sentences) };
        let t = run(s, "", &[("A b. C d! E f?", 0.6), ("G h. I j.", 0.6), ("K.", 0.6)]);
        assert_eq!(t, "A b. C d!\n\nE f? G h.\n\nI j. K.");
    }

    #[test]
    fn words_break_at_the_first_sentence_end_after_n_words() {
        let s = ParagraphSettings { words: 10, ..on(ParagraphMode::Words) };
        let t = run(s, "", &[("one two three. four five six seven eight nine ten eleven. twelve.", 0.6)]);
        assert_eq!(t, "one two three. four five six seven eight nine ten eleven.\n\ntwelve.");
    }

    #[test]
    fn words_without_punctuation_break_at_phrase_boundaries() {
        let s = ParagraphSettings { words: 10, ..on(ParagraphMode::Words) };
        let six = "a b c d e f";
        let t = run(s, "", &[(six, 0.6), (six, 0.6), (six, 0.6)]);
        assert_eq!(t, format!("{six} {six}\n\n{six}"));
    }

    #[test]
    fn appending_recording_starts_a_new_paragraph() {
        let t = run(on(ParagraphMode::Sentences), "Earlier.", &[("Next.", 0.0)]);
        assert_eq!(t, "Earlier.\n\nNext.");
    }

    #[test]
    fn closing_quotes_still_end_a_sentence_but_decimals_do_not() {
        assert!(ends_sentence("сказал.»"));
        assert!(ends_sentence("why?)"));
        assert!(!ends_sentence("3.5"));
        assert!(!ends_sentence("word,"));
    }
}
