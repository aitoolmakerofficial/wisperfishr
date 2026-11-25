//! Presentation (Art. 6): shows state, sends commands. Depends only on `core`.

mod app;
mod components;
mod i18n;
mod onboarding;
mod root;
mod theme;
mod view_model;
mod widgets;

pub use root::RootApp;

/// Wakes the main window and the floating widget. Waking the widget too keeps its frame rate
/// while the main window is minimized: eframe throttles a minimized window's own repaints.
pub fn request_repaint(ctx: &eframe::egui::Context) {
    ctx.request_repaint();
    ctx.request_repaint_of(components::floating_widget::viewport_id());
}

/// Initial and minimum window size, logical points (from the theme geometry).
pub fn window_sizes() -> ([f32; 2], [f32; 2]) {
    let g = theme::UiTheme::new(&crate::core::types::ThemeColors::default()).geometry;
    ([g.window_width, g.window_height], [g.window_min_width, g.window_min_height])
}
