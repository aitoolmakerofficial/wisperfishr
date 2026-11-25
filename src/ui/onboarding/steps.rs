//! Content of each onboarding step.

use std::path::PathBuf;

use eframe::egui::{self, RichText, Sense, Stroke, StrokeKind};

use crate::core::catalog;
use crate::core::onboarding::{
    DownloadPhase, ModelsChoice, OnboardingCommand, OnboardingState, OnboardingStep, MODELS_SUBFOLDER,
};
use crate::core::types::Settings;
use crate::ui::i18n::{fill, Strings, UI_LANGUAGES};
use crate::ui::theme::UiTheme;
use crate::ui::widgets::button::{Button, Kind, Size};
use crate::ui::widgets::empty_state::{format_hotkey, kbd};
use crate::ui::widgets::icon_button::IconButton;
use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::state::corner;
use crate::ui::widgets::status_badge::{self, Tone};
use crate::ui::widgets::{choice_chip, level_meter, select, text_input};

use super::view_model::OnboardingVm;

pub(super) fn show(
    ui: &mut egui::Ui,
    vm: &mut OnboardingVm,
    state: &OnboardingState,
    theme: &UiTheme,
    s: &Strings,
    width: f32,
    out: &mut Vec<OnboardingCommand>,
) {
    match state.step {
        OnboardingStep::Language => language(ui, state, theme, s, out),
        OnboardingStep::Models => models(ui, vm, state, theme, s, width, out),
        OnboardingStep::HowTo => how_to(ui, theme, s),
        OnboardingStep::Microphone => microphone(ui, vm, state, theme, s, width, out),
        OnboardingStep::Done => done(ui, state, theme, s),
    }
}

fn heading(ui: &mut egui::Ui, theme: &UiTheme, title: &str, body: &str) {
    let (t, p) = (&theme.typography, &theme.palette);
    ui.label(RichText::new(title).size(t.heading * 1.25).color(p.text).strong());
    ui.add_space(theme.spacing.sm);
    ui.label(RichText::new(body).size(t.body).color(p.muted));
    ui.add_space(theme.spacing.lg);
}

fn text(ui: &mut egui::Ui, theme: &UiTheme, text: &str) {
    ui.label(RichText::new(text).size(theme.typography.body).color(theme.palette.text));
}

fn note(ui: &mut egui::Ui, theme: &UiTheme, text: &str) {
    ui.label(RichText::new(text).size(theme.typography.caption).color(theme.palette.muted));
}

fn language(ui: &mut egui::Ui, state: &OnboardingState, theme: &UiTheme, s: &Strings, out: &mut Vec<OnboardingCommand>) {
    let o = s.onboarding;
    heading(ui, theme, o.language_title, o.language_body);
    let width = theme.geometry.select_width;
    for (code, name) in UI_LANGUAGES {
        let mut selected = state.language == *code;
        if choice_chip::show(ui, theme, &mut selected, name, width).clicked() && state.language != *code {
            out.push(OnboardingCommand::SetLanguage((*code).to_owned()));
        }
        ui.add_space(theme.spacing.xs);
    }
    ui.add_space(theme.spacing.lg);
    note(ui, theme, o.speech_note);
}

