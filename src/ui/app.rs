//! `eframe::App`: feeds bus events into the view model and renders components (Art. 6).

use std::sync::mpsc::Receiver;
use std::time::Duration;

use eframe::egui;

use crate::core::bus::CommandSender;
use crate::core::events::{Command, Event};

use super::components::{controls, download_dialog, settings_panel, status_bar, transcript};
use super::view_model::ViewModel;

pub struct RustyfishApp {
    events: Receiver<Event>,
    commands: CommandSender,
    vm: ViewModel,
}

impl RustyfishApp {
    pub fn new(events: Receiver<Event>, commands: CommandSender) -> Self {
        Self { events, commands, vm: ViewModel::default() }
    }

    fn send_all(&self, out: Vec<Command>) {
        for cmd in out {
            self.commands.send(cmd);
        }
    }
}

impl eframe::App for RustyfishApp {
    /// Runs before every frame and also while the window is minimized (Art. 5.6).
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(ev) = self.events.try_recv() {
            self.vm.apply(ev);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut out = Vec::new();
        let ctx = ui.ctx().clone();
        download_dialog::show(&ctx, &mut self.vm, &mut out);

        egui::Panel::top("controls").show(ui, |ui| {
            ui.add_space(4.0);
            controls::show(ui, &self.vm, &mut out);
            ui.add_space(4.0);
            settings_panel::show(ui, &mut self.vm, &mut out);
            ui.add_space(4.0);
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.add_space(4.0);
            status_bar::show(ui, &self.vm);
            ui.add_space(4.0);
        });
        egui::CentralPanel::default().show(ui, |ui| transcript::show(ui, &self.vm));

        self.send_all(out);
        // Keep metrics and indicators fresh.
        ui.ctx().request_repaint_after(Duration::from_millis(500));
    }
}
