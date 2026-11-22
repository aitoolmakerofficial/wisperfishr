//! Compact caption row of values separated by " · " (metrics, word/character counters).

use eframe::egui::{self, Response, RichText};

use crate::ui::theme::UiTheme;

pub const SEPARATOR: &str = " · ";

pub fn show(ui: &mut egui::Ui, theme: &UiTheme, items: &[String]) -> Response {
    ui.label(
        RichText::new(items.join(SEPARATOR))
            .font(egui::FontId::monospace(theme.typography.caption))
            .color(theme.palette.muted),
    )
}

/// Whole percent: `3%`.
pub fn format_percent(v: f32) -> String {
    format!("{:.0}%", if v.is_finite() { v.max(0.0) } else { 0.0 })
}

/// Whole MiB: `910 MiB`.
pub fn format_mib(v: f32) -> String {
    format!("{:.0} MiB", if v.is_finite() { v.max(0.0) } else { 0.0 })
}

/// Seconds with one decimal: `12.5 s`.
pub fn format_secs(v: f32) -> String {
    format!("{:.1} s", if v.is_finite() { v.max(0.0) } else { 0.0 })
}

/// Real-time factor with three decimals, `—` when unknown.
pub fn format_rtf(r: Option<f32>) -> String {
    r.filter(|r| r.is_finite()).map_or_else(|| "—".to_owned(), |r| format!("{r:.3}"))
}

/// (words, characters) of a transcript; characters are Unicode scalar values.
pub fn text_counts(text: &str) -> (usize, usize) {
    (text.split_whitespace().count(), text.chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrics_format() {
        assert_eq!(format_percent(3.4), "3%");
        assert_eq!(format_percent(-1.0), "0%");
        assert_eq!(format_mib(909.6), "910 MiB");
        assert_eq!(format_secs(12.46), "12.5 s");
        assert_eq!(format_rtf(Some(0.12345)), "0.123");
        assert_eq!(format_rtf(None), "—");
        assert_eq!(format_rtf(Some(f32::NAN)), "—");
    }

    #[test]
    fn counters_handle_cyrillic_and_spacing() {
        assert_eq!(text_counts(""), (0, 0));
        assert_eq!(text_counts("  привет   мир "), (2, 15));
        assert_eq!(text_counts("hello world"), (2, 11));
    }
}
