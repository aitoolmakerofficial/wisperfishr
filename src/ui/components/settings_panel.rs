//! Language, microphone, hotkey and model paths.

use std::path::PathBuf;

use eframe::egui;

use crate::core::events::Command;
use crate::ui::theme::UiTheme;
use crate::ui::view_model::{DownloadState, ModelState, ViewModel};

const LANGUAGES: &[(&str, &str)] = &[
    ("en", "English"),
    ("de", "German"),
    ("es", "Spanish"),
    ("fr", "French"),
    ("el", "Greek"),
    ("sk", "Slovak"),
    ("ru", "Russian"),
];

pub fn show(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, out: &mut Vec<Command>) {
    let Some(settings) = vm.settings.clone() else {
        ui.label("loading settings…");
        return;
    };
    let busy = vm.busy();

    ui.horizontal(|ui| {
        ui.label("Expected language:");
        let current = LANGUAGES
            .iter()
            .find(|(c, _)| *c == settings.expected_language)
            .map_or(settings.expected_language.clone(), |(c, n)| format!("{n} ({c})"));
        let mut lang = settings.expected_language.clone();
        egui::ComboBox::from_id_salt("lang").selected_text(current).show_ui(ui, |ui| {
            for (code, name) in LANGUAGES {
                ui.selectable_value(&mut lang, (*code).to_owned(), format!("{name} ({code})"));
            }
        });
        out.extend(vm.change_settings(|s| s.expected_language = lang));
        ui.weak("(metadata only: the model detects language itself)");
    });

    ui.horizontal(|ui| {
        ui.label("Microphone:");
        let mut device = settings.capture.device.clone();
        let current = if device.is_empty() { "System default".to_owned() } else { device.clone() };
        ui.add_enabled_ui(!busy, |ui| {
            egui::ComboBox::from_id_salt("dev").selected_text(current).show_ui(ui, |ui| {
                ui.selectable_value(&mut device, String::new(), "System default");
                for d in &vm.devices {
                    ui.selectable_value(&mut device, d.clone(), d);
                }
            });
        });
        out.extend(vm.change_settings(|s| s.capture.device = device));
        if ui.add_enabled(!busy, egui::Button::new("⟳")).clicked() {
            out.push(Command::RefreshDevices);
        }
    });

    ui.horizontal(|ui| {
        ui.label("Start/stop hotkey:");
        ui.add(
            egui::TextEdit::singleline(&mut vm.edits.hotkey)
                .align(egui::Align2::LEFT_CENTER)
                .hint_text("e.g. Ctrl+Shift+Space, F9; empty = off")
                .desired_width(180.0),
        );
        if ui.button("Apply").clicked() {
            let binding = vm.edits.hotkey.trim().to_owned();
            out.extend(vm.change_settings(|s| s.hotkey.binding = binding));
        }
        let color = if vm.hotkey_active { theme.palette.success } else { theme.palette.muted };
        ui.colored_label(color, &vm.hotkey_status);
    });

    ui.horizontal(|ui| {
        ui.label("Model dir:");
        ui.add_enabled(
            !busy,
            egui::TextEdit::singleline(&mut vm.edits.model_dir)
                .align(egui::Align2::LEFT_CENTER)
                .desired_width(420.0),
        );
    });
    ui.horizontal(|ui| {
        ui.label("VAD model:");
        ui.add_enabled(
            !busy,
            egui::TextEdit::singleline(&mut vm.edits.vad_model)
                .align(egui::Align2::LEFT_CENTER)
                .desired_width(420.0),
        );
        let loading = matches!(vm.model, ModelState::Loading)
            || matches!(vm.download, DownloadState::Running(_));
        if ui.add_enabled(!busy && !loading, egui::Button::new("Load")).clicked() {
            let model_dir = PathBuf::from(vm.edits.model_dir.trim());
            let vad = PathBuf::from(vm.edits.vad_model.trim());
            // Changed paths reload through ApplySettings; unchanged paths reload explicitly.
            let change = vm.change_settings(|s| {
                s.stt.model_dir = model_dir;
                s.vad.model = vad;
            });
            out.push(change.unwrap_or(Command::ReloadModels));
        }
    });
}
