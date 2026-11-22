//! Asks the user before any model download (Art. 8.2).

use eframe::egui;

use crate::core::events::Command;
use crate::ui::i18n::Strings;
use crate::ui::theme::UiTheme;
use crate::ui::view_model::{DownloadState, ViewModel};
use crate::ui::widgets::button::{Button, Kind};
use crate::ui::widgets::frame;

pub fn show(ctx: &egui::Context, vm: &mut ViewModel, theme: &UiTheme, s: &Strings, out: &mut Vec<Command>) {
    let DownloadState::Offer(jobs) = &vm.download else {
        return;
    };
    let mut decision = None;
    egui::Window::new(s.download_title)
        .collapsible(false)
        .resizable(false)
        .frame(frame::card(theme))
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.label(s.download_question);
            ui.label(s.download_network_note);
            ui.add_space(theme.spacing.sm);
            for job in jobs {
                ui.monospace(format!("{}\n  \u{2190} {}", job.dest.display(), job.url));
            }
            ui.add_space(theme.spacing.sm);
            ui.label(s.download_or_cancel);
            ui.horizontal(|ui| {
                if Button::new(Kind::Primary, s.download).show(ui, theme).clicked() {
                    decision = Some(true);
                }
                if Button::new(Kind::Secondary, s.cancel).show(ui, theme).clicked() {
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
