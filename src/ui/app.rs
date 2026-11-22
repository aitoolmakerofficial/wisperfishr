//! `eframe::App`: feeds bus events into the view model and renders components (Art. 6).

use std::sync::mpsc::Receiver;
use std::time::Duration;

use eframe::egui;

use crate::core::bus::CommandSender;
use crate::core::events::{Command, Event};
use crate::core::types::ThemeColors;

use super::components::{controls, download_dialog, settings_panel, status_bar, transcript};
use super::theme::{style, UiTheme};
use super::view_model::ViewModel;

pub struct RustyfishApp {
    events: Receiver<Event>,
    commands: CommandSender,
    vm: ViewModel,
    theme: UiTheme,
    /// Overrides the installed theme was built from.
    theme_colors: ThemeColors,
}

impl RustyfishApp {
    pub fn new(ctx: &egui::Context, events: Receiver<Event>, commands: CommandSender) -> Self {
        let theme_colors = ThemeColors::default();
        let theme = UiTheme::new(&theme_colors);
        style::install(ctx, &theme);
        Self { events, commands, vm: ViewModel::default(), theme, theme_colors }
    }

    fn send_all(&self, out: Vec<Command>) {
        for cmd in out {
            self.commands.send(cmd);
        }
    }

    /// Rebuilds the theme only when the user's color overrides change.
    fn sync_theme(&mut self, ctx: &egui::Context) {
        let Some(colors) = self.vm.settings.as_ref().map(|s| &s.ui.theme_colors) else {
            return;
        };
        if *colors != self.theme_colors {
            self.theme_colors = colors.clone();
            self.theme = UiTheme::new(&self.theme_colors);
            style::install(ctx, &self.theme);
        }
    }
}

impl eframe::App for RustyfishApp {
    /// Runs before every frame and also while the window is minimized (Art. 5.6).
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(ev) = self.events.try_recv() {
            self.vm.apply(ev);
        }
        self.sync_theme(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut out = Vec::new();
        let ctx = ui.ctx().clone();
        download_dialog::show(&ctx, &mut self.vm, &mut out);

        let theme = &self.theme;
        egui::Panel::top("controls").show(ui, |ui| {
            ui.add_space(theme.spacing.xs);
            controls::show(ui, &self.vm, theme, &mut out);
            ui.add_space(theme.spacing.xs);
            settings_panel::show(ui, &mut self.vm, theme, &mut out);
            ui.add_space(theme.spacing.xs);
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.add_space(theme.spacing.xs);
            status_bar::show(ui, &self.vm, theme);
            ui.add_space(theme.spacing.xs);
        });
        egui::CentralPanel::default().show(ui, |ui| transcript::show(ui, &self.vm));

        self.send_all(out);
        // Keep metrics and indicators fresh.
        ui.ctx().request_repaint_after(Duration::from_millis(500));
    }
}
