//! The transcript view. Read-only: the controller owns the transcript; text stays selectable.

use eframe::egui;

use crate::ui::theme::UiTheme;
use crate::ui::view_model::ViewModel;
use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::metric_row::{self, text_counts};
use crate::ui::widgets::{empty_state, frame};

pub fn show(ui: &mut egui::Ui, vm: &ViewModel, theme: &UiTheme) {
    frame::section_header(ui, theme, "Transcript", |ui| {
        let (words, chars) = text_counts(&vm.transcript);
        metric_row::show(ui, theme, &[format!("{words} words"), format!("{chars} characters")]);
    });
    frame::inset(theme).show(ui, |ui| {
        // Content scrolls inside the well; it never grows the window.
        let visible_height = ui.available_height();
        if vm.transcript.is_empty() {
            let hotkey = vm.settings.as_ref().map(|s| empty_state::format_hotkey(&s.hotkey.binding));
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                empty_state::show(
                    ui,
                    theme,
                    visible_height,
                    Icon::Wave,
                    "Speak, rustyfish does the rest",
                    "Press Record or use the hotkey. Text appears here while you speak.",
                    hotkey.as_deref(),
                );
            });
            return;
        }
        egui::ScrollArea::vertical()
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut text = vm.transcript.as_str();
                ui.add(
                    egui::TextEdit::multiline(&mut text)
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY),
                );
            });
    });
}
