//! Window shell, cards, sunken wells and section headers.

use eframe::egui::{self, Frame, Margin, RichText, Stroke};

use super::state::corner;
use crate::ui::theme::UiTheme;

fn margin(x: f32, y: f32) -> Margin {
    let m = |v: f32| v.round().clamp(0.0, i8::MAX as f32) as i8;
    Margin::symmetric(m(x), m(y))
}

/// Background of the window panels.
pub fn panel(theme: &UiTheme) -> Frame {
    Frame::new()
        .fill(theme.palette.window)
        .inner_margin(margin(theme.spacing.lg, theme.spacing.md))
}

/// Raised card: dialogs and grouped blocks.
pub fn card(theme: &UiTheme) -> Frame {
    Frame::new()
        .fill(theme.palette.surface)
        .stroke(Stroke::new(theme.geometry.stroke, theme.palette.border))
        .corner_radius(corner(theme.geometry.radius_panel))
        .inner_margin(margin(theme.spacing.lg, theme.spacing.lg))
}

/// Sunken well: the transcript area.
pub fn inset(theme: &UiTheme) -> Frame {
    Frame::new()
        .fill(theme.palette.desktop)
        .stroke(Stroke::new(theme.geometry.stroke, theme.palette.border))
        .corner_radius(corner(theme.geometry.radius_control))
        .inner_margin(margin(theme.spacing.md, theme.spacing.md))
}

/// Section title on the left, `right` content aligned to the right.
pub fn section_header(
    ui: &mut egui::Ui,
    theme: &UiTheme,
    title: &str,
    right: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(theme.typography.heading).color(theme.palette.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
    });
}
