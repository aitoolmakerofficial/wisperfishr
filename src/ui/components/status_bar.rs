//! Model state, download progress, CPU/RAM, RTF and the last status message.

use eframe::egui;

use crate::ui::view_model::{DownloadState, ModelState, ViewModel};

pub fn show(ui: &mut egui::Ui, vm: &ViewModel) {
    ui.horizontal_wrapped(|ui| {
        match &vm.model {
            ModelState::NotLoaded => ui.label("Model: not loaded"),
            ModelState::Loading => ui.label("Model: loading…"),
            ModelState::Ready { engine, load_secs } => {
                ui.label(format!("Model: {engine} (loaded in {load_secs:.1} s)"))
            }
            ModelState::Failed(e) => ui.colored_label(egui::Color32::LIGHT_RED, format!("Model: {e}")),
        };
    });
    if let DownloadState::Running(line) = &vm.download {
        ui.label(format!("Downloading: {line}"));
    }
    let m = &vm.metrics;
    ui.horizontal_wrapped(|ui| {
        ui.label(format!(
            "CPU (process): {:.0}%   CPU (system): {:.0}%   RAM: {:.0} MiB",
            m.process_cpu, m.system_cpu, m.process_mem_mib
        ))
        .on_hover_text("CPU is % of all logical cores (0–100%).");
    });
    ui.horizontal_wrapped(|ui| {
        let fmt = |r: Option<f32>| r.map_or("—".into(), |r| format!("{r:.3}"));
        ui.label(format!(
            "Speech transcribed: {:.1} s   RTF total: {}   RTF last: {}",
            vm.audio_secs,
            fmt(vm.rtf_total()),
            fmt(vm.last_rtf),
        ))
        .on_hover_text("RTF = decode time / audio duration; below 1 is faster than real time.");
    });
    ui.horizontal_wrapped(|ui| {
        if !vm.status.is_empty() {
            ui.weak(&vm.status);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.weak(format!("v{}", crate::core::version::VERSION));
        });
    });
}
