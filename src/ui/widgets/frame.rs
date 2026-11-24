//! Window shell, cards and sunken wells.

use eframe::egui::{self, Frame, Margin, Stroke};

use super::state::corner;
use crate::ui::theme::UiTheme;

fn px(v: f32) -> i8 {
    v.round().clamp(0.0, i8::MAX as f32) as i8
}

fn margin(x: f32, y: f32) -> Margin {
    Margin::symmetric(px(x), px(y))
}

/// Background of the window panels.
pub fn panel(theme: &UiTheme) -> Frame {
    Frame::new()
        .fill(theme.palette.window)
        .inner_margin(margin(theme.spacing.lg, theme.spacing.md))
}

/// Panel whose `top` / `bottom` margin is half of the side margin: two such edges meeting
/// around the transcript well add up to the side gap.
pub fn panel_halves(theme: &UiTheme, top: bool, bottom: bool) -> Frame {
    let (side, y, half) = (theme.spacing.lg, theme.spacing.md, theme.spacing.lg / 2.0);
    let mut m = margin(side, y);
    if top {
        m.top = px(half);
    }
    if bottom {
        m.bottom = px(half);
    }
    panel(theme).inner_margin(m)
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

/// Full-width row of exactly `height`, items centered vertically.
pub fn footer_row<R>(ui: &mut egui::Ui, height: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let size = egui::vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_size(size);
        ui.set_max_height(height);
        add(ui)
    })
    .inner
}
