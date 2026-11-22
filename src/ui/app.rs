//! `eframe::App`: applies the theme, feeds bus events into the view model and renders the
//! screen from components (Art. 6).

use std::sync::mpsc::Receiver;
use std::time::Duration;

use eframe::egui;

use crate::core::bus::CommandSender;
use crate::core::events::{Command, Event};
use crate::core::types::ThemeColors;

use super::components::{action_bar, bottom_bar, download_dialog, header, settings_panel, transcript};
use super::i18n::Lang;
use super::theme::{style, UiTheme};
use super::view_model::ViewModel;
use super::widgets::button::{Button, Kind};
use super::widgets::frame;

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
        let theme = &self.theme;
        let lang = Lang::from_code(self.vm.settings.as_ref().map_or("", |s| s.ui.language.as_str()));
        let s = lang.strings();
        let vm = &mut self.vm;

        egui::Panel::top("header").resizable(false).frame(frame::panel(theme)).show(ui, |ui| {
            header::show(ui, vm, theme, s);
        });
        egui::Panel::top("action_bar").resizable(false).frame(frame::panel(theme)).show(ui, |ui| {
            action_bar::show(ui, vm, theme, s, &mut out);
        });
        egui::Panel::bottom("bottom_bar").resizable(false).frame(frame::panel(theme)).show(ui, |ui| {
            bottom_bar::show(ui, vm, theme, s, &mut out);
        });
        egui::CentralPanel::default().frame(frame::panel(theme)).show(ui, |ui| {
            transcript::show(ui, vm, theme, s);
        });

        download_dialog::show(&ctx, vm, theme, s, &mut out);
        if vm.settings_window.is_some() {
            // Transitional form until the sectioned settings window (amber step 5).
            let modal = egui::Modal::new(egui::Id::unique("settings")).frame(frame::card(theme)).show(&ctx, |ui| {
                frame::section_header(ui, theme, s.settings, |ui| {
                    if Button::new(Kind::Primary, "OK").show(ui, theme).clicked() {
                        vm.settings_window = None;
                    }
                });
                ui.add_space(theme.spacing.sm);
                settings_panel::show(ui, vm, theme, &mut out);
            });
            if modal.should_close() {
                vm.settings_window = None;
            }
        }

        self.send_all(out);
        // Keep metrics, the timer and notices fresh.
        ui.ctx().request_repaint_after(Duration::from_millis(500));
    }
}
