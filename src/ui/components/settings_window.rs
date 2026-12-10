//! Settings window (decision Q2): a modal over the main screen with a header, sections on the
//! left, the selected section in a scroll area on the right and a footer. Every change is a
//! `Command::ApplySettings` (saved by the existing `SettingsSaver`); nothing is kept locally
//! except the text fields of the view model (`Edits`).

use std::path::PathBuf;

use eframe::egui::{self, RichText};

use crate::core::about as info;
use crate::core::catalog;
use crate::core::version;
use crate::core::error::HotkeyState;
use crate::core::events::Command;
use crate::ui::i18n::{quick_languages, SettingsStrings, Strings, SPEECH_LANGUAGES, UI_LANGUAGES};
use crate::core::types::{ActiveDevice, ColorScheme, DeviceSource, FileCheck, ParagraphMode, ParagraphSettings};
use crate::core::llm_profiles as profiles;
use crate::ui::theme::{palette, style, UiTheme};
use crate::ui::components::{download_indicator, whats_new};
use crate::ui::view_model::{CatalogFilter, DownloadState, ModelState, SettingsSection, ViewModel};
use crate::ui::widgets::button::{Button, Kind, Size};
use crate::ui::widgets::status_badge::{self, Tone};
use crate::ui::widgets::icon_button::IconButton;
use crate::ui::widgets::icons::{self, Icon};
use crate::ui::widgets::{choice_chip, frame, nav_item, number_input, select, text_input, toggle};

const SEPARATOR_SPACING: f32 = 6.0;

/// Log levels accepted by `[logging] level`.
const LOG_LEVELS: [&str; 4] = ["error", "warn", "info", "debug"];

/// Sidebar icon, title and description of a section.
pub fn section_text(section: SettingsSection, ss: &SettingsStrings) -> (Icon, &'static str, &'static str) {
    match section {
        SettingsSection::General => (Icon::Sliders, ss.general, ss.general_desc),
        SettingsSection::Language => (Icon::Language, ss.language, ss.language_desc),
        SettingsSection::Audio => (Icon::Mic, ss.audio, ss.audio_desc),
        SettingsSection::Models => (Icon::Chip, ss.models, ss.models_desc),
        SettingsSection::PostProcessing => (Icon::Sparkle, ss.postprocessing, ss.postprocessing_desc),
        SettingsSection::Hotkeys => (Icon::Keyboard, ss.hotkeys, ss.hotkeys_desc),
        SettingsSection::Widget => (Icon::Widget, ss.widget, ss.widget_desc),
        SettingsSection::Advanced => (Icon::Gear, ss.advanced, ss.advanced_desc),
        SettingsSection::About => (Icon::Info, ss.about, ss.about_desc),
    }
}

/// Recognition thread choices: 0 (auto) and 1..=`cores`.
pub fn thread_options(cores: usize, auto: &str) -> Vec<(u32, String)> {
    let cores = u32::try_from(cores.max(1)).unwrap_or(u32::MAX);
    std::iter::once((0, auto.to_owned())).chain((1..=cores).map(|n| (n, n.to_string()))).collect()
}

/// Idle-unload choices in seconds: 0 (never), then from 5 seconds to 1 minute.
pub fn unload_options(ss: &SettingsStrings) -> Vec<(u32, String)> {
    let label = |secs: u32| match secs {
        0 => ss.never.to_owned(),
        s if s < 60 => format!("{s} {}", ss.seconds_short),
        s => format!("{} {}", s / 60, ss.minutes_short),
    };
    [0, 5, 10, 20, 30, 60].into_iter().map(|s| (s, label(s))).collect()
}

/// Label of `value` among `options`, or the raw value when it is not listed.
fn shown<T: PartialEq + ToString>(options: &[(T, String)], value: &T) -> String {
    options.iter().find(|(v, _)| v == value).map_or_else(|| value.to_string(), |(_, l)| l.clone())
}

fn coded(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(c, n)| ((*c).to_owned(), (*n).to_owned())).collect()
}

pub fn show(ctx: &egui::Context, vm: &mut ViewModel, theme: &UiTheme, s: &Strings, out: &mut Vec<Command>) {
    let Some(section) = vm.settings_window else {
        return;
    };
    let settings_theme = theme.for_settings();
    let theme = &settings_theme;
    let (sp, g) = (&theme.spacing, &theme.geometry);
    // Full window height; the width shrinks to fit small windows. The card adds its own margin.
    let screen = ctx.content_rect().size();
    let room = |v: f32| (v - 2.0 * (sp.xl + sp.lg)).max(0.0);
    let size = egui::vec2(g.settings_width.min(room(screen.x)), room(screen.y));

    let modal = egui::Modal::new(egui::Id::unique("settings_window"))
        .frame(frame::card(theme))
        .show(ctx, |ui| content(ui, vm, theme, s, section, size, out));
    if modal.inner || modal.should_close() {
        vm.settings_window = None;
        vm.model_card = None;
        vm.release_notes.history = false;
        return;
    }

    if vm.release_notes.history {
        let history_size = size - egui::vec2(sp.xxl, sp.xxl);
        let surface = egui::Modal::new(egui::Id::unique("release_notes_history"))
            .frame(frame::card(theme))
            .show(ctx, |ui| history_surface(ui, vm, theme, s, history_size));
        if surface.inner || surface.should_close() {
            vm.release_notes.history = false;
        }
        return;
    }

    // The model card: its own surface over the settings, which stay as they are below it.
    let Some(model) = vm.model_card.and_then(catalog::model).filter(|m| m.card.is_some()) else {
        vm.model_card = None;
        return;
    };
    let card_size = size - egui::vec2(sp.xxl, sp.xxl);
    let surface = egui::Modal::new(egui::Id::unique("model_card_surface"))
        .frame(frame::card(theme))
        .show(ctx, |ui| card_surface(ui, vm, theme, s, model.id, card_size, out));
    if surface.inner || surface.should_close() {
        vm.model_card = None;
    }
}

/// Title, subtitle and the close button aligned to the top of the title. Returns true on close.
fn header(ui: &mut egui::Ui, theme: &UiTheme, title: &str, subtitle: &str, close: &str) -> bool {
    let (p, t) = (&theme.palette, &theme.typography);
    let mut clicked = false;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(RichText::new(title).size(t.heading).color(p.text));
            ui.label(RichText::new(subtitle).size(t.caption).color(p.muted));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            clicked = IconButton::new(Icon::Close, close).show(ui, theme).clicked();
        });
    });
    clicked
}

/// The release notes of every version, like the model card; returns true to close it.
fn history_surface(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, s: &Strings, size: egui::Vec2) -> bool {
    let (sp, g, t) = (&theme.spacing, &theme.geometry, &theme.typography);
    let ss = &s.settings_window;
    ui.set_min_size(size);
    ui.set_max_size(size);
    style::apply_typography(ui.style_mut(), t);
    let mut close = header(ui, theme, s.updates_all, s.updates_history_desc, ss.close);
    ui.separator();
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        frame::footer_row(ui, g.control_default, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                close |= Button::new(Kind::Primary, ss.close).show(ui, theme).clicked();
            });
        });
        ui.add_space(sp.xs);
        ui.separator();
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            let mut area = egui::ScrollArea::vertical().id_salt("release_notes_history").auto_shrink([false, false]);
            if std::mem::take(&mut vm.release_notes.history_fresh) {
                area = area.vertical_scroll_offset(0.0);
            }
            let history = vm.notes_history();
            area.show(ui, |ui| whats_new::notes(ui, theme, s, &history));
        });
    });
    close
}

