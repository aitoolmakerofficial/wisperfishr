//! Asks the user before any model download (Art. 8.2).

use eframe::egui;

use crate::core::events::Command;
use crate::ui::view_model::{DownloadState, ViewModel};

pub fn show(ctx: &egui::Context, vm: &mut ViewModel, out: &mut Vec<Command>) {
    let DownloadState::Offer(jobs) = &vm.download else {
        return;
    };
    let mut decision = None;
    egui::Window::new("Model files missing")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.label("These files are not on disk. Download them now?");
            ui.label("This is the only time rustyfish uses the network.");
            ui.add_space(6.0);
            for job in jobs {
                ui.monospace(format!("{}\n  ← {}", job.dest.display(), job.url));
            }
            ui.add_space(6.0);
            ui.label("Or cancel and set existing paths below.");
            ui.horizontal(|ui| {
                if ui.button("Download").clicked() {
                    decision = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    decision = Some(false);
                }
            });
        });
    match decision {
        Some(true) => out.push(Command::DownloadModels),
        Some(false) => vm.download = DownloadState::Hidden,
        None => {}
    }
}
