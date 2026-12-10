//! Transcript well: the read-only text (selectable) or an empty state for the current phase,
//! and a footer with counters; the release notes overlay takes its place while open.

use eframe::egui;

use crate::core::events::Command;
use crate::ui::components::download_indicator::{self, DownloadProgress};
use crate::ui::components::whats_new;
use crate::ui::i18n::Strings;
use crate::ui::theme::UiTheme;
use crate::ui::view_model::{AppStatus, SettingsSection, ViewModel};
use crate::ui::widgets::backdrop;
use crate::ui::widgets::empty_state::{format_hotkey, EmptyState};
use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::metric_row::{self, text_counts};
use crate::ui::widgets::status_badge::Tone;
use crate::ui::widgets::frame;

/// Overall status: hover of the Record/Stop button and the floating widget.
pub fn status_line(status: &AppStatus, s: &Strings) -> (Tone, String) {
    match status {
        AppStatus::ModelsLoading => (Tone::Busy, s.status_models_loading.to_owned()),
        AppStatus::Downloading(_) => (Tone::Busy, s.status_downloading.to_owned()),
        AppStatus::ModelsMissing(_) => (Tone::Error, s.status_models_missing.to_owned()),
        AppStatus::ModelsFailed(_) => (Tone::Error, s.status_models_failed.to_owned()),
        AppStatus::Ready => (Tone::Ready, s.status_ready.to_owned()),
        AppStatus::Recording => (Tone::Recording, s.status_recording.to_owned()),
        AppStatus::Finishing => (Tone::Busy, s.status_finishing.to_owned()),
        AppStatus::Processing => (Tone::Busy, s.status_processing.to_owned()),
        AppStatus::TextReady => (Tone::Done, s.status_text_ready.to_owned()),
        AppStatus::Processed => (Tone::Done, s.status_processed.to_owned()),
        AppStatus::Error(e) => (Tone::Error, s.error(e)),
    }
}