/// The model card surface; returns true to close it.
fn card_surface(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, s: &Strings, id: &'static str, size: egui::Vec2, out: &mut Vec<Command>) -> bool {
    let (sp, g, t) = (&theme.spacing, &theme.geometry, &theme.typography);
    let ss = &s.settings_window;
    ui.set_min_size(size);
    ui.set_max_size(size);
    style::apply_typography(ui.style_mut(), t);
    let name = catalog::model(id).map_or(id, |m| m.name);
    let mut close = header(ui, theme, name, ss.open_card, ss.close);
    ui.separator();
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        frame::footer_row(ui, g.control_default, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                close |= Button::new(Kind::Primary, ss.close).show(ui, theme).clicked();
            });
        });
        ui.add_space(sp.xs);
        ui.separator();
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            let mut area = egui::ScrollArea::vertical().id_salt("model_card").auto_shrink([false, false]);
            if std::mem::take(&mut vm.model_card_fresh) {
                area = area.vertical_scroll_offset(0.0);
            }
            area.show(ui, |ui| model_card(ui, vm, theme, s, id, out));
        });
    });
    close
}

/// Returns `true` to close.
fn content(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, s: &Strings, section: SettingsSection, size: egui::Vec2, out: &mut Vec<Command>) -> bool {
    let (sp, g, p, t) = (&theme.spacing, &theme.geometry, &theme.palette, &theme.typography);
    let ss = &s.settings_window;
    let mut close = false;
    ui.set_min_size(size);
    ui.set_max_size(size);
    style::apply_typography(ui.style_mut(), t);

    if header(ui, theme, s.settings, ss.subtitle, ss.close) {
        close = true;
    }
    ui.separator();

    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        frame::footer_row(ui, g.control_default, |ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(g.icon, g.icon), egui::Sense::hover());
            icons::paint(ui.painter(), rect, Icon::Info, p.faint, g.icon_stroke);
            ui.label(RichText::new(ss.footer_note).size(t.caption).color(p.faint));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if Button::new(Kind::Primary, ss.done).show(ui, theme).clicked() {
                    close = true;
                }
            });
        });
        ui.add_space(sp.xs);
        ui.separator();
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            body(ui, vm, theme, s, section, size, out);
        });
    });
    close
}

fn body(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, s: &Strings, section: SettingsSection, size: egui::Vec2, out: &mut Vec<Command>) {
    let (sp, g, p, t) = (&theme.spacing, &theme.geometry, &theme.palette, &theme.typography);
    let ss = &s.settings_window;
    let body = ui.available_height().max(0.0);
    // The sidebar gives up width in a small window; the section body keeps the rest.
    let sidebar = g.sidebar_width.min(size.x * 0.34);
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(sidebar, body), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_min_size(egui::vec2(sidebar, body));
            ui.label(RichText::new(ss.sections_caption).size(t.caption).color(p.faint));
            ui.add_space(sp.xs);
            // Scrolls in a short window instead of pushing the footer out.
            egui::ScrollArea::vertical().id_salt("settings_nav").auto_shrink([false, false]).show(ui, |ui| {
                for sec in SettingsSection::ALL {
                    let (icon, title, _) = section_text(sec, ss);
                    if nav_item::show(ui, theme, icon, title, sec == section).clicked() {
                        vm.settings_window = Some(sec);
                    }
                }
            });
        });
        ui.add(egui::Separator::default().spacing(SEPARATOR_SPACING));
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), body), egui::Layout::top_down(egui::Align::Min), |ui| {
            let gap = SEPARATOR_SPACING / 2.0 + ui.spacing().item_spacing.x;
            ui.spacing_mut().scroll = egui::style::ScrollStyle { bar_inner_margin: gap, ..egui::style::ScrollStyle::solid() };
            egui::ScrollArea::vertical()
                .id_salt("settings_body")
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .show(ui, |ui| {
                    let (_, title, desc) = section_text(section, ss);
                    ui.label(RichText::new(title).size(t.heading).color(p.text));
                    ui.label(RichText::new(desc).size(t.body).color(p.muted));
                    ui.add_space(sp.lg);
                    match section {
                        SettingsSection::General => general(ui, vm, theme, ss, out),
                        SettingsSection::Language => language(ui, vm, theme, ss, out),
                        SettingsSection::Audio => audio(ui, vm, theme, ss, out),
                        SettingsSection::Models => models(ui, vm, theme, s, out),
                        SettingsSection::PostProcessing => postprocessing(ui, vm, theme, ss, out),
                        SettingsSection::Hotkeys => hotkeys(ui, vm, theme, s, out),
                        SettingsSection::Widget => widget(ui, vm, theme, ss, out),
                        SettingsSection::Advanced => advanced(ui, vm, theme, ss, out),
                        SettingsSection::About => about(ui, vm, theme, s),
                    }
                });
        });
    });
}

