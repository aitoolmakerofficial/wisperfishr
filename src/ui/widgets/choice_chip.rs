//! Toggleable chip with a star: a favorite on/off. Click or Space/Enter flips it.

use eframe::egui::{self, Color32, FontId, Response, Sense, Stroke, StrokeKind, WidgetInfo};

use super::icons::{self, Icon};
use super::state::{corner, focus_ring, Colors, Interaction};
use crate::ui::theme::{Palette, UiTheme};

pub fn colors(selected: bool, state: Interaction, p: &Palette) -> Colors {
    let none = Color32::TRANSPARENT;
    match (selected, state) {
        (true, Interaction::Hovered | Interaction::Pressed) => Colors { fill: p.accent_soft, stroke: p.accent_hover, content: p.text },
        (true, _) => Colors { fill: p.accent_soft, stroke: p.border_strong, content: p.text },
        (false, Interaction::Hovered | Interaction::Pressed) => Colors { fill: p.surface_hover, stroke: p.border_strong, content: p.text },
        (false, _) => Colors { fill: none, stroke: p.border, content: p.muted },
    }
}

/// Star color: accent when selected, the content color otherwise.
pub fn star_color(selected: bool, c: &Colors, p: &Palette) -> Color32 {
    if selected {
        p.accent
    } else {
        c.content
    }
}

/// Chip of `width` (the caller lays chips out in columns). `response.changed()` is set when
/// `selected` flipped.
pub fn show(ui: &mut egui::Ui, theme: &UiTheme, selected: &mut bool, label: &str, width: f32) -> Response {
    let (s, g, p) = (&theme.spacing, &theme.geometry, &theme.palette);
    let (rect, mut response) = ui.allocate_exact_size(egui::vec2(width, g.control_small), Sense::click());
    if response.clicked() {
        *selected = !*selected;
        response.mark_changed();
    }
    let (value, text) = (*selected, label.to_owned());
    response.widget_info(|| WidgetInfo::selected(egui::Role::CheckBox, true, value, &text));

    if ui.is_rect_visible(rect) {
        let c = colors(*selected, Interaction::of(&response, true), p);
        ui.painter().rect(rect, corner(g.radius_control), c.fill, Stroke::new(g.stroke, c.stroke), StrokeKind::Inside);
        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(rect.left() + s.sm + g.icon / 2.0, rect.center().y),
            egui::vec2(g.icon, g.icon),
        );
        let icon = if *selected { Icon::StarFilled } else { Icon::Star };
        icons::paint(ui.painter(), icon_rect, icon, star_color(*selected, &c, p), g.icon_stroke);
        let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(theme.typography.body), c.content);
        let pos = egui::pos2(icon_rect.right() + s.sm, rect.center().y - galley.size().y / 2.0);
        ui.painter().with_clip_rect(rect.shrink(g.stroke)).galley(pos, galley, c.content);
        focus_ring(ui, theme, &response, rect, g.radius_control);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::types::ThemeColors;

    #[test]
    fn selected_chip_has_an_accent_star() {
        let p = UiTheme::new(&ThemeColors::default()).palette;
        let on = colors(true, Interaction::Idle, &p);
        let off = colors(false, Interaction::Idle, &p);
        assert_ne!(on, off);
        assert_eq!(star_color(true, &on, &p), p.accent);
        assert_ne!(star_color(false, &off, &p), p.accent);
        assert_ne!(off, colors(false, Interaction::Hovered, &p));
    }
}
