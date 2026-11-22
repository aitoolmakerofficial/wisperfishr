//! Drop-down select. The box is styled by the theme adapter; the chevron is a painted icon.

use eframe::egui;

use super::icons::{self, Icon};
use crate::ui::theme::UiTheme;

/// Shows `options` as (value, label); returns `true` when the user picked another value.
/// `fallback` is shown when the current value is not among the options.
pub fn show<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    theme: &UiTheme,
    id_salt: &str,
    value: &mut T,
    options: &[(T, String)],
    fallback: &str,
    width: f32,
) -> bool {
    let current = options
        .iter()
        .find(|(v, _)| v == value)
        .map_or_else(|| fallback.to_owned(), |(_, label)| label.clone());
    let (icon_side, icon_stroke) = (theme.geometry.icon, theme.geometry.icon_stroke);
    let before = value.clone();
    egui::ComboBox::from_id_salt(id_salt)
        .width(width)
        .selected_text(current)
        .icon(move |ui, rect, visuals, _open| {
            let r = egui::Rect::from_center_size(rect.center(), egui::vec2(icon_side, icon_side));
            icons::paint(ui.painter(), r, Icon::ChevronDown, visuals.fg_stroke.color, icon_stroke);
        })
        .show_ui(ui, |ui| {
            for (v, label) in options {
                ui.selectable_value(value, v.clone(), label);
            }
        });
    *value != before
}
