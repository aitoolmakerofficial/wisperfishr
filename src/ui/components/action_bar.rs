//! Action bar: Record/Stop, level meter with timer, expected speech language.

use std::time::Instant;

use eframe::egui;

use crate::core::events::Command;
use crate::ui::components::settings_window;
use crate::ui::components::transcript::status_line;
use crate::ui::i18n::{quick_languages, Strings};
use crate::ui::theme::UiTheme;
use crate::ui::view_model::ViewModel;
use crate::ui::widgets::button::{Kind, Size};
use crate::ui::widgets::icon_button::IconButton;
use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::{level_meter, select};

pub fn show(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, s: &Strings, out: &mut Vec<Command>) {
    ui.horizontal(|ui| {
        let (_, status) = status_line(&vm.status(), s);
        let mic = settings_window::device_label(&vm.active_device, &s.settings_window);
        let (icon, label, kind) = if vm.recording() {
            (Icon::Stop, s.record_stop, Kind::Danger)
        } else {
            (Icon::Mic, s.record_start, Kind::Primary)
        };
        let hint = format!("{label}\n{status}\n{}: {mic}", s.microphone);
        if IconButton::new(icon, hint)
            .kind(kind)
            .size(Size::Primary)
            .enabled(vm.recording() || vm.can_record())
            .show(ui, theme)
            .clicked()
        {
            out.push(if vm.recording() { Command::Stop } else { Command::Start });
        }

        let elapsed = vm.elapsed_secs(Instant::now());
        // The meter gives up width first when the window is narrow.
        let g = &theme.geometry;
        let show_llm = vm.settings.as_ref().is_some_and(|settings| settings.llm.show_button);
        let llm_width = if show_llm { g.control_primary + ui.spacing().item_spacing.x } else { 0.0 };
        let spare = ui.available_width() - g.select_compact_width - g.control_small - llm_width - ui.spacing().item_spacing.x * 3.0;
        let width = spare.min(g.meter_width).max(g.meter_min_width);
        level_meter::show(ui, theme, &vm.levels, elapsed, vm.recording(), width);

        if show_llm {
            let llm_enabled = vm.settings.as_ref().is_some_and(|settings| settings.llm.enabled);
            let label = if llm_enabled { s.llm_disable } else { s.llm_enable };
            let kind = if llm_enabled { Kind::Primary } else { Kind::Secondary };
            if IconButton::new(Icon::Sparkle, label).kind(kind).size(Size::Primary).show(ui, theme).clicked() {
                out.extend(vm.change_settings(|settings| settings.llm.enabled = !llm_enabled));
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let Some(settings) = &vm.settings else {
                return;
            };
            // Only the selected languages (and the current one), decision of the operator.
            let options: Vec<(String, String)> = quick_languages(&settings.selected_languages, &settings.expected_language)
                .into_iter()
                .map(|(code, name)| {
                    let label = format!("{name} ({code})");
                    (code, label)
                })
                .collect();
            let mut lang = settings.expected_language.clone();
            let shown = lang.to_uppercase();
            let width = theme.geometry.select_compact_width;
            if select::show(ui, theme, "speech_language", &mut lang, &options, &shown, width)
                .on_hover_text(s.speech_language)
                .changed()
            {
                out.extend(vm.change_settings(|st| st.expected_language = lang));
            }

            // Widget on/off; a double click also brings the widget back to this window.
            let on = settings.ui.widget.enabled;
            let label = format!("{}
{}", if on { s.widget_hide } else { s.widget_show }, s.widget_reset_hint);
            let kind = if on { Kind::Secondary } else { Kind::Ghost };
            let r = IconButton::new(Icon::Widget, label).kind(kind).show(ui, theme);
            if r.double_clicked() {
                // The first click of the pair already toggled; end up shown and sent home.
                out.extend(vm.change_settings(|st| st.ui.widget.enabled = true));
                vm.widget_reset = true;
            } else if r.clicked() {
                out.extend(vm.change_settings(|st| st.ui.widget.enabled = !on));
            }
        });
    });
}