/// Setting row: title and description on the left, a compact control on the right; stacked
/// when the body is too narrow for both.
fn row(ui: &mut egui::Ui, theme: &UiTheme, title: &str, desc: &str, control: impl FnOnce(&mut egui::Ui)) {
    let (sp, g) = (&theme.spacing, &theme.geometry);
    if ui.available_width() < g.select_width * 2.0 + g.control_small + sp.lg {
        return stacked(ui, theme, title, desc, control);
    }
    ui.horizontal(|ui| {
        let text_width = (ui.available_width() - g.select_width - g.control_small - sp.lg).max(g.select_width);
        ui.allocate_ui_with_layout(egui::vec2(text_width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(text_width);
            caption(ui, theme, title, desc);
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control);
    });
    ui.add_space(sp.md);
}

/// Setting with a wide control (paths, hotkey): title and description, the control below.
fn stacked(ui: &mut egui::Ui, theme: &UiTheme, title: &str, desc: &str, control: impl FnOnce(&mut egui::Ui)) {
    caption(ui, theme, title, desc);
    ui.add_space(theme.spacing.xs);
    ui.horizontal(control);
    ui.add_space(theme.spacing.md);
}

/// Width of a wide control (paths, microphones): its theme width, but never wider than the
/// body minus `reserve` (buttons next to it).
fn wide(ui: &egui::Ui, theme: &UiTheme, reserve: f32) -> f32 {
    theme.geometry.path_field_width.min(ui.available_width() - reserve).max(theme.geometry.select_compact_width)
}

fn caption(ui: &mut egui::Ui, theme: &UiTheme, title: &str, desc: &str) {
    let (p, t) = (&theme.palette, &theme.typography);
    ui.spacing_mut().item_spacing.y = theme.spacing.xs / 2.0;
    ui.label(RichText::new(title).size(t.body).color(p.text));
    ui.label(RichText::new(desc).size(t.caption).color(p.muted));
}

fn busy_hint(ui: &mut egui::Ui, vm: &ViewModel, theme: &UiTheme, ss: &SettingsStrings) {
    if vm.busy() {
        ui.label(RichText::new(ss.busy_hint).size(theme.typography.caption).color(theme.palette.danger));
        ui.add_space(theme.spacing.sm);
    }
}

fn general(ui: &mut egui::Ui, vm: &ViewModel, theme: &UiTheme, ss: &SettingsStrings, out: &mut Vec<Command>) {
    let Some(st) = vm.settings.as_ref() else { return };
    let mut auto = st.clipboard.auto_copy;
    row(ui, theme, ss.auto_copy, ss.auto_copy_desc, |ui| {
        if toggle::switch(ui, theme, &mut auto, ss.auto_copy, true).changed() {
            out.extend(vm.change_settings(|s| s.clipboard.auto_copy = auto));
        }
    });
    let mut clear = st.ui.clear_on_start;
    row(ui, theme, ss.clear_on_start, ss.clear_on_start_desc, |ui| {
        if toggle::switch(ui, theme, &mut clear, ss.clear_on_start, true).changed() {
            out.extend(vm.change_settings(|s| s.ui.clear_on_start = clear));
        }
    });
    let mut scheme = st.ui.color_scheme;
    let schemes: Vec<_> = ColorScheme::ALL
        .into_iter()
        .zip(ss.color_schemes)
        .map(|(sc, name)| {
            let p = palette(sc);
            (sc, name.to_owned(), [p.window, p.accent])
        })
        .collect();
    row(ui, theme, ss.color_scheme, ss.color_scheme_desc, |ui| {
        if select::show_swatched(ui, theme, "color_scheme", &mut scheme, &schemes, theme.geometry.select_width).changed() {
            out.extend(vm.change_settings(|s| s.ui.color_scheme = scheme));
        }
    });
    paragraphs(ui, vm, theme, ss, out);
    let mut art = st.ui.background_art;
    row(ui, theme, ss.background_art, ss.background_art_desc, |ui| {
        if toggle::switch(ui, theme, &mut art, ss.background_art, true).changed() {
            out.extend(vm.change_settings(|s| s.ui.background_art = art));
        }
    });
    let cues = &st.sound_cues;
    let mut enabled = cues.enabled;
    row(ui, theme, ss.sounds, ss.sounds_desc, |ui| {
        if toggle::switch(ui, theme, &mut enabled, ss.sounds, true).changed() {
            out.extend(vm.change_settings(|s| s.sound_cues.enabled = enabled));
        }
    });
    ui.indent("sound_cues", |ui| {
        let mut copied = cues.on_copied;
        if toggle::show(ui, theme, &mut copied, ss.sound_on_copied, cues.enabled).changed() {
            out.extend(vm.change_settings(|s| s.sound_cues.on_copied = copied));
        }
        let mut error = cues.on_error;
        if toggle::show(ui, theme, &mut error, ss.sound_on_error, cues.enabled).changed() {
            out.extend(vm.change_settings(|s| s.sound_cues.on_error = error));
        }
    });
}

/// The toggle, then the mode and its parameter, always laid out and disabled while off.
fn paragraphs(ui: &mut egui::Ui, vm: &ViewModel, theme: &UiTheme, ss: &SettingsStrings, out: &mut Vec<Command>) {
    let Some(st) = vm.settings.as_ref() else { return };
    let par = &st.ui.paragraphs;
    let mut enabled = par.enabled;
    row(ui, theme, ss.paragraphs, ss.paragraphs_desc, |ui| {
        if toggle::switch(ui, theme, &mut enabled, ss.paragraphs, true).changed() {
            out.extend(vm.change_settings(|s| s.ui.paragraphs.enabled = enabled));
        }
    });
    let width = theme.geometry.select_width;
    ui.indent("paragraphs", |ui| {
        ui.add_enabled_ui(par.enabled, |ui| {
            let modes: Vec<_> = ParagraphMode::ALL.into_iter().zip(ss.paragraph_modes).map(|(m, n)| (m, n.to_owned())).collect();
            let mut mode = par.mode;
            let label = modes.iter().find(|(m, _)| *m == mode).map_or(String::new(), |(_, n)| n.clone());
            row(ui, theme, ss.paragraph_mode, "", |ui| {
                if select::show(ui, theme, "paragraph_mode", &mut mode, &modes, &label, width).changed() {
                    out.extend(vm.change_settings(|s| s.ui.paragraphs.mode = mode));
                }
            });
            let index = ParagraphMode::ALL.iter().position(|m| *m == par.mode).unwrap_or(0);
            let (lo, hi) = match par.mode {
                ParagraphMode::Pauses => ParagraphSettings::PAUSE_SECS,
                ParagraphMode::Sentences => (ParagraphSettings::SENTENCES.0 as f32, ParagraphSettings::SENTENCES.1 as f32),
                ParagraphMode::Words => (ParagraphSettings::WORDS.0 as f32, ParagraphSettings::WORDS.1 as f32),
            };
            let (mut value, step, decimals) = match par.mode {
                ParagraphMode::Pauses => (par.pause_secs as f64, 0.5, 1),
                ParagraphMode::Sentences => (par.sentences as f64, 1.0, 0),
                ParagraphMode::Words => (par.words as f64, 10.0, 0),
            };
            let spec = number_input::Spec { min: lo as f64, max: hi as f64, step, decimals };
            let mode = par.mode;
            row(ui, theme, ss.paragraph_params[index], "", |ui| {
                if number_input::show(ui, theme, mode.code(), &mut value, &spec, width) {
                    out.extend(vm.change_settings(|s| match mode {
                        ParagraphMode::Pauses => s.ui.paragraphs.pause_secs = value as f32,
                        ParagraphMode::Sentences => s.ui.paragraphs.sentences = value as u32,
                        ParagraphMode::Words => s.ui.paragraphs.words = value as u32,
                    }));
                }
            });
        });
    });
}

fn language(ui: &mut egui::Ui, vm: &ViewModel, theme: &UiTheme, ss: &SettingsStrings, out: &mut Vec<Command>) {
    let Some(st) = vm.settings.as_ref() else { return };
    let width = theme.geometry.select_width;
    let options = coded(UI_LANGUAGES);
    let mut lang = st.ui.language.clone();
    let label = shown(&options, &lang);
    row(ui, theme, ss.ui_language, ss.ui_language_desc, |ui| {
        if select::show(ui, theme, "ui_language", &mut lang, &options, &label, width).changed() {
            out.extend(vm.change_settings(|s| s.ui.language = lang));
        }
    });
    // Selected languages first; the current language is chosen among them.
    caption(ui, theme, ss.selected_languages, ss.selected_languages_desc);
    ui.add_space(theme.spacing.sm);
    let (gap, min) = (theme.spacing.sm, theme.geometry.chip_min_width);
    let avail = ui.available_width();
    let cols = (((avail + gap) / (min + gap)).floor() as usize).max(1);
    let chip_width = ((avail - gap * (cols - 1) as f32) / cols as f32).floor();
    for chunk in SPEECH_LANGUAGES.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (code, name) in chunk {
                let mut on = st.selected_languages.iter().any(|f| f == code);
                if choice_chip::show(ui, theme, &mut on, name, chip_width).on_hover_text(*code).changed() {
                    let (selected, current) = toggle_selected(&st.selected_languages, &st.expected_language, code, on);
                    out.extend(vm.change_settings(|s| {
                        s.selected_languages = selected;
                        s.expected_language = current;
                    }));
                }
            }
        });
    }
    ui.add_space(theme.spacing.md);

    let options: Vec<(String, String)> = quick_languages(&st.selected_languages, &st.expected_language);
    let mut speech = st.expected_language.clone();
    let label = shown(&options, &speech);
    row(ui, theme, ss.speech_language, ss.speech_language_desc, |ui| {
        if select::show(ui, theme, "speech_language", &mut speech, &options, &label, width).changed() {
            out.extend(vm.change_settings(|s| s.expected_language = speech));
        }
    });
}

