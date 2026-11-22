//! Presentation (Art. 6): shows state, sends commands. Depends only on `core`.

mod app;
mod components;
mod i18n;
mod theme;
mod view_model;
mod widgets;

pub use app::RustyfishApp;

/// Initial and minimum window size, logical points (from the theme geometry).
pub fn window_sizes() -> ([f32; 2], [f32; 2]) {
    let g = theme::UiTheme::new(&crate::core::types::ThemeColors::default()).geometry;
    ([g.window_width, g.window_height], [g.window_min_width, g.window_min_height])
}
