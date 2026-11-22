//! Text buttons: primary (accent), secondary, danger and ghost; three heights from the theme.

use eframe::egui::{self, Color32, FontId, Response, Sense, Stroke, StrokeKind, WidgetInfo};

use super::icons::{self, Icon};
use super::state::{corner, focus_ring, Colors, Interaction};
use crate::ui::theme::{Geometry, Palette, UiTheme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The main action (Record): accent fill.
    Primary,
    Secondary,
    /// Destructive or stopping action (Stop).
    Danger,
    /// No frame until hovered (Clear).
    Ghost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Small,
    Default,
    Primary,
}

pub fn height(size: Size, g: &Geometry) -> f32 {
    match size {
        Size::Small => g.control_small,
        Size::Default => g.control_default,
        Size::Primary => g.control_primary,
    }
}

/// Colors by kind and state. Disabled stays legible: faint text on a plain surface.
pub fn colors(kind: Kind, state: Interaction, p: &Palette) -> Colors {
    let c = |fill, stroke, content| Colors { fill, stroke, content };
    let none = Color32::TRANSPARENT;
    match (kind, state) {
        (Kind::Ghost, Interaction::Disabled) => c(none, none, p.faint),
        (_, Interaction::Disabled) => c(p.surface, p.border, p.faint),

        (Kind::Primary, Interaction::Idle) => c(p.accent, p.accent, p.accent_ink),
        (Kind::Primary, Interaction::Hovered) => c(p.accent_hover, p.accent_hover, p.accent_ink),
        (Kind::Primary, Interaction::Pressed) => c(p.accent, p.accent_hover, p.accent_ink),

        (Kind::Secondary, Interaction::Idle) => c(p.surface_raised, p.border, p.text),
        (Kind::Secondary, Interaction::Hovered) => c(p.surface_hover, p.border_strong, p.text),
        (Kind::Secondary, Interaction::Pressed) => c(p.accent_soft, p.accent, p.text),

        (Kind::Danger, Interaction::Idle) => c(p.danger_soft, p.danger_border, p.danger),
        (Kind::Danger, Interaction::Hovered) => c(p.danger_soft, p.danger, p.danger),
        (Kind::Danger, Interaction::Pressed) => c(p.danger_border, p.danger, p.text),

        (Kind::Ghost, Interaction::Idle) => c(none, none, p.muted),
        (Kind::Ghost, Interaction::Hovered) => c(p.surface_hover, none, p.text),
        (Kind::Ghost, Interaction::Pressed) => c(p.accent_soft, none, p.text),
    }
}

pub struct Button {
    kind: Kind,
    text: String,
    icon: Option<Icon>,
    size: Size,
    enabled: bool,
    min_width: f32,
}

impl Button {
    pub fn new(kind: Kind, text: impl Into<String>) -> Self {
        Self { kind, text: text.into(), icon: None, size: Size::Default, enabled: true, min_width: 0.0 }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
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

    /// Keeps the width stable when the label changes (Start/Stop).
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    /// Natural width of this button.
    pub fn measure(&self, ui: &egui::Ui, theme: &UiTheme) -> f32 {
        let (s, g) = (&theme.spacing, &theme.geometry);
        let galley = ui.painter().layout_no_wrap(
            self.text.clone(),
            FontId::proportional(theme.typography.body),
            Color32::PLACEHOLDER,
        );
        let icon_w = self.icon.map_or(0.0, |_| g.icon + s.sm);
        let pad = if self.size == Size::Small { s.md } else { s.lg };
        pad * 2.0 + icon_w + galley.size().x
    }

    pub fn show(self, ui: &mut egui::Ui, theme: &UiTheme) -> Response {
        let (s, g, t) = (&theme.spacing, &theme.geometry, &theme.typography);
        let font = FontId::proportional(t.body);
        let galley = ui.painter().layout_no_wrap(self.text.clone(), font, Color32::PLACEHOLDER);
        let icon_w = self.icon.map_or(0.0, |_| g.icon + s.sm);
        let width = self.measure(ui, theme).max(self.min_width);
        let size = egui::vec2(width, height(self.size, g));

        let sense = if self.enabled { Sense::click() } else { Sense::hover() };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        let (enabled, text) = (self.enabled, self.text.clone());
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, &text));

        if ui.is_rect_visible(rect) {
            let c = colors(self.kind, Interaction::of(&response, self.enabled), &theme.palette);
            ui.painter().rect(
                rect,
                corner(g.radius_control),
                c.fill,
                Stroke::new(g.stroke, c.stroke),
                StrokeKind::Inside,
            );
            let content_w = icon_w + galley.size().x;
            let mut x = rect.center().x - content_w / 2.0;
            if let Some(icon) = self.icon {
                let icon_rect = egui::Rect::from_center_size(
                    egui::pos2(x + g.icon / 2.0, rect.center().y),
                    egui::vec2(g.icon, g.icon),
                );
                icons::paint(ui.painter(), icon_rect, icon, c.content, g.icon_stroke);
                x += icon_w;
            }
            let pos = egui::pos2(x, rect.center().y - galley.size().y / 2.0);
            ui.painter().galley(pos, galley, c.content);
            focus_ring(ui, theme, &response, rect, g.radius_control);
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::types::ThemeColors;

    #[test]
    fn primary_uses_accent_and_ink() {
        let p = UiTheme::new(&ThemeColors::default()).palette;
        let c = colors(Kind::Primary, Interaction::Idle, &p);
        assert_eq!((c.fill, c.content), (p.accent, p.accent_ink));
        assert_eq!(colors(Kind::Primary, Interaction::Hovered, &p).fill, p.accent_hover);
    }

    #[test]
    fn danger_is_distinct_from_primary_in_every_enabled_state() {
        let p = UiTheme::new(&ThemeColors::default()).palette;
        for state in [Interaction::Idle, Interaction::Hovered, Interaction::Pressed] {
            assert_ne!(colors(Kind::Danger, state, &p), colors(Kind::Primary, state, &p));
        }
    }

    #[test]
    fn disabled_is_legible_and_inactive_looking() {
        let p = UiTheme::new(&ThemeColors::default()).palette;
        for kind in [Kind::Primary, Kind::Secondary, Kind::Danger, Kind::Ghost] {
            let c = colors(kind, Interaction::Disabled, &p);
            assert_eq!(c.content, p.faint, "{kind:?}");
            assert_ne!(c.content, c.fill, "{kind:?}");
        }
    }

    #[test]
    fn hover_and_press_change_the_look() {
        let p = UiTheme::new(&ThemeColors::default()).palette;
        for kind in [Kind::Primary, Kind::Secondary, Kind::Danger, Kind::Ghost] {
            let idle = colors(kind, Interaction::Idle, &p);
            assert_ne!(idle, colors(kind, Interaction::Hovered, &p), "{kind:?}");
            assert_ne!(idle, colors(kind, Interaction::Pressed, &p), "{kind:?}");
        }
    }

    #[test]
    fn heights_come_from_geometry() {
        let mut g = UiTheme::new(&ThemeColors::default()).geometry;
        g.control_default = 50.0;
        assert_eq!(height(Size::Default, &g), 50.0);
        assert_eq!(height(Size::Primary, &g), g.control_primary);
    }
}
