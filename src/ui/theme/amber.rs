//! The default amber theme: warm dark surfaces, cream text, amber accent.
//! Values follow `features/amber-ui-foundation/theme-tokens.json`.

use eframe::egui::Color32;

use super::{Geometry, Palette, Spacing, Typography, UiTheme};

pub fn theme() -> UiTheme {
    UiTheme {
        palette: Palette {
            desktop: Color32::from_rgb(0x14, 0x11, 0x0d),
            window: Color32::from_rgb(0x1b, 0x17, 0x11),
            surface: Color32::from_rgb(0x21, 0x1c, 0x14),
            surface_raised: Color32::from_rgb(0x2c, 0x24, 0x19),
            surface_hover: Color32::from_rgb(0x39, 0x2d, 0x1d),
            border: Color32::from_rgb(0x58, 0x45, 0x2c),
            border_strong: Color32::from_rgb(0x80, 0x62, 0x3b),
            text: Color32::from_rgb(0xf3, 0xe6, 0xcd),
            muted: Color32::from_rgb(0xbb, 0xaa, 0x8c),
            faint: Color32::from_rgb(0x9b, 0x89, 0x6c),
            accent: Color32::from_rgb(0xff, 0xb6, 0x42),
            accent_hover: Color32::from_rgb(0xff, 0xc6, 0x6b),
            accent_ink: Color32::from_rgb(0x21, 0x15, 0x06),
            accent_soft: Color32::from_rgb(0x44, 0x30, 0x1a),
            danger: Color32::from_rgb(0xff, 0x77, 0x70),
            danger_soft: Color32::from_rgb(0x3b, 0x20, 0x1c),
            danger_border: Color32::from_rgb(0xa8, 0x4e, 0x43),
            success: Color32::from_rgb(0x97, 0xc5, 0x8b),
            overlay: Color32::from_rgb(0x10, 0x0c, 0x08),
            illustration: Color32::from_rgb(0xd9, 0x9a, 0x3d),
        },
        spacing: Spacing { xs: 4.0, sm: 8.0, md: 12.0, lg: 16.0, xl: 24.0, xxl: 32.0 },
        typography: Typography { caption: 12.0, body: 14.0, heading: 18.0, mono: 13.0 },
        settings_typography: Typography { caption: 14.0, body: 14.0, heading: 18.0, mono: 14.0 },
        geometry: Geometry {
            control_small: 32.0,
            control_default: 40.0,
            control_primary: 48.0,
            radius_small: 6.0,
            radius_control: 8.0,
            radius_panel: 12.0,
            stroke: 1.0,
            focus_stroke: 2.0,
            icon: 16.0,
            icon_stroke: 1.5,
            toggle_width: 40.0,
            toggle_height: 22.0,
            meter_bar: 2.0,
            meter_width: 240.0,
            path_field_width: 420.0,
            select_width: 200.0,
            select_compact_width: 72.0,
            settings_width: 900.0,
            settings_height: 620.0,
            sidebar_width: 220.0,
            chip_min_width: 150.0,
            window_width: 940.0,
            window_height: 760.0,
            window_min_width: 720.0,
            window_min_height: 520.0,
            meter_min_width: 120.0,
            widget_width: 300.0,
            widget_height: 56.0,
        },
    }
}
