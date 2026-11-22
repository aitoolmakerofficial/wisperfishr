//! The transcript view. Read-only: the controller owns the transcript; text stays selectable.

use eframe::egui;

use crate::ui::view_model::ViewModel;

pub fn show(ui: &mut egui::Ui, vm: &ViewModel) {
    egui::ScrollArea::vertical()
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut text = vm.transcript.as_str();
            ui.add(
                egui::TextEdit::multiline(&mut text)
                    .hint_text("Transcript appears here while you speak.")
                    .desired_width(f32::INFINITY)
                    .desired_rows(12),
            );
        });
}
