//! Optional `theme.toml`: UI color overrides (amber plan, operator decision Q3).
//!
//! ```toml
//! [colors]
//! accent = "#4fc3f7"
//! ```
//!
//! Only colors are overridable; sizes live in code. An unknown role, a malformed color or a
//! broken file is reported as one message and the affected roles keep their defaults.

use std::path::Path;

use crate::core::types::{Rgb, ThemeColors, THEME_COLOR_ROLES};

/// `optional`: a missing file is normal (the default name), not a problem.
pub fn load(path: &Path, optional: bool) -> (ThemeColors, Option<String>) {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            let (colors, problems) = parse(&text);
            let message = (!problems.is_empty()).then(|| {
                format!(
                    "{}: {}; default colors are used for these",
                    path.display(),
                    problems.join("; ")
                )
            });
            (colors, message)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && optional => {
            (ThemeColors::default(), None)
        }
        Err(e) => (
            ThemeColors::default(),
            Some(format!("theme file {}: {e}; default colors are used", path.display())),
        ),
    }
}

/// Valid overrides plus a list of problems.
fn parse(text: &str) -> (ThemeColors, Vec<String>) {
    let mut colors = ThemeColors::default();
    let mut problems = Vec::new();
    let table: ::toml::Table = match ::toml::from_str(text) {
        Ok(t) => t,
        Err(e) => return (colors, vec![format!("not valid TOML ({})", e.message())]),
    };
    for (key, value) in table {
        let ::toml::Value::Table(section) = value else {
            problems.push(format!("unexpected key '{key}' (only a [colors] section is supported)"));
            continue;
        };
        if key != "colors" {
            problems.push(format!("unknown section [{key}] (only [colors] is supported)"));
            continue;
        }
        for (role, value) in section {
            if !THEME_COLOR_ROLES.contains(&role.as_str()) {
                problems.push(format!(
                    "unknown color role '{role}' (known: {})",
                    THEME_COLOR_ROLES.join(", ")
                ));
                continue;
            }
            match value.as_str().and_then(Rgb::from_hex) {
                Some(rgb) => {
                    colors.0.insert(role, rgb);
                }
                None => problems.push(format!("color '{role}' = {value} is not \"#rrggbb\"")),
            }
        }
    }
    (colors, problems)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_override_keeps_only_given_roles() {
        let (c, problems) = parse("[colors]\naccent = \"#4fc3f7\"\n");
        assert!(problems.is_empty());
        assert_eq!(c.0.len(), 1);
        assert_eq!(c.0["accent"], Rgb { r: 0x4f, g: 0xc3, b: 0xf7 });
    }

    #[test]
    fn unknown_role_and_bad_color_are_reported_not_fatal() {
        let (c, problems) = parse(
            "[colors]\nacent = \"#4fc3f7\"\ndanger = \"red\"\nsuccess = 5\ntext = \"#ffffff\"\n",
        );
        assert_eq!(c.0.keys().collect::<Vec<_>>(), ["text"]);
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert!(problems[0].contains("unknown color role 'acent'"));
        assert!(problems.iter().any(|p| p.contains("'danger'")));
        assert!(problems.iter().any(|p| p.contains("'success'")));
    }

    #[test]
    fn broken_toml_and_foreign_sections_are_reported() {
        let (c, problems) = parse("[colors\naccent = ");
        assert!(c.0.is_empty());
        assert!(problems[0].starts_with("not valid TOML"));

        let (_, problems) = parse("accent = \"#ffffff\"\n[sizes]\ncontrol = 50\n");
        assert_eq!(problems.len(), 2, "{problems:?}");
    }

    #[test]
    fn missing_file_is_silent_only_when_optional() {
        let path = Path::new("this/does/not/exist/theme.toml");
        assert_eq!(load(path, true), (ThemeColors::default(), None));
        let (c, problem) = load(path, false);
        assert!(c.0.is_empty());
        assert!(problem.is_some());
    }
}