fn models(
    ui: &mut egui::Ui,
    vm: &mut OnboardingVm,
    state: &OnboardingState,
    theme: &UiTheme,
    s: &Strings,
    width: f32,
    out: &mut Vec<OnboardingCommand>,
) {
    let (o, sp) = (s.onboarding, &theme.spacing);
    heading(ui, theme, o.models_title, o.models_body);

    let cards = [
        (ModelsChoice::Download, o.choice_download, o.choice_download_desc),
        (ModelsChoice::HaveModels, o.choice_have, o.choice_have_desc),
        (ModelsChoice::Manual, o.choice_manual, o.choice_manual_desc),
    ];
    let card_width = (width - sp.md * 2.0) / 3.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = sp.md;
        for (choice, title, desc) in cards {
            ui.vertical(|ui| {
                ui.set_width(card_width);
                let mut selected = state.choice == choice;
                if choice_chip::show(ui, theme, &mut selected, title, card_width).clicked() && state.choice != choice {
                    out.push(OnboardingCommand::ChooseModels(choice));
                }
                ui.add_space(sp.xs);
                note(ui, theme, desc);
            });
        }
    });
    ui.add_space(sp.lg);

    let parakeet = catalog::default_model();
    match state.choice {
        ModelsChoice::Download => {
            let mb = |b: u64| (b / 1_000_000).to_string();
            text(ui, theme, &fill(o.download_what, &[&mb(OnboardingState::download_bytes())]));
            ui.add_space(sp.xs);
            note(ui, theme, &fill(o.download_space, &[&mb(OnboardingState::installed_bytes()), &mb(OnboardingState::peak_bytes())]));
            if let Some(card) = &parakeet.card {
                ui.hyperlink_to(o.download_release, card.release_url).on_hover_text(card.release_url);
                ui.hyperlink_to(o.download_original, card.original_url).on_hover_text(card.original_url);
            }
            note(ui, theme, s.download_network_note);
            ui.add_space(sp.md);
            folder(ui, vm, state, theme, s, width, out);
            ui.add_space(sp.md);
            let can = state.folder.writable && !state.low_space();
            if state.download == DownloadPhase::NotStarted
                && Button::new(Kind::Primary, s.download).icon(Icon::Check).enabled(can).show(ui, theme).clicked()
            {
                out.push(OnboardingCommand::Download);
            }
        }
        ModelsChoice::HaveModels => {
            text(ui, theme, o.have_body);
            ui.add_space(sp.md);
            folder(ui, vm, state, theme, s, width, out);
            ui.add_space(sp.md);
            installed_marks(ui, state, theme, s, out);
        }
        ModelsChoice::Manual => {
            text(ui, theme, o.manual_body);
            ui.add_space(sp.sm);
            if let Some(a) = &parakeet.archive {
                ui.hyperlink_to(parakeet.name, a.url).on_hover_text(a.url);
            }
            for f in parakeet.files {
                mono(ui, theme, &format!("{}/{f}", parakeet.rel_dir));
            }
            ui.add_space(sp.xs);
            ui.hyperlink_to(catalog::VAD_NAME, catalog::VAD_URL).on_hover_text(catalog::VAD_URL);
            mono(ui, theme, catalog::VAD_REL_PATH);
            ui.add_space(sp.md);
            folder(ui, vm, state, theme, s, width, out);
            ui.add_space(sp.md);
            installed_marks(ui, state, theme, s, out);
        }
    }
}

fn mono(ui: &mut egui::Ui, theme: &UiTheme, text: &str) {
    ui.label(RichText::new(text).size(theme.typography.caption).color(theme.palette.muted).monospace());
}

/// Models folder field with its checks; committed when the field loses focus.
fn folder(
    ui: &mut egui::Ui,
    vm: &mut OnboardingVm,
    state: &OnboardingState,
    theme: &UiTheme,
    s: &Strings,
    width: f32,
    out: &mut Vec<OnboardingCommand>,
) {
    let o = s.onboarding;
    let busy = state.download == DownloadPhase::Running;
    note(ui, theme, o.folder_label);
    let r = ui.add_enabled_ui(!busy, |ui| text_input::show(ui, theme, &mut vm.root_edit, "", width)).inner;
    if r.lost_focus() {
        let root = PathBuf::from(vm.root_edit.trim());
        if root != state.root && !root.as_os_str().is_empty() {
            out.push(OnboardingCommand::SetModelsRoot(root));
        }
    }
    let f = &state.folder;
    if !f.exists {
        note(ui, theme, o.folder_new);
    }
    if f.foreign {
        ui.horizontal_wrapped(|ui| {
            status_badge::chip(ui, theme, Tone::Busy, o.folder_foreign);
            let label = fill(o.folder_subfolder, &[MODELS_SUBFOLDER]);
            if Button::new(Kind::Secondary, label).size(Size::Small).enabled(!busy).show(ui, theme).clicked() {
                out.push(OnboardingCommand::UseSubfolder);
            }
        });
    }
    if !f.writable {
        status_badge::chip(ui, theme, Tone::Error, o.folder_not_writable);
    }
    if state.choice == ModelsChoice::Download && state.low_space() {
        let need = (OnboardingState::peak_bytes() / 1_000_000).to_string();
        let free = (f.free_bytes.unwrap_or(0) / 1_000_000).to_string();
        status_badge::chip(ui, theme, Tone::Error, &fill(o.folder_low_space, &[&need, &free]));
    }
}

