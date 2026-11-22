//! Status: marker shape + color + text, so a state never relies on color alone.

use eframe::egui::{self, Color32, Response, RichText, Sense, Stroke, StrokeKind};

use super::icons::{self, Icon};
use super::state::corner;
use crate::ui::theme::{Palette, UiTheme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Nothing loaded / nothing happening: hollow ring.
    Idle,
    /// Ready to record: accent dot.
    Ready,
    /// Recording: danger dot with a halo.
    Recording,
    /// Loading or finishing: spinner.
    Busy,
    /// Finished successfully: check mark.
    Done,
    /// Error: exclamation mark, danger text.
    Error,
}

/// Marker color and text color of a tone.
pub fn colors(tone: Tone, p: &Palette) -> (Color32, Color32) {
    match tone {
        Tone::Idle => (p.faint, p.muted),
        Tone::Ready => (p.accent, p.muted),
        Tone::Recording => (p.danger, p.text),
        Tone::Busy => (p.accent, p.muted),
        Tone::Done => (p.success, p.muted),
        Tone::Error => (p.danger, p.danger),
    }
}

/// Plain status line: marker and text.
pub fn show(ui: &mut egui::Ui, theme: &UiTheme, tone: Tone, text: &str) -> Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme.spacing.sm;
        marker(ui, theme, tone);
        ui.label(RichText::new(text).color(colors(tone, &theme.palette).1))
    })
    .inner
}

/// Framed chip variant (the header badge).
pub fn chip(ui: &mut egui::Ui, theme: &UiTheme, tone: Tone, text: &str) -> Response {
    let (s, g, p) = (&theme.spacing, &theme.geometry, &theme.palette);
    let font = egui::FontId::proportional(theme.typography.caption);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, colors(tone, p).1);
    let marker_side = g.icon * 0.75;
    let size = egui::vec2(s.sm * 2.0 + marker_side + s.xs * 1.5 + galley.size().x, g.control_small * 0.8);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect(
            rect,
            corner(g.radius_small),
            p.surface,
            Stroke::new(g.stroke, p.border),
            StrokeKind::Inside,
        );
        let marker_rect = egui::Rect::from_center_size(
            egui::pos2(rect.left() + s.sm + marker_side / 2.0, rect.center().y),
            egui::vec2(marker_side, marker_side),
        );
        paint_marker(ui, theme, tone, marker_rect);
        let pos = egui::pos2(marker_rect.right() + s.xs * 1.5, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(pos, galley, colors(tone, p).1);
    }
    response
}

fn marker(ui: &mut egui::Ui, theme: &UiTheme, tone: Tone) {
    let side = theme.geometry.icon;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), Sense::hover());
    paint_marker(ui, theme, tone, rect);
}

fn paint_marker(ui: &egui::Ui, theme: &UiTheme, tone: Tone, rect: egui::Rect) {
    let (color, _) = colors(tone, &theme.palette);
    let g = &theme.geometry;
    let c = rect.center();
    let r = rect.width() / 4.0;
    let painter = ui.painter();
    match tone {
        Tone::Idle => {
            painter.circle_stroke(c, r, Stroke::new(g.icon_stroke, color));
        }
        Tone::Ready => {
            painter.circle_filled(c, r, color);
        }
        Tone::Recording => {
            painter.circle_filled(c, r, color);
            painter.circle_stroke(c, r * 1.8, Stroke::new(g.stroke, color.gamma_multiply(0.5)));
        }
        Tone::Busy => egui::Spinner::new().size(rect.width()).color(color).paint_at(ui, rect),
        Tone::Done => icons::paint(painter, rect, Icon::Check, color, g.icon_stroke),
        Tone::Error => icons::paint(painter, rect, Icon::Alert, color, g.icon_stroke),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::types::ThemeColors;

    #[test]
    fn recording_and_error_use_danger_ready_uses_accent() {
        let p = UiTheme::new(&ThemeColors::default()).palette;
        assert_eq!(colors(Tone::Recording, &p).0, p.danger);
        assert_eq!(colors(Tone::Error, &p), (p.danger, p.danger));
        assert_eq!(colors(Tone::Ready, &p).0, p.accent);
        assert_eq!(colors(Tone::Done, &p).0, p.success);
    }
}
