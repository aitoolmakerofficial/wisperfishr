//! Release notes: the overlay over the transcript, the badge on the app mark and the note blocks
//! shared with the history modal of Settings → About.

use eframe::egui::{self, text::LayoutJob, FontId, RichText, Sense, Stroke, TextFormat};

use crate::core::events::Command;
use crate::core::whats_new::{self, Block, ReleaseNotes, Span};
use crate::ui::i18n::Strings;
use crate::ui::theme::UiTheme;
use crate::ui::view_model::ViewModel;
use crate::ui::widgets::button::{Button, Kind};
use crate::ui::widgets::frame;

/// The overlay inside the transcript well: the unseen notes and «Got it».
pub fn overlay(ui: &mut egui::Ui, vm: &mut ViewModel, theme: &UiTheme, s: &Strings, out: &mut Vec<Command>) {
    let (sp, g, p, t) = (&theme.spacing, &theme.geometry, &theme.palette, &theme.typography);
    let unseen = vm.unseen_notes();
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        frame::footer_row(ui, g.control_default, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if Button::new(Kind::Primary, s.updates_ok).show(ui, theme).clicked() {
                    out.extend(vm.mark_notes_seen());
                }
            });
        });
        ui.add_space(sp.xs);
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.label(RichText::new(s.updates_title).size(t.heading).color(p.text));
            ui.add_space(sp.sm);
            egui::ScrollArea::vertical()
                .id_salt("release_notes_overlay")
                .auto_shrink([false, false])
                .show(ui, |ui| notes(ui, theme, s, &unseen));
        });
    });
}

/// Every release under its version caption, newest first.
pub fn notes(ui: &mut egui::Ui, theme: &UiTheme, s: &Strings, list: &[ReleaseNotes]) {
    let (sp, p, t) = (&theme.spacing, &theme.palette, &theme.typography);
    for (i, release) in list.iter().enumerate() {
        if i > 0 {
            ui.add_space(sp.lg);
        }
        let caption = format!("{} {}", s.updates_version, release.version);
        ui.label(RichText::new(caption).size(t.caption).color(p.muted).strong());
        ui.add_space(sp.xs);
        for block in whats_new::blocks(release.text) {
            match block {
                Block::Heading(spans) => {
                    ui.label(job(&spans, t.body * 1.1, theme, ""));
                }
                Block::Point(spans) => {
                    ui.label(job(&spans, t.body, theme, "\u{2022}  "));
                }
                Block::Paragraph(spans) => {
                    ui.label(job(&spans, t.body, theme, ""));
                }
            }
            ui.add_space(sp.xs);
        }
    }
}

fn job(spans: &[Span<'_>], size: f32, theme: &UiTheme, prefix: &str) -> LayoutJob {
    let p = &theme.palette;
    let mut job = LayoutJob::default();
    let plain = TextFormat { font_id: FontId::proportional(size), color: p.text, ..Default::default() };
    let bold = TextFormat { color: p.accent, ..plain.clone() };
    if !prefix.is_empty() {
        job.append(prefix, 0.0, TextFormat { color: p.accent, ..plain.clone() });
    }
    for span in spans {
        job.append(span.text, 0.0, if span.bold { bold.clone() } else { plain.clone() });
    }
    job.wrap.max_width = f32::INFINITY;
    job
}

/// The exclamation badge on the top right corner of `mark`; returns its click response.
pub fn badge(ui: &mut egui::Ui, mark: egui::Rect, theme: &UiTheme, s: &Strings, id: &str) -> egui::Response {
    let (g, p, t) = (&theme.geometry, &theme.palette, &theme.typography);
    let d = (t.caption * 1.35).round();
    let center = mark.right_top() + egui::vec2(-d * 0.2, d * 0.2);
    let rect = egui::Rect::from_center_size(center, egui::vec2(d, d));
    let resp = ui.interact(rect, ui.scope_id().with(id), Sense::click()).on_hover_text(s.updates_badge);
    let fill = if resp.hovered() { p.accent_hover } else { p.accent };
    ui.painter().circle(center, d / 2.0, fill, Stroke::new(g.stroke * 1.5, p.window));
    ui.painter().text(center, egui::Align2::CENTER_CENTER, "!", FontId::proportional(t.caption), p.accent_ink);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}
