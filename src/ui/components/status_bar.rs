//! Model state, download progress, CPU/RAM, RTF and the last status message.

use eframe::egui;

use crate::ui::theme::UiTheme;
use crate::ui::view_model::{DownloadState, ModelState, ViewModel};
use crate::ui::widgets::metric_row::{self, format_mib, format_percent, format_rtf, format_secs};
use crate::ui::widgets::status_badge::{self, Tone};

pub fn show(ui: &mut egui::Ui, vm: &ViewModel, theme: &UiTheme) {
    let (tone, text) = match &vm.model {
        ModelState::NotLoaded => (Tone::Idle, "Model: not loaded".to_owned()),
        ModelState::Loading => (Tone::Busy, "Model: loading…".to_owned()),
        ModelState::Ready { engine, load_secs } => {
            (Tone::Done, format!("Model: {engine} (loaded in {load_secs:.1} s)"))
        }
        ModelState::Failed(e) => (Tone::Error, format!("Model: {e}")),
    };
    if matches!(vm.model, ModelState::Failed(_)) {
        // Long error text wraps; the chip is for short states.
        status_badge::show(ui, theme, tone, &text);
    } else {
        status_badge::chip(ui, theme, tone, &text);
    }
    if let DownloadState::Running(line) = &vm.download {
        ui.label(format!("Downloading: {line}"));
    }
    let m = &vm.metrics;
    metric_row::show(
        ui,
        theme,
        &[
            format!("CPU (process) {}", format_percent(m.process_cpu)),
            format!("CPU (system) {}", format_percent(m.system_cpu)),
            format!("RAM {}", format_mib(m.process_mem_mib)),
        ],
    )
    .on_hover_text("CPU is % of all logical cores (0–100%).");
    metric_row::show(
        ui,
        theme,
        &[
            format!("Speech transcribed {}", format_secs(vm.audio_secs)),
            format!("RTF total {}", format_rtf(vm.rtf_total())),
            format!("RTF last {}", format_rtf(vm.last_rtf)),
        ],
    )
    .on_hover_text("RTF = decode time / audio duration; below 1 is faster than real time.");
    ui.horizontal_wrapped(|ui| {
        if !vm.status.is_empty() {
            ui.weak(&vm.status);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.weak(format!("v{}", crate::core::version::VERSION));
        });
    });
}
