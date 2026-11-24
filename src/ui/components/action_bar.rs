//! Action bar: Record/Stop, level meter with timer, expected speech language.

use std::time::Instant;

use eframe::egui;

use crate::core::events::Command;
use crate::ui::components::settings_window;
use crate::ui::components::transcript::status_line;
use crate::ui::i18n::{quick_languages, Strings};
use crate::ui::theme::UiTheme;
use crate::ui::view_model::ViewModel;
use crate::ui::widgets::button::{Button, Kind, Size};
use crate::ui::widgets::icon_button::IconButton;
use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::{level_meter, select};

pub fn show(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, s: &Strings, out: &mut Vec<Command>) {
    ui.horizontal(|ui| {
        let start = Button::new(Kind::Primary, s.record_start).icon(Icon::Mic).size(Size::Primary);
        let stop = Button::new(Kind::Danger, s.record_stop).icon(Icon::Stop).size(Size::Primary);
        let width = start.measure(ui, theme).max(stop.measure(ui, theme));
        let (_, status) = status_line(&vm.status(), s);
        let mic = settings_window::device_label(&vm.active_device, &s.settings_window);
        let hint = format!("{status}\n{}: {mic}", s.microphone);
        if vm.recording() {
            if stop.min_width(width).show(ui, theme).on_hover_text(hint).clicked() {
                out.push(Command::Stop);
            }
        } else if start.min_width(width).enabled(vm.can_record()).show(ui, theme).on_hover_text(hint).clicked() {
            out.push(Command::Start);
        }

        let elapsed = vm.elapsed_secs(Instant::now());
        // The meter gives up width first when the window is narrow.
        let g = &theme.geometry;
        let spare = ui.available_width() - g.select_compact_width - ui.spacing().item_spacing.x * 2.0;
        let width = spare.min(g.meter_width).max(g.meter_min_width);
        level_meter::show(ui, theme, &vm.levels, elapsed, vm.recording(), width);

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
