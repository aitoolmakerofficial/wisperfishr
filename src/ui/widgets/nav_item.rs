//! Sidebar navigation item: icon and label, selected state with the accent.

use eframe::egui::{self, Color32, FontId, Response, Sense, Stroke, StrokeKind, WidgetInfo};

use super::icons::{self, Icon};
use super::state::{corner, focus_ring, Colors, Interaction};
use crate::ui::theme::{Palette, UiTheme};

pub fn colors(selected: bool, state: Interaction, p: &Palette) -> Colors {
    let none = Color32::TRANSPARENT;
    match (selected, state) {
        (true, _) => Colors { fill: p.accent_soft, stroke: p.border_strong, content: p.text },
        (false, Interaction::Hovered | Interaction::Pressed) => Colors { fill: p.surface_hover, stroke: none, content: p.text },
        (false, _) => Colors { fill: none, stroke: none, content: p.muted },
    }
}

pub fn show(ui: &mut egui::Ui, theme: &UiTheme, icon: Icon, label: &str, selected: bool) -> Response {
    let (s, g) = (&theme.spacing, &theme.geometry);
    let size = egui::vec2(ui.available_width(), g.control_default);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let text = label.to_owned();
    response.widget_info(|| WidgetInfo::selected(egui::Role::Tab, true, selected, &text));
    if ui.is_rect_visible(rect) {
        let c = colors(selected, Interaction::of(&response, true), &theme.palette);
        ui.painter().rect(rect, corner(g.radius_control), c.fill, Stroke::new(g.stroke, c.stroke), StrokeKind::Inside);
        let icon_rect = egui::Rect::from_center_size(
            egui::pos2(rect.left() + s.md + g.icon / 2.0, rect.center().y),
            egui::vec2(g.icon, g.icon),
        );
        let icon_color = if selected { theme.palette.accent } else { c.content };
        icons::paint(ui.painter(), icon_rect, icon, icon_color, g.icon_stroke);
        let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(theme.typography.body), c.content);
        let pos = egui::pos2(icon_rect.right() + s.md, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(pos, galley, c.content);
        focus_ring(ui, theme, &response, rect, g.radius_control);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::types::ThemeColors;

    #[test]
    fn selected_stands_out() {
        let p = UiTheme::new(&ThemeColors::default()).palette;
        let on = colors(true, Interaction::Idle, &p);
        let off = colors(false, Interaction::Idle, &p);
        assert_eq!(on.fill, p.accent_soft);
        assert_ne!(on, off);
        assert_ne!(off, colors(false, Interaction::Hovered, &p));
    }
}
