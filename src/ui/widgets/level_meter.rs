//! Audio level bars with the recording timer, in a sunken box at the primary control height.

use eframe::egui::{self, Response, Sense, Stroke, StrokeKind};

use super::state::corner;
use crate::ui::theme::UiTheme;

/// `mm:ss`; minutes keep counting past an hour.
pub fn format_timer(secs: f32) -> String {
    let total = if secs.is_finite() && secs > 0.0 { secs as u64 } else { 0 };
    format!("{:02}:{:02}", total / 60, total % 60)
}

/// Quietest level shown above the baseline, dBFS.
const FLOOR_DB: f32 = -60.0;

/// RMS (0..=1) → bar height (0..=1) on a dB scale: speech (−40…−10 dBFS) gets visible bars,
/// silence stays flat.
pub fn display_level(rms: f32) -> f32 {
    if !(rms.is_finite() && rms > 0.0) {
        return 0.0;
    }
    ((20.0 * rms.log10() - FLOOR_DB) / -FLOOR_DB).clamp(0.0, 1.0)
}

/// The newest `bars` levels, oldest first, clamped to 0..=1; missing history is silence.
pub fn bar_levels(levels: &[f32], bars: usize) -> Vec<f32> {
    let recent = &levels[levels.len().saturating_sub(bars)..];
    let mut out = vec![0.0; bars - recent.len()];
    out.extend(recent.iter().map(|l| if l.is_finite() { l.clamp(0.0, 1.0) } else { 0.0 }));
    out
}

/// `levels`: RMS history 0..=1 (newest last). `active`: recording, bars use the accent.
pub fn show(
    ui: &mut egui::Ui,
    theme: &UiTheme,
    levels: &[f32],
    elapsed_secs: f32,
    active: bool,
    width: f32,
) -> Response {
    let (s, g, p) = (&theme.spacing, &theme.geometry, &theme.palette);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, g.control_primary), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    painter.rect(rect, corner(g.radius_control), p.desktop, Stroke::new(g.stroke, p.border), StrokeKind::Inside);

    let timer = painter.layout_no_wrap(
        format_timer(elapsed_secs),
        egui::FontId::monospace(theme.typography.mono),
        if active { p.text } else { p.muted },
    );
    let timer_pos = egui::pos2(rect.right() - s.md - timer.size().x, rect.center().y - timer.size().y / 2.0);

    let area = egui::Rect::from_min_max(
        egui::pos2(rect.left() + s.md, rect.top() + s.md),
        egui::pos2(timer_pos.x - s.md, rect.bottom() - s.md),
    );
    paint_bars(painter, theme, area, levels, active);
    painter.galley(timer_pos, timer, p.text);
    response
}

/// Level bars alone in `area` (also used by the floating widget); accent while `active`.
pub fn paint_bars(painter: &egui::Painter, theme: &UiTheme, area: egui::Rect, levels: &[f32], active: bool) {
    let (s, g, p) = (&theme.spacing, &theme.geometry, &theme.palette);
    let bars = (area.width() / s.xs).floor().max(0.0) as usize;
    let color = if active { p.accent } else { p.faint };
    for (i, level) in bar_levels(levels, bars).into_iter().enumerate() {
        let h = g.meter_bar + (area.height() - g.meter_bar) * display_level(level);
        let x = area.left() + i as f32 * s.xs + g.meter_bar / 2.0;
        let bar = egui::Rect::from_center_size(egui::pos2(x, area.center().y), egui::vec2(g.meter_bar, h));
        painter.rect_filled(bar, corner(g.meter_bar / 2.0), color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_is_mm_ss() {
        assert_eq!(format_timer(0.0), "00:00");
        assert_eq!(format_timer(5.9), "00:05");
        assert_eq!(format_timer(65.0), "01:05");
        assert_eq!(format_timer(3600.0 + 61.0), "61:01");
        assert_eq!(format_timer(-3.0), "00:00");
        assert_eq!(format_timer(f32::NAN), "00:00");
    }

    #[test]
    fn display_level_is_logarithmic() {
        assert_eq!(display_level(0.0), 0.0);
        assert_eq!(display_level(f32::NAN), 0.0);
        assert_eq!(display_level(1.0), 1.0);
        assert!((display_level(0.001) - 0.0).abs() < 1e-6); // -60 dB
        assert!((display_level(0.01) - 1.0 / 3.0).abs() < 1e-3); // -40 dB
        assert!(display_level(0.1) > display_level(0.01));
    }

    #[test]
    fn bars_pad_with_silence_and_keep_the_newest() {
        assert_eq!(bar_levels(&[0.5], 3), vec![0.0, 0.0, 0.5]);
        assert_eq!(bar_levels(&[0.1, 0.2, 0.3, 0.4], 2), vec![0.3, 0.4]);
        assert_eq!(bar_levels(&[2.0, -1.0, f32::NAN], 3), vec![1.0, 0.0, 0.0]);
        assert!(bar_levels(&[0.3], 0).is_empty());
    }
}
