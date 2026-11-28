//! Code-side cleanup of an LLM answer: the prompt alone does not keep small models in shape.

pub fn clean(answer: &str) -> String {
    let text = match answer.rfind("</think>") {
        Some(end) => &answer[end + "</think>".len()..],
        None => answer,
    };
    let text = text.trim().trim_start_matches("```").trim_end_matches("```").trim();
    let text = text.trim_matches(|c| matches!(c, '"' | '«' | '»' | '“' | '”' | '„')).trim();
    let mut out = String::with_capacity(text.len());
    for line in text.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()) {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(line);
    }
    out
}

/// Phrases a model uses to refuse the rewrite instead of doing it (seen with harsh dictation).
const REFUSALS: &[&str] = &[
    "не могу переписать",
    "не могу отредактировать",
    "не могу обработать",
    "не могу помочь с",
    "не могу выполнить",
    "ненормативную лексику",
    "с радостью помогу",
    "can't rewrite",
    "cannot rewrite",
    "unable to rewrite",
    "can't help with",
    "cannot help with",
    "can't assist",
    "cannot assist",
    "offensive language",
    "happy to help",
    "kann diesen text nicht",
    "kann diese nachricht nicht",
    "kann ich nicht umschreiben",
    "helfe ich gerne",
    "δεν μπορώ να ξαναγράψω",
    "δεν μπορώ να επεξεργαστώ",
    "δεν μπορώ να βοηθήσω",
    "nemôžem prepísať",
    "nemôžem upraviť",
    "nemôžem pomôcť",
];

/// The answer is a refusal rather than a rewrite: it has a refusal phrase that the dictation
/// itself does not have.
pub fn looks_like_refusal(answer: &str, transcript: &str) -> bool {
    let (answer, transcript) = (answer.to_lowercase(), transcript.to_lowercase());
    REFUSALS.iter().any(|p| answer.contains(p) && !transcript.contains(p))
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Script {
    Latin,
    Cyrillic,
    Greek,
}

fn script_of(language: &str) -> Option<Script> {
    match language {
        "ru" | "uk" | "bg" | "be" | "mk" | "sr" => Some(Script::Cyrillic),
        "el" => Some(Script::Greek),
        "en" | "de" | "es" | "hu" | "sk" | "fr" | "it" | "pl" | "cs" | "pt" | "nl" => Some(Script::Latin),
        _ => None,
    }
}

fn classify(c: char) -> Option<Script> {
    match c {
        'a'..='z' | 'A'..='Z' | '\u{00C0}'..='\u{024F}' | '\u{1E00}'..='\u{1EFF}' => Some(Script::Latin),
        '\u{0400}'..='\u{052F}' => Some(Script::Cyrillic),
        '\u{0370}'..='\u{03FF}' | '\u{1F00}'..='\u{1FFF}' => Some(Script::Greek),
        _ => None,
    }
}

/// The answer is written in the script of `language`. Latin terms (xlsx, SVG) are allowed in a
/// non-Latin text; letters of any third script (garbage such as Arabic inside Greek) are not.
/// Languages without a known script are not checked.
pub fn script_matches(text: &str, language: &str) -> bool {
    let Some(expected) = script_of(language) else {
        return true;
    };
    let (mut own, mut latin) = (0usize, 0usize);
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        match classify(c) {
            Some(s) if s == expected => own += 1,
            Some(Script::Latin) => latin += 1,
            _ => return false,
        }
    }
    expected == Script::Latin || own > 0 && own * 2 >= own + latin
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn think_blocks_quotes_and_empty_lines_go() {
        assert_eq!(clean("<think>plan\nsteps</think>\n\n\"Hello.\n\n\nBye.\"  "), "Hello.\nBye.");
        assert_eq!(clean("```\nText\n```"), "Text");
        assert_eq!(clean("«Привет»"), "Привет");
        assert_eq!(clean("  \n "), "");
    }

    #[test]
    fn refusals_are_caught_but_not_in_the_dictation_itself() {
        let refusal = "Я не могу переписать это сообщение, так как оно содержит ненормативную лексику и оскорбления.\n\
            Если у тебя есть другой текст, который нужно отредактировать в соответствии с правилами, я с радостью помогу.";
        assert!(looks_like_refusal(refusal, "ты ебаный дебил"));
        assert!(looks_like_refusal("I'm sorry, but I can't help with that.", "you idiot"));
        assert!(!looks_like_refusal("Я не могу прийти завтра.", "ну я короче не могу прийти завтра"));
        let dictated = "напиши Пете что я не могу переписать отчёт";
        assert!(!looks_like_refusal("Напиши Пете, что я не могу переписать отчёт.", dictated));
    }

    #[test]
    fn script_check() {
        assert!(script_matches("Нужно сделать экспорт в xlsx и прислать SVG.", "ru"));
        assert!(!script_matches("The deploy is broken again.", "ru"));
        assert!(script_matches("Die Lieferung ist noch nicht da.", "de"));
        assert!(!script_matches("Доставка не пришла.", "de"));
        assert!(script_matches("Σου έστειλα μήνυμα στις δέκα.", "el"));
        assert!(!script_matches("Αυτό με στενοχوڑασε.", "el"));
        assert!(script_matches("任何文本", "ja"));
    }
}
