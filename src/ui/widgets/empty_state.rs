//! Centered placeholder: icon tile, title, explanation, optional key hint and action button.

use eframe::egui::{self, Response, RichText, Sense, Stroke, StrokeKind};

use super::button::{Button, Kind};
use super::icons::{self, Icon};
use super::state::corner;
use crate::ui::theme::UiTheme;

/// `Ctrl+Shift+Space` → `CTRL + SHIFT + SPACE`.
pub fn format_hotkey(binding: &str) -> String {
    binding
        .split('+')
        .map(|k| k.trim().to_uppercase())
        .filter(|k| !k.is_empty())
        .collect::<Vec<_>>()
        .join(" + ")
}

/// Keyboard-key chip.
pub fn kbd(ui: &mut egui::Ui, theme: &UiTheme, text: &str) -> Response {
    let (s, g, p) = (&theme.spacing, &theme.geometry, &theme.palette);
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        egui::FontId::monospace(theme.typography.caption),
        p.muted,
    );
    let size = egui::vec2(galley.size().x + s.md * 2.0, g.control_small * 0.8);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect(
            rect,
            corner(g.radius_small),
            p.surface_raised,
            Stroke::new(g.stroke, p.border),
            StrokeKind::Inside,
        );
        ui.painter().galley(rect.center() - galley.size() / 2.0, galley, p.muted);
    }
    response
}

pub struct EmptyState<'a> {
    pub icon: Icon,
    pub title: &'a str,
    pub body: &'a str,
    pub key_hint: Option<&'a str>,
    pub action: Option<&'a str>,
}

impl EmptyState<'_> {
    /// Centers the block in `area_height` (the visible height; inside a scroll area the
    /// available height is unbounded, so the caller passes it). Taller content starts at the
    /// top. Returns `true` when the action button was clicked.
    pub fn show(self, ui: &mut egui::Ui, theme: &UiTheme, area_height: f32) -> bool {
        let (s, g, t, p) = (&theme.spacing, &theme.geometry, &theme.typography, &theme.palette);
        // Content height measured in the previous frame (first frame: a rough estimate).
        let height_id = ui.scope_id().with("empty_state_height");
        let content = ui
            .data(|d| d.get_temp::<f32>(height_id))
            .unwrap_or(g.control_primary + s.lg + t.heading + s.sm + t.body * 3.0 + s.md + g.control_small);
        let top = ((area_height - content) / 2.0).max(0.0);
        let mut clicked = false;
        ui.vertical_centered(|ui| {
            ui.add_space(top);
            let start = ui.cursor().top();
            let tile = g.control_primary;
            let (rect, _) = ui.allocate_exact_size(egui::vec2(tile, tile), Sense::hover());
            ui.painter().rect(
                rect,
                corner(g.radius_panel),
                p.surface_raised,
                Stroke::new(g.stroke, p.border),
                StrokeKind::Inside,
            );
            let icon_rect =
                egui::Rect::from_center_size(rect.center(), egui::vec2(g.icon * 1.5, g.icon * 1.5));
            icons::paint(ui.painter(), icon_rect, self.icon, p.accent, g.icon_stroke);
            ui.add_space(s.lg);
            ui.label(RichText::new(self.title).size(t.heading).color(p.text));
            ui.add_space(s.sm);
            ui.set_max_width(ui.available_width().min(g.control_primary * 9.0));
            ui.add(egui::Label::new(RichText::new(self.body).color(p.muted)).wrap());
            if let Some(key) = self.key_hint.filter(|k| !k.is_empty()) {
                ui.add_space(s.md);
                kbd(ui, theme, key);
            }
            if let Some(action) = self.action {
                ui.add_space(s.md);
                clicked = Button::new(Kind::Secondary, action).show(ui, theme).clicked();
            }
            let measured = ui.min_rect().bottom() - start;
            ui.data_mut(|d| d.insert_temp(height_id, measured));
        });
        clicked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_is_uppercased_and_spaced() {
        assert_eq!(format_hotkey("Ctrl+Shift+Space"), "CTRL + SHIFT + SPACE");
        assert_eq!(format_hotkey("F9"), "F9");
        assert_eq!(format_hotkey(" ctrl + alt +"), "CTRL + ALT");
        assert_eq!(format_hotkey(""), "");
    }
}
