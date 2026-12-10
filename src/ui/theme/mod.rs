//! The UI theme (amber plan, section 3): one set of semantic colors and sizes.
//!
//! Every color and size used by the window comes from `UiTheme`. Colors come from the chosen
//! color scheme, then the user's `theme.toml` overrides (delivered through `Settings`); sizes are
//! code constants in `amber.rs`.
//! `style.rs` is the only place that translates the theme into egui.

mod amber;
mod overrides;
mod schemes;
pub mod style;

use eframe::egui::Color32;

use crate::core::types::{ColorScheme, ThemeColors};

#[derive(Debug, Clone, PartialEq)]
pub struct UiTheme {
    pub palette: Palette,
    pub spacing: Spacing,
    pub typography: Typography,
    /// Larger text of the settings window (operator request).
    pub settings_typography: Typography,
    pub geometry: Geometry,
}

impl UiTheme {
    /// The scheme's palette with the user's color overrides applied.
    pub fn new(scheme: ColorScheme, overrides: &ThemeColors) -> Self {
        let mut theme = amber::theme();
        theme.palette = palette(scheme);
        overrides::apply(&mut theme.palette, overrides);
        theme
    }

    /// The same theme with text and controls `k` times larger (first-launch screen).
    pub fn scaled(&self, k: f32) -> Self {
        let mut t = self.clone();
        for v in [&mut t.typography.caption, &mut t.typography.body, &mut t.typography.heading, &mut t.typography.mono] {
            *v *= k;
        }
        let g = &mut t.geometry;
        for v in [&mut g.control_small, &mut g.control_default, &mut g.control_primary, &mut g.icon, &mut g.select_width, &mut g.meter_width] {
            *v *= k;
        }
        t
    }

    /// The same theme with the settings window text sizes.
    pub fn for_settings(&self) -> Self {
        Self { typography: self.settings_typography, ..self.clone() }
    }
}

impl Default for UiTheme {
    fn default() -> Self {
        Self::new(ColorScheme::default(), &ThemeColors::default())
    }
}

/// The scheme's palette without overrides.
pub fn palette(scheme: ColorScheme) -> Palette {
    match scheme {
        ColorScheme::Amber => amber::theme().palette,
        ColorScheme::Graphite => schemes::GRAPHITE,
        ColorScheme::Paper => schemes::WARM_PAPER,
        ColorScheme::Light => schemes::CLEAN_LIGHT,
        ColorScheme::Contrast => schemes::HIGH_CONTRAST,
    }
}

/// Semantic color roles; names match `core::types::THEME_COLOR_ROLES`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// Behind the window content (sunken areas, text field wells).
    pub desktop: Color32,
    pub window: Color32,
    pub surface: Color32,
    pub surface_raised: Color32,
    pub surface_hover: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    /// Text and icons on accent-filled controls.
    pub accent_ink: Color32,
    pub accent_soft: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,
    pub danger_border: Color32,
    pub success: Color32,
    /// Shadows and modal backdrops.
    pub overlay: Color32,
    /// The koi background illustration.
    pub illustration: Color32,
}

impl Palette {
    /// Light text on the window means a dark scheme.
    pub fn is_dark(&self) -> bool {
        let luma = |c: Color32| 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
        luma(self.window) < luma(self.text)
    }
}

/// Spacing scale, logical points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spacing {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub xl: f32,
    pub xxl: f32,
}

/// Font sizes, logical points (egui built-in fonts, decision Q5).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Typography {
    pub caption: f32,
    pub body: f32,
    pub heading: f32,
    pub mono: f32,
}

/// Control heights, corner radii and stroke widths, logical points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry {
    pub control_small: f32,
    /// Height of every default control (buttons, selects, text fields).
    pub control_default: f32,
    /// Height of the primary Record/Stop action.
    pub control_primary: f32,
    pub radius_small: f32,
    pub radius_control: f32,
    pub radius_panel: f32,
    pub stroke: f32,
    /// Keyboard focus and text cursor.
    pub focus_stroke: f32,
    /// Side of a painted icon.
    pub icon: f32,
    /// Stroke of painted icons.
    pub icon_stroke: f32,
    pub toggle_width: f32,
    pub toggle_height: f32,
    /// Width of one level-meter bar; bars repeat every `spacing.xs`.
    pub meter_bar: f32,
    pub meter_width: f32,
    /// Width of path fields (model paths).
    pub path_field_width: f32,
    pub select_width: f32,
    /// Compact select (speech language code in the action bar).
    pub select_compact_width: f32,
    /// Settings window width (shrinks to fit small windows); its height follows the main window.
    pub settings_width: f32,
    pub sidebar_width: f32,
    /// Narrowest favorite chip; chips stretch to fill their row.
    pub chip_min_width: f32,
    /// Initial window size; shrunk to fit the monitor on the first frame.
    pub window_width: f32,
    pub window_height: f32,
    /// Smallest window that still shows every control unclipped.
    pub window_min_width: f32,
    pub window_min_height: f32,
    /// Narrowest level meter when the action bar is tight.
    pub meter_min_width: f32,
    /// Floating widget window.
    pub widget_width: f32,
    pub widget_height: f32,
}
