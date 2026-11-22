//! Single-line text field at the default control height; focus shows the accent outline
//! (from the theme adapter).

use eframe::egui::{self, Margin, Response};

use crate::ui::theme::UiTheme;

pub fn show(ui: &mut egui::Ui, theme: &UiTheme, text: &mut String, hint: &str, width: f32) -> Response {
    let (s, g) = (&theme.spacing, &theme.geometry);
    let pad = |v: f32| v.round().clamp(0.0, i8::MAX as f32) as i8;
    ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint.to_owned())
            .align(egui::Align2::LEFT_CENTER)
            .margin(Margin::symmetric(pad(s.md), pad(s.xs)))
            .min_size(egui::vec2(width, g.control_default))
            .desired_width(width),
    )
}
