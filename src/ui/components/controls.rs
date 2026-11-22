//! Record/Stop, level meter, session status, Copy, Clear and the behavior toggles.

use eframe::egui;

use crate::core::events::Command;
use crate::ui::theme::UiTheme;
use crate::ui::view_model::{SessionState, ViewModel};
use crate::ui::widgets::button::{Button, Kind, Size};
use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::status_badge::{self, Tone};
use crate::ui::widgets::{level_meter, toggle};

pub fn show(ui: &mut egui::Ui, vm: &ViewModel, theme: &UiTheme, out: &mut Vec<Command>) {
    ui.horizontal(|ui| {
        if vm.recording() {
            if Button::new(Kind::Danger, "Stop").icon(Icon::Stop).size(Size::Primary).show(ui, theme).clicked() {
                out.push(Command::Stop);
            }
        } else if Button::new(Kind::Primary, "Record")
            .icon(Icon::Mic)
            .size(Size::Primary)
            .enabled(vm.models_ready() && !vm.busy())
            .show(ui, theme)
            .clicked()
        {
            out.push(Command::Start);
        }
        // Level and timer data arrive with Event::AudioLevel (amber plan step 3).
        level_meter::show(ui, theme, &[], 0.0, vm.recording(), theme.geometry.meter_width);

        let (tone, label) = match &vm.session {
            SessionState::Recording(_) if vm.speech => (Tone::Recording, "speech"),
            SessionState::Recording(_) => (Tone::Recording, "listening"),
            SessionState::Finishing => (Tone::Busy, "finishing"),
            SessionState::Idle if !vm.models_ready() => (Tone::Idle, "models not ready"),
            SessionState::Idle if !vm.transcript.is_empty() => (Tone::Done, "text ready"),
            SessionState::Idle => (Tone::Ready, "ready"),
        };
        let device = match &vm.session {
            SessionState::Recording(info) => format!("{} @ {} Hz", info.device_name, info.sample_rate),
            _ => String::new(),
        };
        let badge = status_badge::show(ui, theme, tone, label);
        if !device.is_empty() {
            badge.on_hover_text(device);
        }
    });

    ui.horizontal(|ui| {
        if Button::new(Kind::Secondary, "Copy")
            .icon(Icon::Copy)
            .enabled(!vm.transcript.is_empty())
            .show(ui, theme)
            .clicked()
        {
            out.push(Command::CopyTranscript);
        }
        if Button::new(Kind::Ghost, "Clear").icon(Icon::Trash).enabled(!vm.busy()).show(ui, theme).clicked() {
            out.push(Command::Clear);
        }
        ui.add_space(theme.spacing.lg);
        if let Some(s) = &vm.settings {
            let mut auto = s.clipboard.auto_copy;
            if toggle::show(ui, theme, &mut auto, "Auto-copy", true)
                .on_hover_text("After Stop, copy the whole transcript to the clipboard.")
                .changed()
            {
                out.extend(vm.change_settings(|s| s.clipboard.auto_copy = auto));
            }
            let mut clear = s.ui.clear_on_start;
            if toggle::show(ui, theme, &mut clear, "Clear on start", true)
                .on_hover_text("Clear the transcript when a new recording starts.")
                .changed()
            {
                out.extend(vm.change_settings(|s| s.ui.clear_on_start = clear));
            }
        }
    });
}
