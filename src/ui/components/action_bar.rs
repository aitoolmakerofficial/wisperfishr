//! Action bar: Record/Stop, level meter with timer, expected speech language.

use std::time::Instant;

use eframe::egui;

use crate::core::events::Command;
use crate::ui::i18n::Strings;
use crate::ui::theme::UiTheme;
use crate::ui::view_model::ViewModel;
use crate::ui::widgets::button::{Button, Kind, Size};
use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::{level_meter, select};

/// Expected speech languages (endonyms need no translation).
const SPEECH_LANGUAGES: &[(&str, &str)] = &[
    ("en", "English"),
    ("de", "Deutsch"),
    ("es", "Español"),
    ("fr", "Français"),
    ("el", "Ελληνικά"),
    ("sk", "Slovenčina"),
    ("ru", "Русский"),
];

pub fn show(ui: &mut egui::Ui, vm: &ViewModel, theme: &UiTheme, s: &Strings, out: &mut Vec<Command>) {
    ui.horizontal(|ui| {
        let start = Button::new(Kind::Primary, s.record_start).icon(Icon::Mic).size(Size::Primary);
        let stop = Button::new(Kind::Danger, s.record_stop).icon(Icon::Stop).size(Size::Primary);
        let width = start.measure(ui, theme).max(stop.measure(ui, theme));
        if vm.recording() {
            if stop.min_width(width).show(ui, theme).clicked() {
                out.push(Command::Stop);
            }
        } else if start.min_width(width).enabled(vm.can_record()).show(ui, theme).clicked() {
            out.push(Command::Start);
        }

        let elapsed = vm.elapsed_secs(Instant::now());
        level_meter::show(ui, theme, &vm.levels, elapsed, vm.recording(), theme.geometry.meter_width);

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let Some(settings) = &vm.settings else {
                return;
            };
            let options: Vec<(String, String)> = SPEECH_LANGUAGES
                .iter()
                .map(|(code, name)| ((*code).to_owned(), format!("{name} ({code})")))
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
        });
    });
}