pub fn show(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, s: &Strings, out: &mut Vec<Command>) {
    let status = vm.status();

    let background_art = vm.settings.as_ref().is_none_or(|s| s.ui.background_art);
    frame::inset(theme).show(ui, |ui| {
        if vm.release_notes.open {
            whats_new::overlay(ui, vm, theme, s, out);
            return;
        }
        if background_art {
            backdrop::paint(ui, ui.max_rect(), &theme.palette);
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            frame::footer_row(ui, theme.typography.caption * 1.4, |ui| {
                let (words, chars) = text_counts(&vm.transcript);
                metric_row::show(ui, theme, &[s.count(words, &s.words), s.count(chars, &s.chars)]);
            });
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
                            if let AppStatus::Downloading(p) = &status {
                                if downloading(ui, theme, s, p, content_height) {
                                    out.push(Command::CancelDownload);
                                }
                            } else if empty(ui, vm, theme, s, &status, content_height) {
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
    let reason = match status {
        AppStatus::ModelsMissing(e) => format!("{}\n\n{}", s.empty_missing_body, s.error(e)),
        AppStatus::ModelsFailed(e) | AppStatus::Error(e) => s.error(e),
        _ => String::new(),
    };
    let state = match status {
        AppStatus::ModelsLoading | AppStatus::Downloading(_) => EmptyState {
            icon: Icon::Chip,
            title: s.empty_loading_title,
            body: s.empty_loading_body,
            key_hint: None,
            action: None,
        },
        AppStatus::ModelsMissing(_) => EmptyState {
            icon: Icon::Alert,
            title: s.empty_missing_title,
            body: &reason,
            key_hint: None,
            action: Some(s.empty_missing_action),
        },
        AppStatus::ModelsFailed(_) => EmptyState {
            icon: Icon::Alert,
            title: s.empty_failed_title,
            body: &reason,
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
        AppStatus::Processing => EmptyState {
            icon: Icon::Sparkle,
            title: s.status_processing,
            body: s.empty_processing_body,
            key_hint: None,
            action: None,
        },
        AppStatus::Error(_) => EmptyState {
            icon: Icon::Alert,
            title: s.empty_error_title,
            body: &reason,
            key_hint: None,
            action: None,
        },
        AppStatus::Ready | AppStatus::TextReady | AppStatus::Processed => EmptyState {
            icon: Icon::Wave,
            title: s.empty_ready_title,
            body: s.empty_ready_body,
            key_hint: Some(&hotkey),
            action: None,
        },
    };
    state.show(ui, theme, height)
}

/// The current language's model is downloading: the download indicator in the middle.
/// Returns true when Cancel was clicked.
fn downloading(ui: &mut egui::Ui, theme: &UiTheme, s: &Strings, p: &DownloadProgress, height: f32) -> bool {
    let (sp, t, pal) = (&theme.spacing, &theme.typography, &theme.palette);
    let width = (ui.available_width() * 0.7).min(theme.geometry.path_field_width * 1.4);
    let content = t.body * 4.0 + sp.sm * 4.0 + t.caption * 2.0;
    let mut cancel = false;
    ui.vertical_centered(|ui| {
        ui.add_space(((height - content) / 2.0).max(0.0));
        ui.scope(|ui| {
            ui.set_max_width(width);
            cancel = download_indicator::show(ui, theme, s, s.empty_downloading_title, p, width);
            ui.add_space(sp.md);
            ui.label(egui::RichText::new(s.empty_downloading_body).size(t.body).color(pal.muted));
        });
    });
    cancel
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::error::CoreError;
    use crate::ui::i18n::Lang;
    use crate::ui::theme::style;

    fn overflow(transcript: &str, height: f32, lang: Lang) -> f32 {
        let ctx = egui::Context::default();
        let theme = UiTheme::default();
        style::install(&ctx, &theme);
        let s = lang.strings();
        let mut vm = ViewModel::default();
        vm.transcript = transcript.to_owned();
        let mut over = f32::MAX;
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(940.0, height))),
                ..Default::default()
            };
            let mut frame_out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().frame(frame::panel_halves(&theme, true, true)).show(ui, |ui| {
                    show(ui, &mut vm, &theme, s, &mut Vec::new());
                    // egui grows max_rect() to the content.
                    over = ui.min_rect().bottom() - (height - theme.spacing.lg / 2.0);
                });
            });
            frame_out.textures_delta.clear();
        }
        over
    }

    #[test]
    fn transcript_well_stays_inside_the_panel() {
        for text in ["", "Очень красиво. Я кайфанул. Спасибо."] {
            for height in [300.0, 480.0, 760.0] {
                for lang in Lang::ALL {
                    let over = overflow(text, height, lang);
                    assert!(over <= 0.5, "{over} pt over the panel (text {text:?}, height {height}, {lang:?})");
                }
            }
        }
    }

    #[test]
    fn every_status_has_a_distinct_label() {
        let s = Lang::Ru.strings();
        let all = [
            AppStatus::ModelsLoading,
            AppStatus::Downloading(DownloadProgress::default()),
            AppStatus::ModelsMissing(CoreError::ModelFileMissing("x".into())),
            AppStatus::ModelsFailed(CoreError::ModelLoad("y".into())),
            AppStatus::Ready,
            AppStatus::Recording,
            AppStatus::Finishing,
            AppStatus::Processing,
            AppStatus::TextReady,
            AppStatus::Processed,
            AppStatus::Error(CoreError::Stt("boom".into())),
        ];
        let labels: Vec<String> = all.iter().map(|st| status_line(st, s).1).collect();
        for (i, a) in labels.iter().enumerate() {
            for b in &labels[i + 1..] {
                assert_ne!(a, b);
            }
        }
        let err = CoreError::InputDeviceDisconnected("USB".into());
        assert_eq!(status_line(&AppStatus::Error(err), s), (Tone::Error, "Микрофон отключён: USB".into()));
        assert_eq!(status_line(&AppStatus::Recording, s).0, Tone::Recording);
    }
}
