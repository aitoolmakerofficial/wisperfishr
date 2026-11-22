//! Interaction state shared by the painted widgets, and the keyboard focus ring.

use eframe::egui::{self, CornerRadius, Rect, Response, Stroke, StrokeKind};

use crate::ui::theme::UiTheme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interaction {
    Idle,
    Hovered,
    Pressed,
    Disabled,
}

impl Interaction {
    pub fn of(response: &Response, enabled: bool) -> Self {
        if !enabled {
            Self::Disabled
        } else if response.is_pointer_button_down_on() {
            Self::Pressed
        } else if response.hovered() {
            Self::Hovered
        } else {
            Self::Idle
        }
    }
}

/// Fill, outline and content (text/icon) colors of a control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colors {
    pub fill: egui::Color32,
    pub stroke: egui::Color32,
    pub content: egui::Color32,
}

/// Accent ring around a control that has keyboard focus. Mouse clicks do not focus buttons in
/// egui, so the ring appears only during keyboard navigation (and in text fields).
pub fn focus_ring(ui: &egui::Ui, theme: &UiTheme, response: &Response, rect: Rect, radius: f32) {
    if !response.has_focus() {
        return;
    }
    let gap = theme.geometry.focus_stroke;
    ui.painter().rect_stroke(
        rect.expand(gap),
        corner(radius + gap),
        Stroke::new(theme.geometry.focus_stroke, theme.palette.accent),
        StrokeKind::Outside,
    );
}

pub fn corner(radius: f32) -> CornerRadius {
    CornerRadius::same(radius.round().clamp(0.0, u8::MAX as f32) as u8)
}
