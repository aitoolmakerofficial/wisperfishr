//! Square icon-only button (settings gear, close, refresh). The label is the tooltip and the
//! accessible name, so the action never depends on the icon alone.

use eframe::egui::{self, Response, Sense, Stroke, StrokeKind, WidgetInfo};

use super::button::{self, Kind, Size};
use super::icons::{self, Icon};
use super::state::{corner, focus_ring, Interaction};
use crate::ui::theme::UiTheme;

pub struct IconButton {
    icon: Icon,
    label: String,
    kind: Kind,
    enabled: bool,
    size: Size,
}

impl IconButton {
    pub fn new(icon: Icon, label: impl Into<String>) -> Self {
        Self { icon, label: label.into(), kind: Kind::Ghost, enabled: true, size: Size::Small }
    }

    pub fn kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn show(self, ui: &mut egui::Ui, theme: &UiTheme) -> Response {
        let g = &theme.geometry;
        let side = button::height(self.size, g);
        let sense = if self.enabled { Sense::click() } else { Sense::hover() };
        let (rect, response) = ui.allocate_exact_size(egui::vec2(side, side), sense);
        let (enabled, label) = (self.enabled, self.label.clone());
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, &label));

        if ui.is_rect_visible(rect) {
            let c = button::colors(self.kind, Interaction::of(&response, self.enabled), &theme.palette);
            ui.painter().rect(
                rect,
                corner(g.radius_control),
                c.fill,
                Stroke::new(g.stroke, c.stroke),
                StrokeKind::Inside,
            );
            let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(g.icon, g.icon));
            icons::paint(ui.painter(), icon_rect, self.icon, c.content, g.icon_stroke);
            focus_ring(ui, theme, &response, rect, g.radius_control);
        }
        response.on_hover_text(self.label.clone()).on_disabled_hover_text(self.label)
    }
}
