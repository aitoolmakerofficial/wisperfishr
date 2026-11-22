//! Transitional settings form shown by the gear (amber step 4); replaced by the sectioned
//! settings window in step 5.

use std::path::PathBuf;

use eframe::egui;

use crate::core::events::Command;
use crate::ui::theme::UiTheme;
use crate::ui::view_model::{DownloadState, ModelState, ViewModel};
use crate::ui::widgets::button::{Button, Kind};
use crate::ui::widgets::icon_button::IconButton;
use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::{select, text_input, toggle};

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
        let mut auto = settings.clipboard.auto_copy;
        if toggle::show(ui, theme, &mut auto, "Auto-copy after Stop", true).changed() {
            out.extend(vm.change_settings(|s| s.clipboard.auto_copy = auto));
        }
        let mut clear = settings.ui.clear_on_start;
        if toggle::show(ui, theme, &mut clear, "Clear on start", true).changed() {
            out.extend(vm.change_settings(|s| s.ui.clear_on_start = clear));
        }
    });

    ui.horizontal(|ui| {
        ui.label("Expected language:");
        let options: Vec<(String, String)> =
            LANGUAGES.iter().map(|(c, n)| ((*c).to_owned(), format!("{n} ({c})"))).collect();
        let mut lang = settings.expected_language.clone();
        let shown = options
            .iter()
            .find(|(c, _)| *c == lang)
            .map_or_else(|| lang.clone(), |(_, n)| n.clone());
        if select::show(ui, theme, "lang", &mut lang, &options, &shown, g.select_width).changed() {
            out.extend(vm.change_settings(|s| s.expected_language = lang));
        }
        ui.weak("(metadata only: the model detects language itself)");
    });

    ui.horizontal(|ui| {
        ui.label("Microphone:");
        let mut options = vec![(String::new(), "System default".to_owned())];
        options.extend(vm.devices.iter().map(|d| (d.clone(), d.clone())));
        let mut device = settings.capture.device.clone();
        let shown = options
            .iter()
            .find(|(d, _)| *d == device)
            .map_or_else(|| device.clone(), |(_, n)| n.clone());
        let changed = ui
            .add_enabled_ui(!busy, |ui| select::show(ui, theme, "dev", &mut device, &options, &shown, g.select_width).changed())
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
