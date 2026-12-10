//! `eframe::App`: applies the theme, feeds bus events into the view model and renders the
//! screen from components (Art. 6).

use std::sync::mpsc::Receiver;
use std::time::Duration;

use eframe::egui;

use crate::core::bus::CommandSender;
use crate::core::events::{Command, Event};
use crate::core::types::{ColorScheme, ThemeColors};

use super::components::floating_widget::{self, WidgetWindow};
use super::components::{action_bar, bottom_bar, header, settings_window, transcript};
use super::i18n::Lang;
use super::theme::{style, UiTheme};
use super::view_model::ViewModel;
use super::widgets::frame;

pub struct RustyfishApp {
    events: Receiver<Event>,
    commands: CommandSender,
    vm: ViewModel,
    theme: UiTheme,
    /// Scheme and overrides the installed theme was built from.
    color_scheme: ColorScheme,
    theme_colors: ThemeColors,
    /// The window was checked against the monitor size (once, when the size is known).
    fitted: bool,
    widget: WidgetWindow,
}

/// Window size that fits `monitor` (logical points) with a margin for the taskbar and the
/// title bar, never below `min`; `None` when `inner` already fits.
pub fn fit_window(inner: egui::Vec2, monitor: egui::Vec2, min: egui::Vec2) -> Option<egui::Vec2> {
    let room = monitor * 0.9;
    if inner.x <= room.x && inner.y <= room.y {
        return None;
    }
    Some(inner.min(room).max(min))
}

impl RustyfishApp {
    pub fn new(ctx: &egui::Context, events: Receiver<Event>, commands: CommandSender) -> Self {
        let theme = UiTheme::default();
        style::install(ctx, &theme);
        Self { events, commands, vm: ViewModel::default(), theme, color_scheme: ColorScheme::default(), theme_colors: ThemeColors::default(), fitted: false, widget: WidgetWindow::default() }
    }

    /// At 150–200 % display scale the initial size may exceed the screen: shrink and recenter.
    fn fit_to_monitor(&mut self, ctx: &egui::Context) {
        if self.fitted {
            return;
        }
        let (monitor, inner) = ctx.input(|i| (i.viewport().monitor_size, i.viewport().inner_rect));
        let (Some(monitor), Some(inner)) = (monitor, inner) else {
            return;
        };
        self.fitted = true;
        let g = &self.theme.geometry;
        let min = egui::vec2(g.window_min_width, g.window_min_height);
        if let Some(size) = fit_window(inner.size(), monitor, min) {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            let pos = ((monitor - size) / 2.0).max(egui::Vec2::ZERO);
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos.to_pos2()));
        }
    }

    fn send_all(&self, out: Vec<Command>) {
        for cmd in out {
            self.commands.send(cmd);
        }
    }

    /// Rebuilds the theme only when the color scheme or the user's color overrides change.
    fn sync_theme(&mut self, ctx: &egui::Context) {
        let Some(ui) = self.vm.settings.as_ref().map(|s| &s.ui) else {
            return;
        };
        if ui.color_scheme != self.color_scheme || ui.theme_colors != self.theme_colors {
            self.color_scheme = ui.color_scheme;
            self.theme_colors = ui.theme_colors.clone();
            self.theme = UiTheme::new(self.color_scheme, &self.theme_colors);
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
        if let Some(cmd) = self.vm.take_notes_seen_by_recording() {
            self.commands.send(cmd);
        }
        self.sync_theme(ctx);
        self.fit_to_monitor(ctx);
        // The widget lives inside the main window's pass: keep that pass running while the
        // main window is minimized.
        if self.vm.settings.as_ref().is_some_and(|s| s.ui.widget.enabled) {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut out = Vec::new();
        let ctx = ui.ctx().clone();
        let theme = &self.theme;
        let lang = Lang::from_code(self.vm.settings.as_ref().map_or("", |s| s.ui.language.as_str()));
        let s = lang.strings();
        let vm = &mut self.vm;

        if ctx.input(|i| i.viewport().minimized == Some(true)) {
            floating_widget::show(&ctx, vm, theme, s, &mut self.widget, &mut out);
            self.send_all(out);
            return;
        }

        egui::Panel::top("header").resizable(false).show_separator_line(false).frame(frame::panel_halves(theme, false, true)).show(ui, |ui| {
            header::show(ui, vm, theme, s);
        });
        egui::Panel::top("action_bar").resizable(false).show_separator_line(false).frame(frame::panel_halves(theme, true, true)).show(ui, |ui| {
            action_bar::show(ui, vm, theme, s, &mut out);
        });
        egui::Panel::bottom("bottom_bar").resizable(false).show_separator_line(false).frame(frame::panel_halves(theme, true, false)).show(ui, |ui| {
            bottom_bar::show(ui, vm, theme, s, &mut out);
        });
        egui::CentralPanel::default().frame(frame::panel_halves(theme, true, true)).show(ui, |ui| {
            transcript::show(ui, vm, theme, s, &mut out);
        });

        settings_window::show(&ctx, vm, theme, s, &mut out);
        floating_widget::show(&ctx, vm, theme, s, &mut self.widget, &mut out);

        self.send_all(out);
        // Keep metrics, the timer and notices fresh.
        ui.ctx().request_repaint_after(Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_shrinks_to_the_monitor_but_not_below_minimum() {
        let min = egui::vec2(720.0, 520.0);
        // 1920×1080 at 100 %: fits.
        assert_eq!(fit_window(egui::vec2(940.0, 760.0), egui::vec2(1920.0, 1080.0), min), None);
        // 1920×1080 at 200 % = 960×540 logical: height shrinks, but not below the minimum.
        assert_eq!(fit_window(egui::vec2(940.0, 760.0), egui::vec2(960.0, 540.0), min), Some(egui::vec2(864.0, 520.0)));
        // 1366×768 at 125 % = 1093×614 logical.
        assert_eq!(fit_window(egui::vec2(940.0, 760.0), egui::vec2(1093.0, 614.0), min).map(|v| v.y.round()), Some(553.0));
    }
}
