//! First-launch screen (Art. 6): shows `OnboardingState`, sends `OnboardingCommand`s.

mod steps;
pub mod view_model;

use eframe::egui::{self, RichText, Sense, Stroke, StrokeKind};

use crate::core::onboarding::{DownloadPhase, OnboardingCommand, OnboardingStep};
use crate::ui::components::download_indicator::{self, DownloadProgress};
use crate::ui::i18n::{fill, Lang};
use crate::ui::theme::UiTheme;
use crate::ui::widgets::button::{Button, Kind, Size};
use crate::ui::widgets::state::corner;
use crate::ui::widgets::status_badge::{self, Tone};
use crate::ui::widgets::{frame, mark};

use view_model::OnboardingVm;

/// Width of the step content.
const CONTENT_WIDTH: f32 = 640.0;

pub fn show(ui: &mut egui::Ui, vm: &mut OnboardingVm, theme: &UiTheme, out: &mut Vec<OnboardingCommand>) {
    let Some(state) = vm.state.clone() else {
        return;
    };
    let s = Lang::from_code(&state.language).strings();
    let o = s.onboarding;
    let (sp, g, t, p) = (&theme.spacing, &theme.geometry, &theme.typography, &theme.palette);

    egui::Panel::top("onboarding_header").resizable(false).show_separator_line(false).frame(frame::panel_halves(theme, false, true)).show(ui, |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(g.control_default, g.control_default), Sense::hover());
            ui.painter().rect(rect, corner(g.radius_control), p.accent_soft, Stroke::new(g.stroke, p.accent), StrokeKind::Inside);
            mark::paint(ui, rect.shrink(g.stroke * 2.0), p);
            ui.add_space(sp.xs);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new(s.app_name).size(t.heading).color(p.text));
                let n = OnboardingStep::ALL.len().to_string();
                let i = (state.step.index() + 1).to_string();
                let current = o.steps[state.step.index()];
                ui.label(RichText::new(format!("{} · {current}", fill(o.step_of, &[&i, &n]))).size(t.caption).color(p.muted));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (k, name) in o.steps.iter().enumerate().rev() {
                    let color = if k == state.step.index() { p.accent } else if k < state.step.index() { p.text } else { p.faint };
                    ui.label(RichText::new(*name).size(t.caption).color(color));
                }
            });
        });
    });

    egui::Panel::bottom("onboarding_footer").resizable(false).show_separator_line(false).frame(frame::panel_halves(theme, true, false)).show(ui, |ui| {
        download_line(ui, theme, &state.download, vm.progress.as_ref(), s, out);
        ui.horizontal(|ui| {
            if state.step != OnboardingStep::Language && Button::new(Kind::Ghost, o.back).show(ui, theme).clicked() {
                out.push(OnboardingCommand::Back);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if state.step == OnboardingStep::Done {
                    if Button::new(Kind::Primary, o.start).size(Size::Primary).show(ui, theme).clicked() {
                        out.push(OnboardingCommand::Finish);
                    }
                } else if Button::new(Kind::Primary, o.next).size(Size::Primary).show(ui, theme).clicked() {
                    out.push(OnboardingCommand::Next);
                }
            });
        });
    });

    egui::CentralPanel::default().frame(frame::panel_halves(theme, true, true)).show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let width = ui.available_width().min(CONTENT_WIDTH);
            let side = ((ui.available_width() - width) / 2.0).max(0.0);
            ui.horizontal(|ui| {
                ui.add_space(side);
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.add_space(sp.lg);
                    steps::show(ui, vm, &state, theme, s, width, out);
                    ui.add_space(sp.lg);
                });
            });
        });
    });
}

/// Download state above the navigation: indicator, failure with Retry, or done.
fn download_line(
    ui: &mut egui::Ui,
    theme: &UiTheme,
    phase: &DownloadPhase,
    progress: Option<&DownloadProgress>,
    s: &crate::ui::i18n::Strings,
    out: &mut Vec<OnboardingCommand>,
) {
    let o = s.onboarding;
    match phase {
        DownloadPhase::NotStarted => return,
        DownloadPhase::Running => {
            let fallback = DownloadProgress::default();
            let width = ui.available_width();
            if download_indicator::show(ui, theme, s, o.download_running, progress.unwrap_or(&fallback), width) {
                out.push(OnboardingCommand::CancelDownload);
            }
        }
        DownloadPhase::Failed(e) => {
            ui.horizontal(|ui| {
                status_badge::chip(ui, theme, Tone::Error, o.download_failed).on_hover_text(s.error(e));
                ui.label(RichText::new(s.error(e)).size(theme.typography.caption).color(theme.palette.muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if Button::new(Kind::Secondary, o.retry).size(Size::Small).show(ui, theme).clicked() {
                        out.push(OnboardingCommand::Download);
                    }
                });
            });
        }
        DownloadPhase::Finished => {
            status_badge::chip(ui, theme, Tone::Done, o.download_done);
        }
    }
    ui.add_space(theme.spacing.sm);
}
