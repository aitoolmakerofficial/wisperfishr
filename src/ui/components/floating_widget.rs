//! Floating widget: a small borderless window with the app mark, the status marker, the audio
//! level and the record button (Art. 4.3: it controls recording only through `Command`s).
//!
//! It is an immediate egui viewport, so it shares the main window's state and keeps working
//! while the main window is minimized. Drag anywhere to move it; the position is saved once
//! the window has stayed put for a moment. Clicking the mark brings the main window back.

use std::time::{Duration, Instant};

use eframe::egui::{self, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, ViewportCommand, ViewportId};

use crate::core::events::Command;
use crate::ui::i18n::Strings;
use crate::ui::theme::UiTheme;
use crate::ui::view_model::ViewModel;
use crate::ui::widgets::button::Kind;
use crate::ui::widgets::icon_button::IconButton;
use crate::ui::widgets::icons::Icon;
use crate::ui::widgets::level_meter;
use crate::ui::widgets::state::corner;
use crate::ui::widgets::status_badge;

use super::header::paint_mark;
use super::whats_new;
use super::transcript::status_line;

/// How long the widget must stay in place before its position is saved.
const SETTLE: Duration = Duration::from_millis(500);
/// Smaller moves are rounding, not the user moving the widget.
const MOVE_EPSILON: f32 = 2.0;

pub fn viewport_id() -> ViewportId {
    ViewportId::from_hash_of("rustyfish_widget")
}

/// Window bookkeeping of the widget (UI-local).
#[derive(Debug, Default)]
pub struct WidgetWindow {
    /// Position given to the window when it was created or sent home; `None` while hidden.
    target: Option<Pos2>,
    /// Last observed position and since when it has not changed.
    settling: Option<(Pos2, Instant)>,
}

/// Where the widget goes when it has no saved position or is sent home: centered over the
/// top of the main window; the top center of the monitor when the main window is off screen
/// (minimized windows report far negative positions). Always kept on the monitor.
pub fn home_position(main: Option<Rect>, monitor: Option<Vec2>, size: Vec2, offset: f32) -> Pos2 {
    let on_screen = main.filter(|m| m.min.x > -10_000.0 && m.min.y > -10_000.0);
    let pos = match (on_screen, monitor) {
        (Some(m), _) => egui::pos2(m.center().x - size.x / 2.0, m.top() + offset),
        (None, Some(mon)) => egui::pos2((mon.x - size.x) / 2.0, offset),
        (None, None) => egui::pos2(offset, offset),
    };
    match monitor {
        Some(mon) => egui::pos2(pos.x.clamp(0.0, (mon.x - size.x).max(0.0)), pos.y.clamp(0.0, (mon.y - size.y).max(0.0))),
        None => pos,
    }
}

/// The visible window in client coordinates (winit offsets an undecorated window's client).
pub fn visible_rect(client: Rect, inner: Option<Rect>, outer: Option<Rect>) -> Rect {
    const MAX_SHIFT: f32 = 2.0;
    match (inner, outer) {
        (Some(inner), Some(outer)) => {
            let window = outer.translate(client.min - inner.min);
            let shift = [window.left() - client.left(), window.top() - client.top(), window.right() - client.right(), window.bottom() - client.bottom()];
            if shift.iter().all(|d| d.abs() <= MAX_SHIFT) { window } else { client }
        }
        _ => client,
    }
}

/// The position to save, once the window has stayed at `pos` for `SETTLE`.
pub fn settled(settling: &mut Option<(Pos2, Instant)>, pos: Pos2, saved: Option<Pos2>, now: Instant) -> Option<Pos2> {
    if saved.is_some_and(|s| s.distance(pos) < MOVE_EPSILON) {
        *settling = None;
        return None;
    }
    match *settling {
        Some((p, since)) if p.distance(pos) < MOVE_EPSILON => {
            if now.saturating_duration_since(since) >= SETTLE {
                *settling = None;
                return Some(pos);
            }
            None
        }
        _ => {
            *settling = Some((pos, now));
            None
        }
    }
}

