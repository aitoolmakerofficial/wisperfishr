//! Asks the user before any model download (Art. 8.2).

use eframe::egui;

use crate::core::events::Command;
use crate::ui::theme::UiTheme;
use crate::ui::view_model::{DownloadState, ViewModel};
use crate::ui::widgets::button::{Button, Kind};
use crate::ui::widgets::frame;

pub fn show(ctx: &egui::Context, vm: &mut ViewModel, theme: &UiTheme, out: &mut Vec<Command>) {
    let DownloadState::Offer(jobs) = &vm.download else {
        return;
    };
    let mut decision = None;
    egui::Window::new("Model files missing")
        .collapsible(false)
        .resizable(false)
        .frame(frame::card(theme))
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.label("These files are not on disk. Download them now?");
            ui.label("This is the only time rustyfish uses the network.");
            ui.add_space(theme.spacing.sm);
            for job in jobs {
                ui.monospace(format!("{}\n  \u{2190} {}", job.dest.display(), job.url));
            }
            ui.add_space(theme.spacing.sm);
            ui.label("Or cancel and set existing paths below.");
            ui.horizontal(|ui| {
                if Button::new(Kind::Primary, "Download").show(ui, theme).clicked() {
                    decision = Some(true);
                }
                if Button::new(Kind::Secondary, "Cancel").show(ui, theme).clicked() {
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