/// Selected languages with `code` added or removed, kept in the order of `SPEECH_LANGUAGES`
/// (unknown codes from the config stay at the end), and the current language: when the
/// current one is unmarked, the first remaining selected language takes its place.
pub fn toggle_selected(selected: &[String], current: &str, code: &str, on: bool) -> (Vec<String>, String) {
    let wanted = |c: &str| if c == code { on } else { selected.iter().any(|f| f == c) };
    let known = SPEECH_LANGUAGES.iter().map(|(c, _)| *c).filter(|c| wanted(c)).map(str::to_owned);
    let unknown = selected.iter().filter(|f| !SPEECH_LANGUAGES.iter().any(|(c, _)| c == f) && *f != code).cloned();
    let selected: Vec<String> = known.chain(unknown).collect();
    let current = match selected.first() {
        Some(first) if !on && code == current => first.clone(),
        _ => current.to_owned(),
    };
    (selected, current)
}

/// Device choices: `first` (the empty value), connected devices, and `chosen` marked as not
/// connected when the pipeline did not find it (a port variant counts as connected).
pub fn device_options(first: &str, devices: &[String], chosen: &str, missing: bool, ss: &SettingsStrings) -> Vec<(String, String)> {
    let mut options = vec![(String::new(), first.to_owned())];
    options.extend(devices.iter().map(|d| (d.clone(), d.clone())));
    if !chosen.is_empty() && !devices.iter().any(|d| d == chosen) {
        let label = if missing { format!("{chosen} ({})", ss.not_connected) } else { chosen.to_owned() };
        options.push((chosen.to_owned(), label));
    }
    options
}

/// Name of the device in use; empty = the system default.
pub fn device_label(active: &ActiveDevice, ss: &SettingsStrings) -> String {
    if active.name.is_empty() {
        ss.system_default.to_owned()
    } else {
        active.name.clone()
    }
}

/// Which microphone the next recording uses, and why.
pub fn device_status(active: &ActiveDevice, ss: &SettingsStrings) -> String {
    let using = |tag: &str| format!("{} {} ({tag})", ss.device_using, active.name);
    match active.source {
        DeviceSource::Favorite => using(ss.device_tag_favorite),
        DeviceSource::Current if active.favorite_missing => format!("{} {}", ss.device_favorite_missing, using(ss.device_tag_current)),
        DeviceSource::Current => using(ss.device_tag_current),
        DeviceSource::SystemDefault if active.favorite_missing || active.current_missing => {
            format!("{} {}", ss.device_selected_missing, ss.device_system_default)
        }
        DeviceSource::SystemDefault => ss.device_system_default.to_owned(),
    }
}

fn audio(ui: &mut egui::Ui, vm: &ViewModel, theme: &UiTheme, ss: &SettingsStrings, out: &mut Vec<Command>) {
    let Some(st) = vm.settings.as_ref() else { return };
    busy_hint(ui, vm, theme, ss);
    let busy = vm.busy();
    let active = &vm.active_device;
    let p = &theme.palette;
    let color = match active.source {
        DeviceSource::Favorite => p.success,
        _ if active.favorite_missing || active.current_missing => p.accent,
        _ => p.muted,
    };
    ui.label(RichText::new(device_status(active, ss)).size(theme.typography.body).color(color));
    ui.add_space(theme.spacing.md);

    let options = device_options(ss.no_favorite, &vm.devices, &st.capture.favorite_device, active.favorite_missing, ss);
    let mut favorite = st.capture.favorite_device.clone();
    let label = shown(&options, &favorite);
    stacked(ui, theme, ss.favorite_microphone, ss.favorite_microphone_desc, |ui| {
        let width = wide(ui, theme, 0.0);
        if select::show(ui, theme, "favorite_microphone", &mut favorite, &options, &label, width).changed() {
            out.extend(vm.change_settings(|s| s.capture.favorite_device = favorite));
        }
    });

    let options = device_options(ss.system_default, &vm.devices, &st.capture.device, active.current_missing, ss);
    let mut device = st.capture.device.clone();
    let label = shown(&options, &device);
    stacked(ui, theme, ss.microphone, ss.microphone_desc, |ui| {
        // Room for the refresh button next to the select.
        let width = wide(ui, theme, theme.geometry.control_small + theme.spacing.sm);
        let changed = ui
            .add_enabled_ui(!busy, |ui| select::show(ui, theme, "microphone", &mut device, &options, &label, width).changed())
            .inner;
        if changed {
            out.extend(vm.change_settings(|s| s.capture.device = device));
        }
        if IconButton::new(Icon::Refresh, ss.refresh_devices)
            .kind(Kind::Secondary)
            .enabled(!busy)
            .show(ui, theme)
            .clicked()
        {
            out.push(Command::RefreshDevices);
        }
    });
}

fn models(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, s: &Strings, out: &mut Vec<Command>) {
    let ss = &s.settings_window;
    busy_hint(ui, vm, theme, ss);
    let busy = vm.busy();
    let loading = matches!(vm.model, ModelState::Loading) || matches!(vm.download, DownloadState::Running(_));
    let mut load = false;
    stacked(ui, theme, ss.models_folder, ss.models_folder_desc, |ui| {
        let reserve = Button::new(Kind::Secondary, ss.load).measure(ui, theme) + theme.spacing.sm;
        let width = wide(ui, theme, reserve);
        ui.add_enabled_ui(!busy, |ui| text_input::show(ui, theme, &mut vm.edits.models_root, "", width));
        load = Button::new(Kind::Secondary, ss.load).enabled(!busy && !loading).show(ui, theme).clicked();
    });
    if load {
        let root = PathBuf::from(vm.edits.models_root.trim());
        // A changed folder reloads through ApplySettings; an unchanged one reloads explicitly.
        let change = vm.change_settings(|s| s.models.root = root);
        out.push(change.unwrap_or(Command::ReloadModels));
    }
    if let ModelState::Failed { error, .. } = &vm.model {
        ui.label(RichText::new(s.error(error)).size(theme.typography.caption).color(theme.palette.danger));
        ui.add_space(theme.spacing.sm);
    }
    download_confirmation(ui, vm, theme, s, out);

    ui.add_space(theme.spacing.md);
    caption(ui, theme, ss.languages_models, ss.languages_models_desc);
    ui.add_space(theme.spacing.sm);
    language_models(ui, vm, theme, ss, busy || loading, out);

    ui.add_space(theme.spacing.md);
    caption(ui, theme, ss.catalog, ss.catalog_desc);
    ui.add_space(theme.spacing.sm);
    model_catalog(ui, vm, theme, ss, busy || loading);

    let Some(st) = vm.settings.as_ref() else { return };
    ui.add_space(theme.spacing.md);
    let options = unload_options(ss);
    let mut unload = st.stt.unload_after_secs;
    let label = shown(&options, &unload);
    row(ui, theme, ss.unload_after, ss.unload_after_desc, |ui| {
        if select::show(ui, theme, "unload_after", &mut unload, &options, &label, theme.geometry.select_width).changed() {
            out.extend(vm.change_settings(|s| s.stt.unload_after_secs = unload));
        }
    });
}