pub fn show(ctx: &egui::Context, vm: &mut ViewModel, theme: &UiTheme, s: &Strings, win: &mut WidgetWindow, out: &mut Vec<Command>) {
    let Some(settings) = vm.settings.clone() else { return };
    let ws = &settings.ui.widget;
    if !ws.enabled {
        *win = WidgetWindow::default();
        vm.widget_reset = false;
        return;
    }
    let (sp, g, p) = (&theme.spacing, &theme.geometry, &theme.palette);
    let size = egui::vec2(g.widget_width, g.widget_height);
    let (main, monitor) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().monitor_size));
    let home = || home_position(main, monitor, size, sp.xxl * 3.0);

    win.target.get_or_insert_with(|| ws.position.map_or_else(home, |[x, y]| egui::pos2(x, y)));
    if std::mem::take(&mut vm.widget_reset) {
        let to = home();
        win.target = Some(to);
        ctx.send_viewport_cmd_to(viewport_id(), ViewportCommand::OuterPosition(to));
    }

    let level = if ws.always_on_top { egui::WindowLevel::AlwaysOnTop } else { egui::WindowLevel::Normal };
    let builder = egui::ViewportBuilder::default()
        .with_title(s.widget_title)
        .with_inner_size(size)
        .with_position(win.target.unwrap_or_else(home))
        .with_decorations(false)
        .with_resizable(false)
        .with_taskbar(false)
        .with_window_level(level);

    let status = vm.status();
    let recording = vm.recording();
    let can_record = vm.can_record();
    let saved = ws.position.map(|[x, y]| egui::pos2(x, y));

    ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
        if ui.input(|i| i.viewport().close_requested()) {
            out.extend(vm.change_settings(|st| st.ui.widget.enabled = false));
            return;
        }
        // Save the position after the user moved the widget.
        if let Some(pos) = ui.input(|i| i.viewport().outer_rect).map(|r| r.min) {
            if let Some(at) = settled(&mut win.settling, pos, saved, Instant::now()) {
                out.extend(vm.change_settings(|st| st.ui.widget.position = Some([at.x, at.y])));
            }
            if win.settling.is_some() {
                ui.ctx().request_repaint_after(SETTLE);
            }
        }

        let client = ui.max_rect();
        let card = ui.interact(client, ui.scope_id().with("widget_card"), Sense::click_and_drag());
        if card.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        ui.painter().rect_filled(client, 0.0, p.surface);
        let rect = ui.input(|i| visible_rect(client, i.viewport().inner_rect, i.viewport().outer_rect));

        // Mark: brings the main window back.
        let side = rect.height() - sp.sm * 2.0;
        let mark = Rect::from_min_size(egui::pos2(rect.left() + sp.sm, rect.top() + sp.sm), egui::vec2(side, side));
        let mark_resp = ui.interact(mark, ui.scope_id().with("widget_mark"), Sense::click()).on_hover_text(s.widget_open_main);
        let mark_fill = if mark_resp.hovered() { p.surface_hover } else { p.accent_soft };
        ui.painter().rect(mark, corner(g.radius_control), mark_fill, Stroke::new(g.stroke, p.accent), StrokeKind::Inside);
        paint_mark(ui, mark, vm, theme);
        let notes = !vm.unseen_notes().is_empty() && whats_new::badge(ui, mark, theme, s, "widget_notes_badge").clicked();
        if notes {
            vm.release_notes.open = true;
        }
        if mark_resp.clicked() || notes {
            ui.ctx().send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Minimized(false));
            ui.ctx().send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
        }

        // Status marker, the same shapes as the main window (never color alone).
        let (tone, text) = status_line(&status, s);
        let marker = Rect::from_center_size(egui::pos2(mark.right() + sp.md + g.icon / 2.0, rect.center().y), egui::vec2(g.icon, g.icon));
        status_badge::paint_marker(ui, theme, tone, marker);
        ui.interact(marker, ui.scope_id().with("widget_marker"), Sense::hover()).on_hover_text(text);

        // Record / Stop on the right.
        let btn_side = g.control_small;
        let btn = Rect::from_center_size(egui::pos2(rect.right() - sp.sm - btn_side / 2.0, rect.center().y), egui::vec2(btn_side, btn_side));
        let (icon, label, kind) = if recording {
            (Icon::Stop, s.record_stop, Kind::Danger)
        } else {
            (Icon::Mic, s.record_start, Kind::Primary)
        };
        let clicked = ui
            .scope_builder(egui::UiBuilder::new().max_rect(btn), |ui| {
                IconButton::new(icon, label).kind(kind).enabled(recording || can_record).show(ui, theme).clicked()
            })
            .inner;
        if clicked {
            out.push(if recording { Command::Stop } else { Command::Start });
        }

        // Audio level between the marker and the button.
        let bars = Rect::from_min_max(
            egui::pos2(marker.right() + sp.md, rect.top() + sp.md + sp.xs),
            egui::pos2(btn.left() - sp.md, rect.bottom() - sp.md - sp.xs),
        );
        level_meter::paint_bars(ui.painter(), theme, bars, &vm.levels, recording);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Vec2 = egui::vec2(300.0, 56.0);

    #[test]
    fn home_is_over_the_main_window() {
        let main = Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(940.0, 760.0));
        let p = home_position(Some(main), Some(egui::vec2(1920.0, 1080.0)), SIZE, 96.0);
        assert_eq!(p, egui::pos2(100.0 + 470.0 - 150.0, 146.0));
    }

    #[test]
    fn minimized_main_window_sends_the_widget_to_the_top_center() {
        let off = Rect::from_min_size(egui::pos2(-32000.0, -32000.0), egui::vec2(160.0, 28.0));
        let p = home_position(Some(off), Some(egui::vec2(1920.0, 1080.0)), SIZE, 96.0);
        assert_eq!(p, egui::pos2(810.0, 96.0));
    }

    #[test]
    fn home_stays_on_the_monitor() {
        let main = Rect::from_min_size(egui::pos2(1800.0, 1000.0), egui::vec2(940.0, 760.0));
        let p = home_position(Some(main), Some(egui::vec2(1920.0, 1080.0)), SIZE, 96.0);
        assert_eq!(p, egui::pos2(1620.0, 1024.0));
    }

    #[test]
    fn layout_follows_the_visible_window() {
        let client = Rect::from_min_size(Pos2::ZERO, SIZE);
        let outer = Rect::from_min_size(egui::pos2(2243.0, 527.0), SIZE);
        let inner = Rect::from_min_size(egui::pos2(2243.0, 528.0), SIZE);
        let seen = visible_rect(client, Some(inner), Some(outer));
        assert_eq!(seen, Rect::from_min_size(egui::pos2(0.0, -1.0), SIZE));
        assert_eq!(seen.top() + 8.0 + inner.top(), outer.top() + 8.0);
        assert_eq!(visible_rect(client, Some(inner), Some(inner)), client);
        assert_eq!(visible_rect(client, None, Some(outer)), client);
        let framed = Rect::from_min_max(egui::pos2(2235.0, 497.0), egui::pos2(2551.0, 591.0));
        assert_eq!(visible_rect(client, Some(inner), Some(framed)), client);
    }

    #[test]
    fn position_is_saved_after_it_settles() {
        let t0 = Instant::now();
        let mut s = None;
        let saved = Some(egui::pos2(10.0, 10.0));
        // Not moved: nothing to save.
        assert_eq!(settled(&mut s, egui::pos2(10.5, 10.0), saved, t0), None);
        // Moved: wait until it stays put.
        let moved = egui::pos2(400.0, 300.0);
        assert_eq!(settled(&mut s, moved, saved, t0), None);
        assert_eq!(settled(&mut s, moved, saved, t0 + Duration::from_millis(200)), None);
        assert_eq!(settled(&mut s, moved, saved, t0 + SETTLE), Some(moved));
        // Still moving: the timer restarts.
        let mut s = None;
        settled(&mut s, moved, saved, t0);
        assert_eq!(settled(&mut s, egui::pos2(420.0, 300.0), saved, t0 + SETTLE), None);
    }
}
