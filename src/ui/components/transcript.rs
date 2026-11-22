//! Transcript block: title with the overall status, the read-only text (selectable) or an
//! empty state for the current phase, and a footer with counters and the recognition mode.

use eframe::egui::{self, RichText};

use crate::ui::components::settings_window;
use crate::ui::i18n::Strings;
use crate::ui::theme::UiTheme;
use crate::ui::view_model::{AppStatus, SettingsSection, ViewModel};
use crate::ui::widgets::empty_state::{format_hotkey, EmptyState};
use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::metric_row::{self, text_counts};
use crate::ui::widgets::status_badge::{self, Tone};
use crate::ui::widgets::frame;

/// Status line of the transcript header.
pub fn status_line(status: &AppStatus, s: &Strings) -> (Tone, String) {
    match status {
        AppStatus::ModelsLoading => (Tone::Busy, s.status_models_loading.to_owned()),
        AppStatus::Downloading(_) => (Tone::Busy, s.status_downloading.to_owned()),
        AppStatus::ModelsMissing(_) => (Tone::Error, s.status_models_missing.to_owned()),
        AppStatus::ModelsFailed(_) => (Tone::Error, s.status_models_failed.to_owned()),
        AppStatus::Ready => (Tone::Ready, s.status_ready.to_owned()),
        AppStatus::Recording => (Tone::Recording, s.status_recording.to_owned()),
        AppStatus::Finishing => (Tone::Busy, s.status_finishing.to_owned()),
        AppStatus::TextReady => (Tone::Done, s.status_text_ready.to_owned()),
        AppStatus::Error(e) => (Tone::Error, e.clone()),
    }
}

pub fn show(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, s: &Strings) {
    let status = vm.status();
    frame::section_header(ui, theme, s.transcript, |ui| {
        let (tone, text) = status_line(&status, s);
        let mic = settings_window::device_label(&vm.active_device, &s.settings_window);
        status_badge::show(ui, theme, tone, &text).on_hover_text(format!("{text}\n{}: {mic}", s.microphone));
    });

    frame::inset(theme).show(ui, |ui| {
        // The footer is laid out first, from the bottom; the text gets exactly what is left, so
        // the well never outgrows the panel whatever the footer's real height is.
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            frame::footer_row(ui, theme.geometry.control_small, |ui| {
                let (words, chars) = text_counts(&vm.transcript);
                metric_row::show(ui, theme, &[s.count(words, &s.words), s.count(chars, &s.chars)]);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(s.mode).size(theme.typography.caption).color(theme.palette.faint));
                });
            });
            ui.separator();
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                let content_height = ui.available_height().max(0.0);
                // Text and empty states scroll inside the well; they never grow the window.
                egui::ScrollArea::vertical()
                    .id_salt("transcript")
                    .max_height(content_height)
                    .min_scrolled_height(content_height)
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if vm.transcript.is_empty() {
                            if empty(ui, vm, theme, s, &status, content_height) {
                                vm.settings_window = Some(SettingsSection::Models);
                            }
                        } else {
                            let mut text = vm.transcript.as_str();
                            ui.add(
                                egui::TextEdit::multiline(&mut text)
                                    .frame(egui::Frame::NONE)
                                    .desired_width(f32::INFINITY),
                            );
                        }
                    });
            });
        });
    });
}

