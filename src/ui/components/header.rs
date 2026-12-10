//! Header: the mark, product name and tagline; model status chip and the settings gear.

use eframe::egui::{self, RichText, Sense, Stroke, StrokeKind};

use crate::ui::components::whats_new;
use crate::ui::i18n::Strings;
use crate::ui::theme::UiTheme;
use crate::ui::view_model::{ModelState, SettingsSection, ViewModel};
use crate::ui::widgets::button::Size;
use crate::ui::widgets::icon_button::IconButton;
use crate::ui::widgets::icons::{self, Icon};
use crate::ui::widgets::mark;
use crate::ui::widgets::state::corner;
use crate::ui::widgets::status_badge::{self, Tone};

pub fn show(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, s: &Strings) {
    let (sp, g, p, t) = (&theme.spacing, &theme.geometry, &theme.palette, &theme.typography);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(g.control_primary, g.control_primary), Sense::hover());
        ui.painter().rect(rect, corner(g.radius_control), p.accent_soft, Stroke::new(g.stroke, p.accent), StrokeKind::Inside);
        paint_mark(ui, rect, vm, theme);
        if !vm.unseen_notes().is_empty() && whats_new::badge(ui, rect, theme, s, "header_notes_badge").clicked() {
            vm.release_notes.open = true;
        }

        ui.add_space(sp.xs);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let text = ui.fonts_mut(|f| f.row_height(&egui::FontId::proportional(t.heading)) + f.row_height(&egui::FontId::proportional(t.caption)));
            ui.add_space(((g.control_primary - text) / 2.0).max(0.0));
            ui.label(RichText::new(s.app_name).size(t.heading).color(p.text));
            ui.label(RichText::new(s.tagline).size(t.caption).color(p.muted));
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if IconButton::new(Icon::Gear, s.settings).size(Size::Primary).icon_scale(1.5).show(ui, theme).clicked() {
                vm.settings_window = Some(SettingsSection::General);
            }
            let (tone, text, hint) = match &vm.model {
                ModelState::NotLoaded | ModelState::Loading | ModelState::Waking { .. } => {
                    (Tone::Busy, s.status_models_loading.to_owned(), None)
                }
                ModelState::Sleeping { engine } => (
                    Tone::Ready,
                    s.status_model_sleeping.to_owned(),
                    Some(format!("{}: {engine}", s.status_model_sleeping_hint)),
                ),
                ModelState::Failed { error, files_missing } => {
                    let label = if *files_missing { s.status_models_missing } else { s.status_models_failed };
                    (Tone::Error, label.to_owned(), Some(s.error(error)))
                }
                ModelState::Ready { engine, load_secs } => (
                    Tone::Done,
                    short_engine(engine).to_owned(),
                    Some(format!("{}: {engine} ({load_secs:.1} {})", s.status_model_ready, s.settings_window.seconds_short)),
                ),
            };
            let chip = status_badge::chip(ui, theme, tone, &text);
            if let Some(hint) = hint {
                chip.on_hover_text(hint);
            }
        });
    });
}

/// The app mark, or a sleep sign while the STT model is unloaded.
/// The WhisperFish R mark inside `frame`, or the sleep icon while the models are unloaded.
pub fn paint_mark(ui: &egui::Ui, frame: egui::Rect, vm: &ViewModel, theme: &UiTheme) {
    let (g, p) = (&theme.geometry, &theme.palette);
    if vm.models_sleeping() {
        let icon = egui::Rect::from_center_size(frame.center(), egui::vec2(g.icon * 1.5, g.icon * 1.5));
        icons::paint(ui.painter(), icon, Icon::Sleep, p.accent, g.icon_stroke);
    } else {
        mark::paint(ui, frame.shrink(g.stroke * 2.0), p);
    }
}

/// `parakeet-tdt-0.6b-v3 (int8, sherpa-onnx, CPU)` → `parakeet-tdt-0.6b-v3`.
fn short_engine(engine: &str) -> &str {
    engine.split_whitespace().next().unwrap_or(engine)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_name_is_shortened() {
        assert_eq!(short_engine("parakeet-tdt-0.6b-v3 (int8, sherpa-onnx, CPU)"), "parakeet-tdt-0.6b-v3");
        assert_eq!(short_engine("x"), "x");
        assert_eq!(short_engine(""), "");
    }
}
