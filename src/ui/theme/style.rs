//! The only adapter from `UiTheme` to egui. Nothing else in `ui/` touches `egui::Style`.

use eframe::egui::{
    self,
    style::{Selection, WidgetVisuals, Widgets},
    Color32, CornerRadius, FontId, Margin, Shadow, Stroke, TextStyle, Visuals,
};

use super::{Typography, UiTheme};

/// Installs the theme for both egui light and dark modes and pins the mode of the palette, so the
/// window looks the same whatever the OS theme is.
pub fn install(ctx: &egui::Context, theme: &UiTheme) {
    let style = build(theme);
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style);
    ctx.set_theme(if theme.palette.is_dark() { egui::Theme::Dark } else { egui::Theme::Light });
}

/// Text sizes of a part of the window (the settings window has its own, see `for_settings`).
pub fn apply_typography(style: &mut egui::Style, t: &Typography) {
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(t.caption)),
        (TextStyle::Body, FontId::proportional(t.body)),
        (TextStyle::Button, FontId::proportional(t.body)),
        (TextStyle::Heading, FontId::proportional(t.heading)),
        (TextStyle::Monospace, FontId::monospace(t.mono)),
    ]
    .into();
}

pub fn build(theme: &UiTheme) -> egui::Style {
    let (p, s, t, g) = (&theme.palette, &theme.spacing, &theme.typography, &theme.geometry);
    let dark = p.is_dark();
    let mut style = egui::Style { visuals: if dark { Visuals::dark() } else { Visuals::light() }, ..Default::default() };

    apply_typography(&mut style, t);

    let sp = &mut style.spacing;
    sp.item_spacing = egui::vec2(s.sm, s.sm);
    sp.button_padding = egui::vec2(s.md, s.xs);
    sp.interact_size.y = g.control_default;
    sp.window_margin = Margin::same(points(s.lg));
    sp.menu_margin = Margin::same(points(s.sm));

    let control_radius = CornerRadius::same(radius(g.radius_control));
    let widget = |bg: Color32, stroke: Color32, fg: Color32| WidgetVisuals {
        bg_fill: bg,
        weak_bg_fill: bg,
        bg_stroke: Stroke::new(g.stroke, stroke),
        corner_radius: control_radius,
        fg_stroke: Stroke::new(g.stroke, fg),
        expansion: 0.0,
    };

    let v = &mut style.visuals;
    v.dark_mode = dark;
    v.override_text_color = None;
    v.weak_text_color = Some(p.faint);
    v.widgets = Widgets {
        noninteractive: widget(p.surface, p.border, p.text),
        inactive: widget(p.surface_raised, p.border, p.text),
        hovered: widget(p.surface_hover, p.border_strong, p.text),
        active: widget(p.accent_soft, p.accent, p.accent_hover),
        open: widget(p.surface_raised, p.border_strong, p.text),
    };
    // Selected items, text selection and focused text fields.
    v.selection = Selection { bg_fill: p.accent_soft, stroke: Stroke::new(g.stroke, p.accent) };
    v.text_cursor.stroke = Stroke::new(g.focus_stroke, p.accent);
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.accent;
    v.error_fg_color = p.danger;

    v.panel_fill = p.window;
    v.faint_bg_color = p.surface;
    v.extreme_bg_color = p.desktop;
    v.text_edit_bg_color = Some(p.desktop);
    v.code_bg_color = p.surface_raised;

    v.window_fill = p.surface_raised;
    v.window_stroke = Stroke::new(g.stroke, p.border);
    v.window_corner_radius = CornerRadius::same(radius(g.radius_panel));
    v.menu_corner_radius = control_radius;
    v.window_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: p.overlay.gamma_multiply(0.7) };
    v.popup_shadow = Shadow { offset: [0, 4], blur: 12, spread: 0, color: p.overlay.gamma_multiply(0.5) };

    style
}

/// Theme sizes are small positive constants; clamp into egui's integer fields.
fn points(x: f32) -> i8 {
    x.round().clamp(0.0, i8::MAX as f32) as i8
}

fn radius(x: f32) -> u8 {
    x.round().clamp(0.0, u8::MAX as f32) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::types::{ColorScheme, Rgb, ThemeColors};

    fn accent_override() -> ThemeColors {
        ThemeColors([("accent".to_owned(), Rgb { r: 0x4f, g: 0xc3, b: 0xf7 })].into())
    }

    #[test]
    fn default_style_is_dark_amber() {
        let theme = UiTheme::default();
        let style = build(&theme);
        assert!(style.visuals.dark_mode);
        assert_eq!(style.visuals.panel_fill, theme.palette.window);
        assert_eq!(style.visuals.widgets.noninteractive.fg_stroke.color, theme.palette.text);
        assert_eq!(style.visuals.selection.stroke.color, Color32::from_rgb(0xff, 0xb6, 0x42));
    }

    #[test]
    fn accent_override_reaches_every_accent_consumer() {
        let amber = build(&UiTheme::default());
        let theme = UiTheme::new(ColorScheme::Amber, &accent_override());
        let style = build(&theme);
        let accent = Color32::from_rgb(0x4f, 0xc3, 0xf7);
        let v = &style.visuals;
        // Focus / selection.
        assert_eq!(v.selection.stroke.color, accent);
        assert_eq!(v.text_cursor.stroke.color, accent);
        assert_eq!(v.hyperlink_color, accent);
        // Pressed state uses the derived companions.
        assert_eq!(v.widgets.active.bg_stroke.color, accent);
        assert_eq!(v.widgets.active.fg_stroke.color, theme.palette.accent_hover);
        assert_eq!(v.widgets.active.bg_fill, theme.palette.accent_soft);
        assert_eq!(v.selection.bg_fill, theme.palette.accent_soft);
        assert_ne!(v.selection.bg_fill, amber.visuals.selection.bg_fill);
        // Non-accent roles are unchanged.
        assert_eq!(v.panel_fill, amber.visuals.panel_fill);
        assert_eq!(v.widgets.inactive, amber.visuals.widgets.inactive);
    }

    #[test]
    fn control_height_constant_reaches_controls() {
        let mut theme = UiTheme::default();
        assert_eq!(build(&theme).spacing.interact_size.y, theme.geometry.control_default);
        theme.geometry.control_default = 52.0;
        assert_eq!(build(&theme).spacing.interact_size.y, 52.0);
    }

    #[test]
    fn size_conversion_clamps() {
        assert_eq!(points(16.0), 16);
        assert_eq!(points(-3.0), 0);
        assert_eq!(points(1000.0), i8::MAX);
        assert_eq!(radius(12.4), 12);
    }
}
