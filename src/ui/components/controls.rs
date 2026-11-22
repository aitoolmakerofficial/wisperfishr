//! Record/Stop, Copy, Clear and the behavior toggles.

use eframe::egui;

use crate::core::events::Command;
use crate::ui::theme::UiTheme;
use crate::ui::view_model::{SessionState, ViewModel};

pub fn show(ui: &mut egui::Ui, vm: &ViewModel, theme: &UiTheme, out: &mut Vec<Command>) {
    ui.horizontal(|ui| {
        if vm.recording() {
            if ui.button("⏹ Stop").clicked() {
                out.push(Command::Stop);
            }
            let (color, label) = if vm.speech {
                (theme.palette.success, "● speech")
            } else {
                (theme.palette.muted, "● listening")
            };
            let device = match &vm.session {
                SessionState::Recording(info) => format!("{} @ {} Hz", info.device_name, info.sample_rate),
                _ => String::new(),
            };
            ui.colored_label(color, label).on_hover_text(device);
        } else if ui
            .add_enabled(vm.models_ready() && !vm.busy(), egui::Button::new("⏺ Record"))
            .clicked()
        {
            out.push(Command::Start);
        }
        if matches!(vm.session, SessionState::Finishing) {
            ui.spinner();
        }

        ui.separator();
        if ui.add_enabled(!vm.transcript.is_empty(), egui::Button::new("Copy")).clicked() {
            out.push(Command::CopyTranscript);
        }
        if let Some(s) = &vm.settings {
            let mut auto = s.clipboard.auto_copy;
            if ui
                .toggle_value(&mut auto, "Auto-copy")
                .on_hover_text("After Stop, copy the whole transcript to the clipboard.")
                .changed()
            {
                out.extend(vm.change_settings(|s| s.clipboard.auto_copy = auto));
            }
        }
        if ui.add_enabled(!vm.busy(), egui::Button::new("Clear")).clicked() {
            out.push(Command::Clear);
        }
        if let Some(s) = &vm.settings {
            let mut clear = s.ui.clear_on_start;
            if ui
                .toggle_value(&mut clear, "Clear on start")
                .on_hover_text("Clear the transcript when a new recording starts.")
                .changed()
            {
                out.extend(vm.change_settings(|s| s.ui.clear_on_start = clear));
            }
        }
    });
}