/// Files of the pressed Install with their destination and source, Download and Cancel.
fn download_confirmation(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, s: &Strings, out: &mut Vec<Command>) {
    let (p, t) = (&theme.palette, &theme.typography);
    match &vm.download {
        DownloadState::Offer { model, jobs } => {
            let mut decision = None;
            frame::card(theme).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(s.download_question).size(t.body).color(p.text));
                ui.label(RichText::new(s.download_network_note).size(t.caption).color(p.muted));
                ui.add_space(theme.spacing.sm);
                for job in jobs {
                    let line = format!("{}\n  \u{2190} {}", job.dest.display(), job.url);
                    ui.add(egui::Label::new(RichText::new(line).monospace().size(t.caption)).wrap());
                }
                ui.add_space(theme.spacing.sm);
                ui.horizontal(|ui| {
                    if Button::new(Kind::Primary, s.download).show(ui, theme).clicked() {
                        decision = Some(true);
                    }
                    if Button::new(Kind::Secondary, s.cancel).show(ui, theme).clicked() {
                        decision = Some(false);
                    }
                });
            });
            match decision {
                Some(true) => out.push(Command::DownloadModels(model.clone())),
                Some(false) => vm.download = DownloadState::Hidden,
                None => {}
            }
            ui.add_space(theme.spacing.sm);
        }
        DownloadState::Running(p) => {
            status_badge::show(ui, theme, Tone::Busy, &format!("{} {}", s.status_downloading, p.line()));
            ui.add_space(theme.spacing.sm);
        }
        DownloadState::Hidden => {}
    }
}

/// One row per assignable language: its model choice and whether that model is ready.
fn language_models(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, ss: &SettingsStrings, locked: bool, out: &mut Vec<Command>) {
    let Some(st) = vm.settings.clone() else { return };
    for lang in catalog::ASSIGNABLE_LANGUAGES {
        let name = SPEECH_LANGUAGES.iter().find(|(c, _)| *c == lang).map_or(lang, |(_, n)| *n);
        let chosen = st.model_for(lang);
        let installed = vm.installed(chosen.id);
        let options: Vec<(String, String)> = catalog::MODELS
            .iter()
            .filter(|m| m.recognizes(lang))
            .map(|m| {
                let mark = if vm.installed(m.id) { format!(" · {}", ss.model_installed_mark) } else { String::new() };
                (m.id.to_owned(), format!("{}{mark}", m.name))
            })
            .collect();
        let mut value = chosen.id.to_owned();
        let label = shown(&options, &value);
        let status = if installed { ss.model_ready } else { ss.model_missing };
        let mut install = false;
        row(ui, theme, name, status, |ui| {
            if !installed && chosen.downloadable() {
                install = Button::new(Kind::Secondary, ss.install).size(Size::Small).enabled(!locked).show(ui, theme).clicked();
            }
            let width = theme.geometry.select_width;
            let changed = ui
                .add_enabled_ui(!locked, |ui| select::show(ui, theme, &format!("model_{lang}"), &mut value, &options, &label, width).changed())
                .inner;
            if changed {
                out.extend(vm.change_settings(|s| {
                    s.models.languages.insert(lang.to_owned(), value.clone());
                }));
            }
        });
        if install {
            vm.offer_install(chosen.id);
        }
    }
}

pub fn model_hint(id: &str, ss: &SettingsStrings) -> &'static str {
    match id {
        "parakeet" => ss.hint_parakeet,
        "qwen3" => ss.hint_qwen3,
        catalog::VAD_ID => ss.vad_hint,
        _ => "",
    }
}

/// Catalog cards with the installed state, filtered by the tabs.
fn model_catalog(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, ss: &SettingsStrings, locked: bool) {
    let (p, t) = (&theme.palette, &theme.typography);
    ui.horizontal(|ui| {
        for (filter, label) in [
            (CatalogFilter::All, ss.filter_all),
            (CatalogFilter::Installed, ss.filter_installed),
            (CatalogFilter::NotInstalled, ss.filter_not_installed),
        ] {
            let kind = if vm.catalog_filter == filter { Kind::Primary } else { Kind::Secondary };
            if Button::new(kind, label).size(Size::Small).show(ui, theme).clicked() {
                vm.catalog_filter = filter;
            }
        }
    });
    ui.add_space(theme.spacing.sm);

    let root = vm.settings.as_ref().map(|s| s.models.root.clone()).unwrap_or_default();
    let entries: Vec<(&str, &str, String, bool)> = catalog::MODELS
        .iter()
        .map(|m| (m.id, m.name, format!("{} · {}", m.engine, m.languages.join(" ").to_uppercase()), m.downloadable()))
        .chain(std::iter::once((catalog::VAD_ID, catalog::VAD_NAME, "sherpa-onnx · VAD".to_owned(), true)))
        .collect();
    let mut shown_any = false;
    let mut install = None;
    let mut open_card = None;
    for (id, name, meta, downloadable) in entries {
        let installed = vm.installed(id);
        let visible = match vm.catalog_filter {
            CatalogFilter::All => true,
            CatalogFilter::Installed => installed,
            CatalogFilter::NotInstalled => !installed,
        };
        if !visible {
            continue;
        }
        shown_any = true;
        frame::card(theme).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = theme.spacing.xs / 2.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new(name).size(t.body).color(p.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !installed && downloadable && Button::new(Kind::Secondary, ss.install).size(Size::Small).enabled(!locked).show(ui, theme).clicked() {
                        install = Some(id);
                    }
                    if catalog::model(id).is_some_and(|m| m.card.is_some())
                        && Button::new(Kind::Ghost, ss.open_card).size(Size::Small).show(ui, theme).clicked()
                    {
                        open_card = Some(id);
                    }
                });
            });
            ui.label(RichText::new(model_hint(id, ss)).size(t.caption).color(p.muted));
            ui.label(RichText::new(meta).size(t.caption).color(p.faint));
            let (tone, status) = match (installed, vm.verified(id)) {
                (true, true) => (Tone::Done, ss.card_status_verified),
                (true, false) => (Tone::Ready, ss.card_status_unverified),
                _ => (Tone::Error, ss.model_missing),
            };
            status_badge::show(ui, theme, tone, status);
            if !installed && !downloadable {
                let dir = catalog::model(id).map(|m| m.dir(&root)).unwrap_or_default();
                ui.label(RichText::new(ss.place_files).size(t.caption).color(p.muted));
                ui.add(egui::Label::new(RichText::new(dir.display().to_string()).monospace().size(t.caption)).wrap());
            }
        });
        ui.add_space(theme.spacing.sm);
    }
    if !shown_any {
        ui.label(RichText::new(ss.catalog_empty).size(t.caption).color(p.muted));
    }
    if let Some(id) = install {
        vm.offer_install(id);
    }
    if open_card.is_some() {
        vm.model_card = open_card;
        vm.model_card_fresh = true;
    }
}

