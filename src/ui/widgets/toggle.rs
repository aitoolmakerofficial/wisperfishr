//! On/off switch with its label; clicking either toggles. Space/Enter toggle when focused.

use eframe::egui::{self, Color32, Response, Sense, Stroke, StrokeKind, WidgetInfo};

use super::state::{corner, focus_ring, Interaction};
use crate::ui::theme::{Palette, UiTheme};

/// Track, outline and knob colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToggleColors {
    pub track: Color32,
    pub outline: Color32,
    pub knob: Color32,
}

pub fn colors(on: bool, state: Interaction, p: &Palette) -> ToggleColors {
    let c = |track, outline, knob| ToggleColors { track, outline, knob };
    match (on, state) {
        (true, Interaction::Disabled) => c(p.surface, p.border, p.muted),
        (false, Interaction::Disabled) => c(p.surface, p.border, p.faint),
        (true, Interaction::Hovered | Interaction::Pressed) => c(p.accent_soft, p.accent_hover, p.accent_hover),
        (true, Interaction::Idle) => c(p.accent_soft, p.accent, p.accent),
        (false, Interaction::Hovered | Interaction::Pressed) => c(p.surface_hover, p.border_strong, p.text),
        (false, Interaction::Idle) => c(p.desktop, p.border, p.muted),
    }
}

/// Switch with a visible label. `response.changed()` is set when `on` flipped.
pub fn show(ui: &mut egui::Ui, theme: &UiTheme, on: &mut bool, label: &str, enabled: bool) -> Response {
    paint(ui, theme, on, label, true, enabled)
}

/// Switch alone (the row shows the title); `label` is the accessible name.
pub fn switch(ui: &mut egui::Ui, theme: &UiTheme, on: &mut bool, label: &str, enabled: bool) -> Response {
    paint(ui, theme, on, label, false, enabled)
}

fn paint(ui: &mut egui::Ui, theme: &UiTheme, on: &mut bool, label: &str, visible_label: bool, enabled: bool) -> Response {
    let (s, g, p) = (&theme.spacing, &theme.geometry, &theme.palette);
    let text_color = if enabled { p.text } else { p.faint };
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(theme.typography.body),
        text_color,
    );
    let width = if visible_label { g.toggle_width + s.sm + galley.size().x } else { g.toggle_width };
    let height = g.control_default;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, mut response) = ui.allocate_exact_size(egui::vec2(width, height), sense);
    if enabled && response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let (value, text) = (*on, label.to_owned());
    response.widget_info(|| WidgetInfo::selected(egui::Role::Switch, enabled, value, &text));

    if ui.is_rect_visible(rect) {
        let c = colors(*on, Interaction::of(&response, enabled), p);
        let track = egui::Rect::from_min_size(
            egui::pos2(rect.left(), rect.center().y - g.toggle_height / 2.0),
            egui::vec2(g.toggle_width, g.toggle_height),
        );
        let radius = g.toggle_height / 2.0;
        ui.painter().rect(track, corner(radius), c.track, Stroke::new(g.stroke, c.outline), StrokeKind::Inside);
        let t = ui.ctx().animate_bool_responsive(response.id, *on);
        let knob_r = radius - s.xs;
        let x = egui::lerp((track.left() + radius)..=(track.right() - radius), t);
        ui.painter().circle_filled(egui::pos2(x, track.center().y), knob_r, c.knob);
        let text_pos = egui::pos2(track.right() + s.sm, rect.center().y - galley.size().y / 2.0);
        if visible_label {
            ui.painter().galley(text_pos, galley, text_color);
        }
        focus_ring(ui, theme, &response, track, radius);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::types::ThemeColors;

    #[test]
    fn on_uses_accent_off_does_not() {
        let p = UiTheme::new(&ThemeColors::default()).palette;
        let on = colors(true, Interaction::Idle, &p);
        let off = colors(false, Interaction::Idle, &p);
        assert_eq!(on.knob, p.accent);
        assert_ne!(off.knob, p.accent);
        assert_ne!(on.track, off.track);
    }

    #[test]
    fn disabled_keeps_on_and_off_distinguishable() {
        let p = UiTheme::new(&ThemeColors::default()).palette;
        assert_ne!(
            colors(true, Interaction::Disabled, &p).knob,
            colors(false, Interaction::Disabled, &p).knob
        );
    }
}