/// Empty state for the phase; returns `true` when "Settings → Models" was clicked.
fn empty(ui: &mut egui::Ui, vm: &ViewModel, theme: &UiTheme, s: &Strings, status: &AppStatus, height: f32) -> bool {
    let hotkey = vm.settings.as_ref().map(|st| format_hotkey(&st.hotkey.binding)).unwrap_or_default();
    let state = match status {
        AppStatus::ModelsLoading => EmptyState {
            icon: Icon::Chip,
            title: s.empty_loading_title,
            body: s.empty_loading_body,
            key_hint: None,
            action: None,
        },
        AppStatus::Downloading(line) => EmptyState {
            icon: Icon::Chip,
            title: s.empty_downloading_title,
            body: line,
            key_hint: None,
            action: None,
        },
        AppStatus::ModelsMissing(reason) => EmptyState {
            icon: Icon::Alert,
            title: s.empty_missing_title,
            body: reason,
            key_hint: None,
            action: Some(s.empty_missing_action),
        },
        AppStatus::ModelsFailed(reason) => EmptyState {
            icon: Icon::Alert,
            title: s.empty_failed_title,
            body: reason,
            key_hint: None,
            action: Some(s.empty_missing_action),
        },
        AppStatus::Recording => EmptyState {
            icon: Icon::Mic,
            title: s.empty_recording_title,
            body: s.empty_recording_body,
            key_hint: None,
            action: None,
        },
        AppStatus::Finishing => EmptyState {
            icon: Icon::Wave,
            title: s.empty_finishing_title,
            body: s.empty_finishing_body,
            key_hint: None,
            action: None,
        },
        AppStatus::Error(e) => EmptyState {
            icon: Icon::Alert,
            title: s.empty_error_title,
            body: e,
            key_hint: None,
            action: None,
        },
        AppStatus::Ready | AppStatus::TextReady => EmptyState {
            icon: Icon::Wave,
            title: s.empty_ready_title,
            body: s.empty_ready_body,
            key_hint: Some(&hotkey),
            action: None,
        },
    };
    state.show(ui, theme, height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::types::ThemeColors;
    use crate::ui::i18n::Lang;
    use crate::ui::theme::style;

    /// How far the transcript block reaches into the panel's bottom margin (or past it), in a
    /// window of `height` that is all central panel.
    fn overflow(transcript: &str, height: f32) -> f32 {
        let ctx = egui::Context::default();
        let theme = UiTheme::new(&ThemeColors::default());
        style::install(&ctx, &theme);
        let s = Lang::Ru.strings();
        let mut vm = ViewModel::default();
        vm.transcript = transcript.to_owned();
        let mut over = f32::MAX;
        // The second pass sees the sizes egui remembered from the first one.
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(940.0, height))),
                ..Default::default()
            };
            let mut frame_out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().frame(frame::panel(&theme)).show(ui, |ui| {
                    show(ui, &mut vm, &theme, s);
                    // Not `max_rect()`: egui grows it to whatever the content took.
                    over = ui.min_rect().bottom() - (height - theme.spacing.md);
                });
            });
            // No renderer here: drop the font texture updates.
            frame_out.textures_delta.clear();
        }
        over
    }

    #[test]
    fn transcript_well_stays_inside_the_panel() {
        // Was 14 pt over: the footer was reserved by a guess smaller than its real height.
        for text in ["", "Очень красиво. Я кайфанул. Спасибо."] {
            for height in [300.0, 480.0, 760.0] {
                let over = overflow(text, height);
                assert!(over <= 0.5, "{over} pt over the panel (text {text:?}, height {height})");
            }
        }
    }

    #[test]
    fn every_status_has_a_distinct_label() {
        let s = Lang::Ru.strings();
        let all = [
            AppStatus::ModelsLoading,
            AppStatus::Downloading(String::new()),
            AppStatus::ModelsMissing("x".into()),
            AppStatus::ModelsFailed("y".into()),
            AppStatus::Ready,
            AppStatus::Recording,
            AppStatus::Finishing,
            AppStatus::TextReady,
            AppStatus::Error("boom".into()),
        ];
        let labels: Vec<String> = all.iter().map(|st| status_line(st, s).1).collect();
        for (i, a) in labels.iter().enumerate() {
            for b in &labels[i + 1..] {
                assert_ne!(a, b);
            }
        }
        assert_eq!(status_line(&AppStatus::Error("boom".into()), s), (Tone::Error, "boom".into()));
        assert_eq!(status_line(&AppStatus::Recording, s).0, Tone::Recording);
    }
}
