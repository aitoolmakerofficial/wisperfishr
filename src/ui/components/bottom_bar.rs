//! Bottom bar, one row: Copy, Clear and short notices on the left; the version and the metrics
//! on the right. No engine line or hotkey footer (decision of the operator); the hotkey is
//! shown in the empty state and in the settings.

use std::time::Instant;

use eframe::egui::{self, RichText};

use crate::core::events::Command;
use crate::ui::i18n::Strings;
use crate::ui::theme::UiTheme;
use crate::ui::view_model::{Notice, ViewModel};
use crate::ui::widgets::button::{Button, Kind};
use crate::ui::widgets::icons::Icon;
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
            let (p, t) = (&theme.palette, &theme.typography);
            ui.label(RichText::new(format!("v{}", crate::core::version::VERSION)).size(t.caption).color(p.faint));
        });
    });
}
