use std::time::Duration;

use crate::core::interfaces::LlmRequest;
use crate::core::types::LlmSettings;

use crate::core::llm_profiles::Profile;

const LANGUAGE_NAMES: &[(&str, &str)] = &[
    ("ru", "Russian"),
    ("en", "English"),
    ("de", "German"),
    ("es", "Spanish"),
    ("hu", "Hungarian"),
    ("sk", "Slovak"),
    ("el", "Greek"),
    ("uk", "Ukrainian"),
    ("bg", "Bulgarian"),
    ("fr", "French"),
    ("it", "Italian"),
    ("pl", "Polish"),
    ("cs", "Czech"),
    ("pt", "Portuguese"),
    ("nl", "Dutch"),
];

/// English name of a language code; unknown codes are passed as they are.
pub fn language_name(code: &str) -> &str {
    LANGUAGE_NAMES.iter().find(|(c, _)| *c == code).map_or(code, |(_, name)| name)
}

pub fn build(profile: &Profile, language: &str, transcript: &str, settings: &LlmSettings) -> LlmRequest {
    let name = language_name(language);
    LlmRequest {
        system: profile.system.replace("{language}", name),
        user: profile.user.replace("{language}", name).replace("{transcript}", transcript),
        temperature: profile.temperature,
        reasoning: settings.reasoning,
        timeout: Duration::from_secs(u64::from(settings.timeout_secs.max(1))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::llm_profiles::FOR_HUMAN;

    #[test]
    fn language_is_filled_everywhere() {
        let r = build(&FOR_HUMAN, "el", "Γεια σου", &LlmSettings::default());
        assert!(r.system.contains("Answer in Greek") && !r.system.contains("{language}"));
        assert_eq!(r.user, "Transcript (Greek):\n<<<\nΓεια σου\n>>>");
        assert_eq!(r.timeout, Duration::from_secs(120));
        assert!(!r.reasoning);
    }

    #[test]
    fn unknown_code_is_passed_as_is() {
        assert_eq!(language_name("xx"), "xx");
        assert_eq!(language_name("ru"), "Russian");
    }
}