/// Model card (replaces the Models section): facts, status, checksum, sources and licenses.
fn model_card(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, s: &Strings, id: &'static str, out: &mut Vec<Command>) {
    let (ss, sp, t, p) = (&s.settings_window, &theme.spacing, &theme.typography, &theme.palette);
    let Some((m, card)) = catalog::model(id).and_then(|m| m.card.as_ref().map(|c| (m, c))) else {
        vm.model_card = None;
        return;
    };

    let dir = vm.settings.as_ref().map(|st| m.dir(&st.models.root));
    let running = match &vm.download {
        DownloadState::Running(progress) if progress.dest.is_some() && progress.dest == dir => Some(progress.clone()),
        _ => None,
    };
    ui.horizontal(|ui| {
        let (installed, verified) = (vm.installed(id), vm.verified(id));
        let (tone, status) = match (&running, installed, verified) {
            (Some(progress), ..) => (Tone::Busy, download_indicator::stage_label(progress.stage, s)),
            (None, true, true) => (Tone::Done, ss.card_status_verified),
            (None, true, false) => (Tone::Ready, ss.card_status_unverified),
            _ => (Tone::Error, ss.model_missing),
        };
        ui.label(RichText::new(ss.card_status).size(t.caption).color(p.muted));
        status_badge::show(ui, theme, tone, status);
        if running.is_some() {
            if Button::new(Kind::Secondary, s.cancel).size(Size::Small).show(ui, theme).clicked() {
                out.push(Command::CancelDownload);
            }
        } else if !installed && m.downloadable() && Button::new(Kind::Secondary, ss.install).size(Size::Small).enabled(!vm.busy()).show(ui, theme).clicked() {
            vm.offer_install(id);
        }
        if installed && running.is_none() {
            let verifying = vm.verifying.as_deref() == Some(id);
            let label = if verifying { ss.verifying } else { ss.verify };
            if Button::new(Kind::Secondary, label).icon(Icon::Check).size(Size::Small).enabled(!verifying).show(ui, theme).clicked() {
                out.push(Command::VerifyModel(id.to_owned()));
            }
        }
    });
    if let Some(files) = vm.checks.get(id) {
        ui.add_space(sp.xs);
        for (name, check) in files {
            let (tone, text, sha) = match check {
                FileCheck::Official => (Tone::Done, ss.check_official, None),
                FileCheck::Different { sha256 } => (Tone::Error, ss.check_different, Some(sha256)),
                FileCheck::Missing => (Tone::Error, ss.check_missing, None),
                FileCheck::NoReference { sha256 } => (Tone::Ready, ss.check_no_reference, Some(sha256)),
            };
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(name).size(t.caption).color(p.text).monospace());
                status_badge::chip(ui, theme, tone, text);
                if let Some(sha) = sha {
                    ui.add(egui::Label::new(RichText::new(sha).size(t.caption).color(p.muted).monospace()).selectable(true));
                }
            });
        }
    }
    if let Some(progress) = &running {
        ui.label(RichText::new(progress.line()).size(t.caption).color(p.muted).monospace());
    }
    download_confirmation(ui, vm, theme, s, out);
    ui.add_space(sp.md);

    let mb = |n: u64| format!("{} {}", n / 1_000_000, ss.mb);
    let mut facts: Vec<(&str, String)> = vec![
        (ss.card_developer, card.developer.to_owned()),
        (ss.card_distribution, card.distribution.to_owned()),
        (ss.card_parameters, card.parameters.to_owned()),
        (ss.card_quantization, card.quantization.to_owned()),
        (ss.card_engine, catalog::ENGINE_NAME.to_owned()),
        (ss.card_runtime, card.runtime.to_owned()),
        (ss.card_languages, crate::ui::i18n::fill(ss.card_languages_value, &[&card.languages_total.to_string()])),
        (ss.card_processing, ss.card_processing_value.to_owned()),
    ];
    if let Some(a) = &m.archive {
        facts.push((ss.card_archive_size, format!("\u{2248} {}", mb(a.bytes))));
    }
    if let Some(n) = m.installed_mb {
        facts.push((ss.card_installed_size, format!("\u{2248} {}", mb(u64::from(n) * 1_000_000))));
    }
    let row = t.caption * 1.7;
    egui::Grid::new("model_card_facts").num_columns(2).spacing([sp.lg, 0.0]).min_row_height(row).show(ui, |ui| {
        ui.spacing_mut().interact_size.y = row;
        for (label, value) in facts {
            ui.label(RichText::new(label).size(t.caption).color(p.muted));
            ui.label(RichText::new(value).size(t.caption).color(p.text));
            ui.end_row();
        }
    });

    if let Some(a) = &m.archive {
        ui.add_space(sp.md);
        ui.label(RichText::new(ss.card_sha_expected).size(t.caption).color(p.muted));
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::Label::new(RichText::new(a.sha256).monospace().size(t.caption).color(p.text)).selectable(true));
            if Button::new(Kind::Ghost, s.copy).icon(Icon::Copy).size(Size::Small).show(ui, theme).clicked() {
                ui.ctx().copy_text(a.sha256.to_owned());
            }
        });
        let (result, color) = if vm.verified(id) { (ss.card_sha_match, p.success) } else { (ss.card_sha_not_checked, p.danger) };
        ui.label(RichText::new(format!("{}: {result}", ss.card_sha_result)).size(t.caption).color(color));
    }

    ui.add_space(sp.md);
    ui.label(RichText::new(ss.card_links).size(t.body).color(p.text).strong());
    for (label, url) in [
        (ss.link_original, card.original_url),
        (ss.link_repo, catalog::ENGINE_REPO_URL),
        (ss.link_release, card.release_url),
        (ss.link_runtime, catalog::RUNTIME_REPO_URL),
        (catalog::VAD_NAME, catalog::VAD_REPO_URL),
    ] {
        ui.hyperlink_to(label, url).on_hover_text(url);
    }

    ui.add_space(sp.md);
    ui.label(RichText::new(ss.card_licenses).size(t.body).color(p.text).strong());
    for (label, what, license, url) in [
        (ss.license_model, m.name, card.license, card.license_url),
        (ss.license_engine, catalog::ENGINE_NAME, catalog::ENGINE_LICENSE, catalog::ENGINE_LICENSE_URL),
        (ss.license_runtime, catalog::RUNTIME_NAME, catalog::RUNTIME_LICENSE, catalog::RUNTIME_LICENSE_URL),
        ("VAD", catalog::VAD_NAME, catalog::VAD_LICENSE, catalog::VAD_LICENSE_URL),
    ] {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{label}: {what} \u{2014}")).size(t.caption).color(p.muted));
            ui.hyperlink_to(license, url).on_hover_text(url);
        });
    }
    ui.add_space(sp.xs);
    ui.label(RichText::new(card.attribution).size(t.caption).color(p.muted).italics());
}

fn hotkeys(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, s: &Strings, out: &mut Vec<Command>) {
    let ss = &s.settings_window;
    let width = theme.geometry.select_width;
    let mut apply = false;
    stacked(ui, theme, ss.hotkey, ss.hotkey_desc, |ui| {
        let field = text_input::show(ui, theme, &mut vm.edits.hotkey, ss.hotkey_hint, width);
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        apply = entered || Button::new(Kind::Secondary, ss.apply).show(ui, theme).clicked();
    });
    if apply {
        let binding = vm.edits.hotkey.trim().to_owned();
        out.extend(vm.change_settings(|s| s.hotkey.binding = binding));
    }
    if let Some(state) = &vm.hotkey {
        let (text, color) = match state {
            HotkeyState::Active => (ss.hotkey_active.to_owned(), theme.palette.success),
            HotkeyState::Off => (ss.hotkey_off.to_owned(), theme.palette.muted),
            HotkeyState::Failed(e) => (s.error(e), theme.palette.muted),
        };
        ui.label(RichText::new(text).size(theme.typography.caption).color(color));
        ui.add_space(theme.spacing.md);
    }
    let mut apply = false;
    stacked(ui, theme, ss.cancel_hotkey, ss.cancel_hotkey_desc, |ui| {
        let field = text_input::show(ui, theme, &mut vm.edits.cancel_hotkey, "Ctrl+Shift+X", width);
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        apply = entered || Button::new(Kind::Secondary, ss.apply).show(ui, theme).clicked();
    });
    if apply {
        let binding = vm.edits.cancel_hotkey.trim().to_owned();
        out.extend(vm.change_settings(|s| s.hotkey.cancel_binding = binding));
    }
}