fn installed_marks(ui: &mut egui::Ui, state: &OnboardingState, theme: &UiTheme, s: &Strings, out: &mut Vec<OnboardingCommand>) {
    let o = s.onboarding;
    let rows = catalog::MODELS.iter().map(|m| (m.id, m.name)).chain(std::iter::once((catalog::VAD_ID, catalog::VAD_NAME)));
    ui.horizontal_wrapped(|ui| {
        for (id, name) in rows {
            let ok = state.installed(id);
            let (tone, mark) = if ok { (Tone::Done, o.mark_installed) } else { (Tone::Error, o.mark_missing) };
            status_badge::chip(ui, theme, tone, &format!("{name}: {mark}"));
        }
    });
    ui.add_space(theme.spacing.sm);
    if Button::new(Kind::Secondary, o.recheck).icon(Icon::Refresh).size(Size::Small).show(ui, theme).clicked() {
        out.push(OnboardingCommand::Recheck);
    }
}

fn how_to(ui: &mut egui::Ui, theme: &UiTheme, s: &Strings) {
    let (o, sp) = (s.onboarding, &theme.spacing);
    heading(ui, theme, o.howto_title, o.howto_body);
    text(ui, theme, o.howto_hotkey);
    ui.add_space(sp.xs);
    kbd(ui, theme, &format_hotkey(&Settings::default().hotkey.binding));
    ui.add_space(sp.lg);
    text(ui, theme, o.howto_defaults);
    ui.add_space(sp.lg);
    ui.horizontal(|ui| {
        text(ui, theme, o.howto_widget);
        IconButton::new(Icon::Widget, s.widget_show).kind(Kind::Ghost).show(ui, theme);
    });
    ui.add_space(sp.md);
    ui.horizontal(|ui| {
        text(ui, theme, o.howto_settings);
        IconButton::new(Icon::Gear, s.settings).show(ui, theme);
    });
}

fn microphone(
    ui: &mut egui::Ui,
    vm: &OnboardingVm,
    state: &OnboardingState,
    theme: &UiTheme,
    s: &Strings,
    width: f32,
    out: &mut Vec<OnboardingCommand>,
) {
    let (o, sp, g, p) = (s.onboarding, &theme.spacing, &theme.geometry, &theme.palette);
    heading(ui, theme, o.mic_title, o.mic_body);
    note(ui, theme, s.microphone);
    let default = s.settings_window.system_default;
    let mut options = vec![(String::new(), default.to_owned())];
    options.extend(state.devices.iter().map(|d| (d.clone(), d.clone())));
    let mut device = state.device.clone();
    let shown = if device.is_empty() { default.to_owned() } else { device.clone() };
    if select::show(ui, theme, "onboarding_mic", &mut device, &options, &shown, g.select_width).changed() {
        out.push(OnboardingCommand::SelectDevice(device));
    }
    ui.add_space(sp.md);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width.min(g.meter_width * 1.5), g.control_primary), Sense::hover());
    ui.painter().rect(rect, corner(g.radius_control), p.desktop, Stroke::new(g.stroke, p.border), StrokeKind::Inside);
    level_meter::paint_bars(ui.painter(), theme, rect.shrink(sp.md), &vm.levels, true);
    if let Some(e) = &state.mic_error {
        ui.add_space(sp.sm);
        status_badge::chip(ui, theme, Tone::Error, &s.error(e));
    }
}

fn done(ui: &mut egui::Ui, state: &OnboardingState, theme: &UiTheme, s: &Strings) {
    let (o, sp) = (s.onboarding, &theme.spacing);
    heading(ui, theme, o.done_title, o.done_body);
    let language = UI_LANGUAGES.iter().find(|(c, _)| *c == state.language).map_or(state.language.as_str(), |(_, n)| *n);
    let ready = state.installed(catalog::default_model().id) && state.installed(catalog::VAD_ID);
    let (tone, models) = match (&state.download, ready) {
        (DownloadPhase::Running, _) => (Tone::Busy, o.done_models_downloading),
        (_, true) => (Tone::Done, o.done_models_ready),
        (DownloadPhase::Failed(_), false) => (Tone::Error, o.done_models_failed),
        (_, false) => (Tone::Error, o.done_models_missing),
    };
    let mic = if state.device.is_empty() { s.settings_window.system_default } else { state.device.as_str() };
    egui::Grid::new("onboarding_summary").num_columns(2).spacing([sp.lg, sp.md]).show(ui, |ui| {
        note(ui, theme, o.done_language);
        text(ui, theme, language);
        ui.end_row();
        note(ui, theme, o.done_models);
        ui.vertical(|ui| {
            text(ui, theme, &state.root.display().to_string());
            status_badge::chip(ui, theme, tone, models);
        });
        ui.end_row();
        note(ui, theme, o.done_mic);
        text(ui, theme, mic);
        ui.end_row();
        note(ui, theme, o.done_hotkey);
        kbd(ui, theme, &format_hotkey(&Settings::default().hotkey.binding));
        ui.end_row();
    });
}
