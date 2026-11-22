//! Language, microphone, hotkey and model paths.

use std::path::PathBuf;

use eframe::egui;

use crate::core::events::Command;
use crate::ui::theme::UiTheme;
use crate::ui::view_model::{DownloadState, ModelState, ViewModel};
use crate::ui::widgets::button::{Button, Kind};
use crate::ui::widgets::icon_button::IconButton;
use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::{select, text_input};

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
    let g = &theme.geometry;

    ui.horizontal(|ui| {
        ui.label("Expected language:");
        let options: Vec<(String, String)> =
            LANGUAGES.iter().map(|(c, n)| ((*c).to_owned(), format!("{n} ({c})"))).collect();
        let mut lang = settings.expected_language.clone();
        if select::show(ui, theme, "lang", &mut lang, &options, &settings.expected_language, g.select_width) {
            out.extend(vm.change_settings(|s| s.expected_language = lang));
        }
        ui.weak("(metadata only: the model detects language itself)");
    });

    ui.horizontal(|ui| {
        ui.label("Microphone:");
        let mut options = vec![(String::new(), "System default".to_owned())];
        options.extend(vm.devices.iter().map(|d| (d.clone(), d.clone())));
        let mut device = settings.capture.device.clone();
        let changed = ui
            .add_enabled_ui(!busy, |ui| {
                select::show(ui, theme, "dev", &mut device, &options, &settings.capture.device, g.select_width)
            })
            .inner;
        if changed {
            out.extend(vm.change_settings(|s| s.capture.device = device));
        }
        if IconButton::new(Icon::Refresh, "Refresh the device list")
            .kind(Kind::Secondary)
            .enabled(!busy)
            .show(ui, theme)
            .clicked()
        {
            out.push(Command::RefreshDevices);
        }
    });

    ui.horizontal(|ui| {
        ui.label("Start/stop hotkey:");
        text_input::show(ui, theme, &mut vm.edits.hotkey, "e.g. Ctrl+Shift+Space, F9; empty = off", g.select_width);
        if Button::new(Kind::Secondary, "Apply").show(ui, theme).clicked() {
            let binding = vm.edits.hotkey.trim().to_owned();
            out.extend(vm.change_settings(|s| s.hotkey.binding = binding));
        }
        let color = if vm.hotkey_active { theme.palette.success } else { theme.palette.muted };
        ui.colored_label(color, &vm.hotkey_status);
    });

    ui.horizontal(|ui| {
        ui.label("Model dir:");
        ui.add_enabled_ui(!busy, |ui| {
            text_input::show(ui, theme, &mut vm.edits.model_dir, "", g.path_field_width);
        });
    });
    ui.horizontal(|ui| {
        ui.label("VAD model:");
        ui.add_enabled_ui(!busy, |ui| {
            text_input::show(ui, theme, &mut vm.edits.vad_model, "", g.path_field_width);
        });
        let loading = matches!(vm.model, ModelState::Loading)
            || matches!(vm.download, DownloadState::Running(_));
        if Button::new(Kind::Secondary, "Load").enabled(!busy && !loading).show(ui, theme).clicked() {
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