const LLM_TIMEOUTS: [u32; 4] = [30, 60, 120, 300];

fn postprocessing(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, ss: &SettingsStrings, out: &mut Vec<Command>) {
    let Some(st) = vm.settings.clone() else { return };
    let llm = &st.llm;
    let width = theme.geometry.select_width;

    let mut enabled = llm.enabled;
    row(ui, theme, ss.llm_enabled, ss.llm_enabled_desc, |ui| {
        if toggle::switch(ui, theme, &mut enabled, ss.llm_enabled, true).changed() {
            out.extend(vm.change_settings(|s| s.llm.enabled = enabled));
        }
    });

    let mut show_button = llm.show_button;
    row(ui, theme, ss.llm_show_button, ss.llm_show_button_desc, |ui| {
        if toggle::switch(ui, theme, &mut show_button, ss.llm_show_button, true).changed() {
            out.extend(vm.change_settings(|s| s.llm.show_button = show_button));
        }
    });

    let options: Vec<(String, String)> = profiles::BUILTIN
        .iter()
        .map(|p| (p.id.to_owned(), profile_name(p.id, ss).to_owned()))
        .collect();
    let mut profile = llm.profile.clone();
    let label = shown(&options, &profile);
    row(ui, theme, ss.llm_profile, ss.llm_profile_desc, |ui| {
        if select::show(ui, theme, "llm_profile", &mut profile, &options, &label, width).changed() {
            out.extend(vm.change_settings(|s| s.llm.profile = profile));
        }
    });

    if let Some(p) = profiles::find(&llm.profile) {
        caption(ui, theme, ss.llm_prompt, ss.llm_prompt_desc);
        ui.add_space(theme.spacing.xs);
        egui::ScrollArea::vertical().id_salt("llm_prompt").max_height(theme.typography.body * 9.0).show(ui, |ui| {
            let mut text = p.system;
            ui.add(
                egui::TextEdit::multiline(&mut text)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(f32::INFINITY),
            );
        });
        ui.add_space(theme.spacing.md);
    }

    let field_width = wide(ui, theme, theme.geometry.control_small * 3.0);
    let mut apply_url = false;
    stacked(ui, theme, ss.llm_server, ss.llm_server_desc, |ui| {
        let field = text_input::show(ui, theme, &mut vm.edits.llm_base_url, "http://127.0.0.1:1234", field_width);
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        apply_url = entered || Button::new(Kind::Secondary, ss.apply).show(ui, theme).clicked();
    });
    if apply_url {
        let url = vm.edits.llm_base_url.trim().to_owned();
        out.extend(vm.change_settings(|s| s.llm.base_url = url));
    }
    let mut apply_model = false;
    stacked(ui, theme, ss.llm_model, ss.llm_model_desc, |ui| {
        let field = text_input::show(ui, theme, &mut vm.edits.llm_model, ss.llm_model_hint, field_width);
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        apply_model = entered || Button::new(Kind::Secondary, ss.apply).show(ui, theme).clicked();
    });
    if apply_model {
        let model = vm.edits.llm_model.trim().to_owned();
        out.extend(vm.change_settings(|s| s.llm.model = model));
    }

    let mut reasoning = llm.reasoning;
    row(ui, theme, ss.llm_reasoning, ss.llm_reasoning_desc, |ui| {
        if toggle::switch(ui, theme, &mut reasoning, ss.llm_reasoning, true).changed() {
            out.extend(vm.change_settings(|s| s.llm.reasoning = reasoning));
        }
    });

    let options: Vec<(u32, String)> = LLM_TIMEOUTS.iter().map(|t| (*t, format!("{t} s"))).collect();
    let mut timeout = llm.timeout_secs;
    let label = shown(&options, &timeout);
    row(ui, theme, ss.llm_timeout, ss.llm_timeout_desc, |ui| {
        if select::show(ui, theme, "llm_timeout", &mut timeout, &options, &label, width).changed() {
            out.extend(vm.change_settings(|s| s.llm.timeout_secs = timeout));
        }
    });
}

/// Localized name of a built-in profile.
pub fn profile_name<'a>(id: &str, ss: &'a SettingsStrings) -> &'a str {
    match id {
        "for-human" => ss.profile_for_human,
        _ => "",
    }
}

fn widget(ui: &mut egui::Ui, vm: &ViewModel, theme: &UiTheme, ss: &SettingsStrings, out: &mut Vec<Command>) {
    let Some(st) = vm.settings.as_ref() else { return };
    let mut enabled = st.ui.widget.enabled;
    row(ui, theme, ss.widget_enabled, ss.widget_enabled_desc, |ui| {
        if toggle::switch(ui, theme, &mut enabled, ss.widget_enabled, true).changed() {
            out.extend(vm.change_settings(|s| s.ui.widget.enabled = enabled));
        }
    });
    let mut on_top = st.ui.widget.always_on_top;
    row(ui, theme, ss.always_on_top, ss.always_on_top_desc, |ui| {
        if toggle::switch(ui, theme, &mut on_top, ss.always_on_top, true).changed() {
            out.extend(vm.change_settings(|s| s.ui.widget.always_on_top = on_top));
        }
    });
}

fn advanced(ui: &mut egui::Ui, vm: &ViewModel, theme: &UiTheme, ss: &SettingsStrings, out: &mut Vec<Command>) {
    let Some(st) = vm.settings.as_ref() else { return };
    let width = theme.geometry.select_width;
    let options: Vec<(String, String)> =
        LOG_LEVELS.iter().zip(ss.log_levels).map(|(l, name)| ((*l).to_owned(), name.to_owned())).collect();
    let mut level = st.logging.level.clone();
    let label = shown(&options, &level);
    row(ui, theme, ss.log_level, ss.log_level_desc, |ui| {
        if select::show(ui, theme, "log_level", &mut level, &options, &label, width).changed() {
            out.extend(vm.change_settings(|s| s.logging.level = level));
        }
    });
    // Changing the thread count reloads the models, so it waits for the session to end.
    busy_hint(ui, vm, theme, ss);
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let options = thread_options(cores, ss.auto);
    let mut threads = st.stt.num_threads;
    let label = shown(&options, &threads);
    let busy = vm.busy();
    row(ui, theme, ss.threads, ss.threads_desc, |ui| {
        let changed = ui
            .add_enabled_ui(!busy, |ui| select::show(ui, theme, "threads", &mut threads, &options, &label, width).changed())
            .inner;
        if changed {
            out.extend(vm.change_settings(|s| s.stt.num_threads = threads));
        }
    });
}

