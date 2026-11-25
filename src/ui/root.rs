//! The window: the onboarding screen on first launch, then the main screen in the same window.

use std::sync::mpsc::Receiver;

use eframe::egui;

use crate::core::bus::CommandSender;
use crate::core::events::Event;
use crate::core::onboarding::OnboardingSender;
use crate::core::types::ThemeColors;

use super::app::RustyfishApp;
use super::onboarding::{self, view_model::OnboardingVm};
use super::theme::{style, UiTheme};

/// Text and controls of the first-launch screen are this much larger.
const ONBOARDING_SCALE: f32 = 1.3;
/// Size of the first-launch window, logical points, when the screen has room.
const ONBOARDING_SIZE: [f32; 2] = [1120.0, 900.0];

struct Onboarding {
    events: Receiver<Event>,
    commands: CommandSender,
    onboarding: OnboardingSender,
    vm: OnboardingVm,
    theme: UiTheme,
    sized: bool,
}

enum Screen {
    Onboarding(Box<Onboarding>),
    Main(Box<RustyfishApp>),
    Switching,
}

pub struct RootApp {
    screen: Screen,
}

impl RootApp {
    pub fn main(ctx: &egui::Context, events: Receiver<Event>, commands: CommandSender) -> Self {
        Self { screen: Screen::Main(Box::new(RustyfishApp::new(ctx, events, commands))) }
    }

    pub fn onboarding(ctx: &egui::Context, events: Receiver<Event>, commands: CommandSender, onboarding: OnboardingSender) -> Self {
        let theme = UiTheme::new(&ThemeColors::default()).scaled(ONBOARDING_SCALE);
        style::install(ctx, &theme);
        let o = Onboarding { events, commands, onboarding, vm: OnboardingVm::default(), theme, sized: false };
        Self { screen: Screen::Onboarding(Box::new(o)) }
    }

    /// Start was pressed: the main screen takes over the event stream.
    fn switch_to_main(&mut self, ctx: &egui::Context) {
        if let Screen::Onboarding(o) = std::mem::replace(&mut self.screen, Screen::Switching) {
            let (size, _) = super::window_sizes();
            resize(ctx, egui::vec2(size[0], size[1]));
            self.screen = Screen::Main(Box::new(RustyfishApp::new(ctx, o.events, o.commands)));
        }
    }
}

/// Resizes the window and centers it on the monitor.
fn resize(ctx: &egui::Context, size: egui::Vec2) {
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
    if let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) {
        let pos = ((monitor - size) / 2.0).max(egui::Vec2::ZERO);
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos.to_pos2()));
    }
}

impl eframe::App for RootApp {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        match &mut self.screen {
            Screen::Main(app) => app.logic(ctx, frame),
            Screen::Onboarding(o) => {
                if !o.sized {
                    if let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) {
                        o.sized = true;
                        resize(ctx, egui::vec2(ONBOARDING_SIZE[0], ONBOARDING_SIZE[1]).min(monitor * 0.9));
                    }
                }
                while o.vm.finished.is_none() {
                    let Ok(ev) = o.events.try_recv() else { break };
                    o.vm.apply(ev);
                }
                if o.vm.finished.is_some() {
                    self.switch_to_main(ctx);
                    ctx.request_repaint();
                }
            }
            Screen::Switching => {}
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        match &mut self.screen {
            Screen::Main(app) => app.ui(ui, frame),
            Screen::Onboarding(o) => {
                let mut out = Vec::new();
                onboarding::show(ui, &mut o.vm, &o.theme, &mut out);
                for cmd in out {
                    o.onboarding.send(cmd);
                }
            }
            Screen::Switching => {}
        }
    }
}
