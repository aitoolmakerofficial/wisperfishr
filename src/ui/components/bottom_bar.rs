//! Bottom bar: Copy, Clear, short notices and metrics; footer with the local engine, the
//! hotkey and the version.

use std::time::Instant;

use eframe::egui::{self, RichText, Sense};

use crate::core::events::Command;
use crate::ui::i18n::Strings;
use crate::ui::theme::UiTheme;
use crate::ui::view_model::{ModelState, Notice, ViewModel};
use crate::ui::widgets::button::{Button, Kind};
use crate::ui::widgets::empty_state::{format_hotkey, kbd};
use crate::ui::widgets::icons::{self, Icon};
use crate::ui::widgets::metric_row::{self, format_mib, format_percent, format_rtf};
use crate::ui::widgets::status_badge::{self, Tone};

pub fn show(ui: &mut egui::Ui, vm: &ViewModel, theme: &UiTheme, s: &Strings, out: &mut Vec<Command>) {
    let has_text = !vm.transcript.is_empty();
    ui.horizontal(|ui| {
        if Button::new(Kind::Secondary, s.copy).icon(Icon::Copy).enabled(has_text).show(ui, theme).clicked() {
            out.push(Command::CopyTranscript);
        }
        if Button::new(Kind::Ghost, s.clear)
            .icon(Icon::Trash)
            .enabled(has_text && !vm.busy())
            .show(ui, theme)
            .clicked()
        {
            out.push(Command::Clear);
        }
        if let Some(notice) = vm.notice(Instant::now()) {
            let text = match notice {
                Notice::Copied => s.copied,
                Notice::DownloadComplete => s.download_complete,
            };
            status_badge::show(ui, theme, Tone::Done, text);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let m = &vm.metrics;
            metric_row::show(
                ui,
                theme,
                &[
                    format!("{} {}", s.metric_cpu, format_percent(m.process_cpu)),
                    format!("{} {}", s.metric_ram, format_mib(m.process_mem_mib)),
                    format!("{} {}", s.metric_rtf, format_rtf(vm.rtf_total())),
                ],
            )
            .on_hover_text(s.metrics_hint);
        });
    });

    ui.separator();
    ui.horizontal(|ui| {
        let (g, p, t) = (&theme.geometry, &theme.palette, &theme.typography);
        // Right part first, so the engine name is cut to the space that is left, never over it.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(format!("v{}", crate::core::version::VERSION)).size(t.caption).color(p.faint));
            let binding = vm.settings.as_ref().map(|st| st.hotkey.binding.trim()).unwrap_or_default();
            if binding.is_empty() {
                ui.label(RichText::new(s.footer_hotkey_off).size(t.caption).color(p.faint));
            } else {
                kbd(ui, theme, &format_hotkey(binding));
                ui.label(RichText::new(s.footer_hotkey).size(t.caption).color(p.muted));
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(g.icon, g.icon), Sense::hover());
                icons::paint(ui.painter(), rect, Icon::Shield, p.success, g.icon_stroke);
                let engine = match &vm.model {
                    ModelState::Ready { engine, .. } => format!("{} · {engine}", s.footer_local),
                    _ => s.footer_local.to_owned(),
                };
                let full = engine.clone();
                ui.add(egui::Label::new(RichText::new(engine).size(t.caption).color(p.muted)).truncate())
                    .on_hover_text(full);
            });
        });
    });
}