fn about(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, s: &Strings) {
    let (p, t, sp) = (&theme.palette, &theme.typography, &theme.spacing);
    let ss = &s.settings_window;
    ui.label(RichText::new(info::PRODUCT_NAME).size(t.heading).color(p.text).strong());
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{} {}", ss.about_version, version::RELEASE)).size(t.caption).color(p.muted));
        if ui.link(RichText::new(s.updates_all).size(t.caption)).clicked() {
            vm.release_notes.history = true;
            vm.release_notes.history_fresh = true;
        }
    });
    ui.add_space(sp.xs);
    ui.label(RichText::new(ss.about_description).size(t.body).color(p.text));
    ui.add_space(sp.md);
    ui.label(RichText::new(ss.about_author).size(t.body).color(p.text).strong());
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(info::AUTHOR).size(t.body).color(p.text));
        ui.hyperlink_to(info::REPO_URL, info::REPO_URL).on_hover_text(ss.about_repo);
    });
    ui.add_space(sp.md);
    ui.label(RichText::new(ss.about_license).size(t.body).color(p.text).strong());
    for line in ss.about_license_lines {
        ui.label(RichText::new(format!("\u{2022} {line}")).size(t.body).color(p.text));
    }
    ui.hyperlink_to(ss.about_license_full, info::LICENSE_URL).on_hover_text(info::LICENSE_URL);
    ui.add_space(sp.md);
    ui.label(RichText::new(ss.about_third_party).size(t.caption).color(p.muted));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::i18n::Lang;

    fn overflow(size: egui::Vec2, lang: Lang) -> f32 {
        let ctx = egui::Context::default();
        let theme = UiTheme::default().for_settings();
        style::install(&ctx, &theme);
        let s = lang.strings();
        let mut vm = ViewModel::default();
        let mut worst = f32::MIN;
        for section in SettingsSection::ALL {
            for _ in 0..2 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 900.0))),
                    ..Default::default()
                };
                let mut frame_out = ctx.run_ui(input, |ui| {
                    let rect = egui::Rect::from_min_size(egui::pos2(20.0, 20.0), size);
                    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                        content(ui, &mut vm, &theme, s, section, size, &mut Vec::new());
                        worst = worst.max(ui.min_rect().bottom() - rect.bottom());
                    });
                });
                frame_out.textures_delta.clear();
            }
        }
        worst
    }

    #[test]
    fn footer_stays_inside_the_window() {
        let theme = UiTheme::default();
        let (g, sp) = (theme.geometry, theme.spacing);
        let room = |v: f32| v - 2.0 * (sp.xl + sp.lg);
        let smallest = egui::vec2(room(g.window_min_width), room(g.window_min_height));
        for size in [egui::vec2(g.settings_width, room(g.window_min_height)), egui::vec2(g.settings_width, 1200.0), smallest] {
            for lang in Lang::ALL {
                let over = overflow(size, lang);
                assert!(over <= 0.5, "{over} pt over the window at {size:?} ({lang:?})");
            }
        }
    }

    #[test]
    fn section_titles_fit_the_sidebar() {
        let ctx = egui::Context::default();
        let theme = UiTheme::default().for_settings();
        style::install(&ctx, &theme);
        let (g, sp) = (theme.geometry, theme.spacing);
        let smallest = g.window_min_width - 2.0 * (sp.xl + sp.lg);
        let room = g.sidebar_width.min(smallest * 0.34) - (sp.md + g.icon + sp.md) - sp.md;
        let font = egui::FontId::proportional(theme.typography.body);
        let mut frame_out = ctx.run_ui(egui::RawInput::default(), |ui| {
            for lang in Lang::ALL {
                let ss = &lang.strings().settings_window;
                for sec in SettingsSection::ALL {
                    let title = section_text(sec, ss).1;
                    let width = ui.painter().layout_no_wrap(title.to_owned(), font.clone(), egui::Color32::WHITE).size().x;
                    assert!(width <= room, "{title:?} ({lang:?}) is {width} pt, room {room} pt");
                }
            }
        });
        frame_out.textures_delta.clear();
    }

    #[test]
    fn every_section_has_its_own_title() {
        for lang in Lang::ALL {
            let ss = &lang.strings().settings_window;
            let titles: Vec<_> = SettingsSection::ALL.iter().map(|&sec| section_text(sec, ss).1).collect();
            for (i, a) in titles.iter().enumerate() {
                assert!(!a.is_empty());
                assert!(titles[i + 1..].iter().all(|b| b != a), "{a} repeats");
            }
        }
    }

    #[test]
    fn selected_toggle_in_list_order() {
        let sel = vec!["en".to_owned(), "zz".to_owned()];
        assert_eq!(toggle_selected(&sel, "en", "ru", true).0, ["ru", "en", "zz"]);
        assert_eq!(toggle_selected(&sel, "ru", "en", false).0, ["zz"]);
        assert_eq!(toggle_selected(&sel, "en", "zz", false).0, ["en"]);
        assert_eq!(toggle_selected(&[], "ru", "de", true).0, ["de"]);
    }

    #[test]
    fn unmarking_the_current_language_moves_the_current_one() {
        let sel = vec!["ru".to_owned(), "en".to_owned(), "hu".to_owned()];
        assert_eq!(toggle_selected(&sel, "ru", "ru", false), (vec!["en".to_owned(), "hu".to_owned()], "en".to_owned()));
        // Another language: the current one stays.
        assert_eq!(toggle_selected(&sel, "ru", "hu", false).1, "ru");
        // The last one: nothing left to move to, the current one stays (all are offered).
        assert_eq!(toggle_selected(&["ru".to_owned()], "ru", "ru", false), (vec![], "ru".to_owned()));
    }

    fn active(name: &str, source: DeviceSource, favorite_missing: bool, current_missing: bool) -> ActiveDevice {
        ActiveDevice { name: name.into(), source, favorite_missing, current_missing }
    }

    #[test]
    fn device_status_names_the_reason() {
        let ss = &Lang::En.strings().settings_window;
        assert_eq!(device_status(&active("USB", DeviceSource::Favorite, false, false), ss), "In use: USB (preferred)");
        assert_eq!(device_status(&active("Realtek", DeviceSource::Current, false, false), ss), "In use: Realtek (current)");
        let s = device_status(&active("Realtek", DeviceSource::Current, true, false), ss);
        assert!(s.starts_with(ss.device_favorite_missing) && s.ends_with("(current)"), "{s}");
        assert_eq!(device_status(&ActiveDevice::default(), ss), ss.device_system_default);
        let s = device_status(&active("", DeviceSource::SystemDefault, true, true), ss);
        assert!(s.starts_with(ss.device_selected_missing), "{s}");
        assert_eq!(device_label(&ActiveDevice::default(), ss), ss.system_default);
    }

    #[test]
    fn missing_choice_stays_visible() {
        let ss = &Lang::En.strings().settings_window;
        let devices = vec!["Realtek".to_owned()];
        let o = device_options("None", &devices, "Mic (USB)", true, ss);
        assert_eq!(o.len(), 3);
        assert_eq!(o[2], ("Mic (USB)".to_owned(), "Mic (USB) (not connected)".to_owned()));
        // Connected in another port: listed under its saved name, without the mark.
        let o = device_options("None", &devices, "Mic (USB)", false, ss);
        assert_eq!(o[2].1, "Mic (USB)");
        assert_eq!(device_options("None", &devices, "Realtek", false, ss).len(), 2);
    }

    #[test]
    fn threads_start_with_auto() {
        let o = thread_options(4, "Auto");
        assert_eq!(o.first(), Some(&(0, "Auto".to_owned())));
        assert_eq!(o.last(), Some(&(4, "4".to_owned())));
        assert_eq!(o.len(), 5);
        assert_eq!(thread_options(0, "Auto").len(), 2);
    }

    #[test]
    fn unlisted_value_is_shown_raw() {
        let o = thread_options(2, "Auto");
        assert_eq!(shown(&o, &0), "Auto");
        assert_eq!(shown(&o, &16), "16");
    }
}
