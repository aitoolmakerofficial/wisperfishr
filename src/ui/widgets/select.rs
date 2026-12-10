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

/// A select whose items carry a color swatch `[surface, accent]`; the swatch of the current value
/// is shown to the left of the closed box.
pub fn show_swatched<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    theme: &UiTheme,
    id_salt: &str,
    value: &mut T,
    options: &[(T, String, [egui::Color32; 2])],
    width: f32,
) -> egui::Response {
    let current = options.iter().find(|(v, ..)| v == value);
    let shown = current.map_or("", |(_, label, _)| label.as_str()).to_owned();
    let (icon_side, icon_stroke) = (theme.geometry.icon, theme.geometry.icon_stroke);
    let before = value.clone();
    let mut response = egui::ComboBox::from_id_salt(id_salt)
        .width(width)
        .selected_text(shown)
        .height(f32::INFINITY)
        .icon(move |ui, rect, visuals, _open| {
            let r = egui::Rect::from_center_size(rect.center(), egui::vec2(icon_side, icon_side));
            icons::paint(ui.painter(), r, Icon::ChevronDown, visuals.fg_stroke.color, icon_stroke);
        })
        .show_ui(ui, |ui| {
            for (v, label, colors) in options {
                if swatch_item(ui, theme, label, *colors, v == value).clicked() {
                    *value = v.clone();
                }
            }
        })
        .response;
    if let Some((.., colors)) = current {
        let side = theme.geometry.icon;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
        paint_swatch(ui.painter(), rect, theme, *colors);
    }
    if *value != before {
        response.mark_changed();
    }
    response
}

/// A full-width popup row: swatch and label; highlighted when hovered or selected.
fn swatch_item(ui: &mut egui::Ui, theme: &UiTheme, label: &str, colors: [egui::Color32; 2], selected: bool) -> egui::Response {
    let (g, sp, p) = (&theme.geometry, &theme.spacing, &theme.palette);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), g.control_default), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() {
            p.surface_hover
        } else if selected {
            p.accent_soft
        } else {
            egui::Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, g.radius_small, fill);
        let swatch = egui::Rect::from_min_size(egui::pos2(rect.left() + sp.sm, rect.center().y - g.icon / 2.0), egui::vec2(g.icon, g.icon));
        paint_swatch(ui.painter(), swatch, theme, colors);
        let font = egui::TextStyle::Button.resolve(ui.style());
        ui.painter().text(egui::pos2(swatch.right() + sp.sm, rect.center().y), egui::Align2::LEFT_CENTER, label, font, p.text);
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, selected, label));
    response
}

/// A surface square with an accent dot.
fn paint_swatch(painter: &egui::Painter, rect: egui::Rect, theme: &UiTheme, [surface, accent]: [egui::Color32; 2]) {
    let g = &theme.geometry;
    painter.rect(rect, g.radius_small, surface, egui::Stroke::new(g.stroke, theme.palette.border_strong), egui::StrokeKind::Inside);
    painter.circle_filled(rect.center(), g.icon * 0.28, accent);
}
