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

// The metrics are monospace and padded on the left to their widest usual value, so the row
// keeps its width while the numbers change and nothing next to it moves.

/// Whole percent, three digits wide: `  3%`, `100%` (process CPU is 0..=100).
pub fn format_percent(v: f32) -> String {
    format!("{:>3.0}%", if v.is_finite() { v.max(0.0) } else { 0.0 })
}

/// Whole MiB, four digits wide: ` 910 MiB`.
pub fn format_mib(v: f32) -> String {
    format!("{:>4.0} MiB", if v.is_finite() { v.max(0.0) } else { 0.0 })
}

/// Real-time factor with three decimals, five characters wide; `—` when unknown.
pub fn format_rtf(r: Option<f32>) -> String {
    r.filter(|r| r.is_finite()).map_or_else(|| format!("{:>5}", "—"), |r| format!("{r:>5.3}"))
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
        assert_eq!(format_percent(3.4), "  3%");
        assert_eq!(format_percent(-1.0), "  0%");
        assert_eq!(format_mib(909.6), " 910 MiB");
        assert_eq!(format_rtf(Some(0.12345)), "0.123");
        assert_eq!(format_rtf(None), "    —");
        assert_eq!(format_rtf(Some(f32::NAN)), "    —");
    }

    #[test]
    fn metrics_keep_their_width() {
        let w = |s: String| s.chars().count();
        for v in [0.0, 7.0, 56.0, 100.0] {
            assert_eq!(w(format_percent(v)), w(format_percent(100.0)));
        }
        for v in [0.0, 12.0, 977.0, 4096.0] {
            assert_eq!(w(format_mib(v)), w(format_mib(9999.0)));
        }
        for r in [None, Some(0.057), Some(1.5), Some(f32::NAN)] {
            assert_eq!(w(format_rtf(r)), w(format_rtf(Some(9.999))));
        }
    }

    #[test]
    fn counters_handle_cyrillic_and_spacing() {
        assert_eq!(text_counts(""), (0, 0));
        assert_eq!(text_counts("  привет   мир "), (2, 15));
        assert_eq!(text_counts("hello world"), (2, 11));
    }
}
