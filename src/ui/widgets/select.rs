//! Drop-down select. The box is styled by the theme adapter; the chevron is a painted icon.

use eframe::egui;

use super::icons::{self, Icon};
use crate::ui::theme::UiTheme;

/// Shows `options` as (value, label) in the popup and `shown` in the closed box. The
/// response is the box; `changed()` is set when the user picked another value.
pub fn show<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    theme: &UiTheme,
    id_salt: &str,
    value: &mut T,
    options: &[(T, String)],
    shown: &str,
    width: f32,
) -> egui::Response {
    let (icon_side, icon_stroke) = (theme.geometry.icon, theme.geometry.icon_stroke);
    let before = value.clone();
    let mut response = egui::ComboBox::from_id_salt(id_salt)
        .width(width)
        .selected_text(shown.to_owned())
        .icon(move |ui, rect, visuals, _open| {
            let r = egui::Rect::from_center_size(rect.center(), egui::vec2(icon_side, icon_side));
            icons::paint(ui.painter(), r, Icon::ChevronDown, visuals.fg_stroke.color, icon_stroke);
        })
        .show_ui(ui, |ui| {
            for (v, label) in options {
                ui.selectable_value(value, v.clone(), label);
            }
        })
        .response;
    if *value != before {
        response.mark_changed();
    }
    response
}
