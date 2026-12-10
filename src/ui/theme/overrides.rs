//! Partial color overrides → full palette.
//!
//! Overridden roles replace the default. When `accent` (or `danger`) is overridden without its
//! companion roles, the companions are derived from it, so one line in `theme.toml` recolors
//! hover, pressed and selection states consistently.

use eframe::egui::Color32;

use crate::core::types::{Rgb, ThemeColors};

use super::Palette;

/// Mix of the window color toward the accent for soft backgrounds.
const SOFT: f32 = 0.18;
/// Mix of the accent toward white for its hover state.
const HOVER: f32 = 0.22;
/// Mix of the window color toward danger for the danger border.
const DANGER_BORDER: f32 = 0.58;
/// Mix of the window color toward danger for the danger background.
const DANGER_SOFT: f32 = 0.12;

pub fn apply(p: &mut Palette, overrides: &ThemeColors) {
    for (role, rgb) in &overrides.0 {
        // Roles are validated when theme.toml is read; anything unknown is ignored here.
        if let Some(slot) = slot(p, role) {
            *slot = color(*rgb);
        }
    }
    let given = |role: &str| overrides.0.contains_key(role);
    if given("accent") {
        if !given("accent-hover") {
            p.accent_hover = mix(p.accent, Color32::WHITE, HOVER);
        }
        if !given("accent-soft") {
            p.accent_soft = mix(p.window, p.accent, SOFT);
        }
    }
    if given("danger") {
        if !given("danger-border") {
            p.danger_border = mix(p.window, p.danger, DANGER_BORDER);
        }
        if !given("danger-soft") {
            p.danger_soft = mix(p.window, p.danger, DANGER_SOFT);
        }
    }
}

fn color(c: Rgb) -> Color32 {
    Color32::from_rgb(c.r, c.g, c.b)
}

/// Straight sRGB mix: `t = 0` → `a`, `t = 1` → `b`.
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let ch = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
}

fn slot<'a>(p: &'a mut Palette, role: &str) -> Option<&'a mut Color32> {
    Some(match role {
        "desktop" => &mut p.desktop,
        "window" => &mut p.window,
        "surface" => &mut p.surface,
        "surface-raised" => &mut p.surface_raised,
        "surface-hover" => &mut p.surface_hover,
        "border" => &mut p.border,
        "border-strong" => &mut p.border_strong,
        "text" => &mut p.text,
        "muted" => &mut p.muted,
        "faint" => &mut p.faint,
        "accent" => &mut p.accent,
        "accent-hover" => &mut p.accent_hover,
        "accent-ink" => &mut p.accent_ink,
        "accent-soft" => &mut p.accent_soft,
        "danger" => &mut p.danger,
        "danger-soft" => &mut p.danger_soft,
        "danger-border" => &mut p.danger_border,
        "success" => &mut p.success,
        "overlay" => &mut p.overlay,
        "illustration" => &mut p.illustration,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::types::{ColorScheme, THEME_COLOR_ROLES};
    use crate::ui::theme::UiTheme;

    fn overrides(pairs: &[(&str, &str)]) -> ThemeColors {
        ThemeColors(
            pairs
                .iter()
                .map(|(role, hex)| ((*role).to_owned(), Rgb::from_hex(hex).unwrap()))
                .collect(),
        )
    }

    #[test]
    fn every_core_role_has_a_palette_slot() {
        let mut p = UiTheme::default().palette;
        for role in THEME_COLOR_ROLES {
            assert!(slot(&mut p, role).is_some(), "{role}");
        }
    }

    #[test]
    fn partial_override_keeps_the_rest_of_the_default() {
        let amber = UiTheme::default();
        let t = UiTheme::new(ColorScheme::Amber, &overrides(&[("text", "#ffffff")]));
        assert_eq!(t.palette.text, Color32::WHITE);
        assert_eq!(Palette { text: amber.palette.text, ..t.palette }, amber.palette);
        assert_eq!(t.geometry, amber.geometry);
    }

    #[test]
    fn accent_override_derives_companion_roles() {
        let amber = UiTheme::default().palette;
        let p = UiTheme::new(ColorScheme::Amber, &overrides(&[("accent", "#4fc3f7")])).palette;
        assert_eq!(p.accent, Color32::from_rgb(0x4f, 0xc3, 0xf7));
        assert_ne!(p.accent_hover, amber.accent_hover);
        assert_ne!(p.accent_soft, amber.accent_soft);
        // Hover is lighter than the accent; soft sits between the window and the accent.
        assert!(p.accent_hover.r() > p.accent.r() && p.accent_hover.g() > p.accent.g());
        assert!(p.accent_soft.b() > p.window.b() && p.accent_soft.b() < p.accent.b());

        // Explicit companions win over derivation.
        let p = UiTheme::new(ColorScheme::Amber, &overrides(&[("accent", "#4fc3f7"), ("accent-hover", "#000000")])).palette;
        assert_eq!(p.accent_hover, Color32::BLACK);
    }

    #[test]
    fn danger_override_derives_companion_roles() {
        let amber = UiTheme::default().palette;
        let p = UiTheme::new(ColorScheme::Amber, &overrides(&[("danger", "#ff00ff")])).palette;
        assert_ne!(p.danger_border, amber.danger_border);
        assert_ne!(p.danger_soft, amber.danger_soft);
    }

    #[test]
    fn mix_endpoints() {
        let (a, b) = (Color32::from_rgb(10, 20, 30), Color32::from_rgb(200, 100, 0));
        assert_eq!(mix(a, b, 0.0), a);
        assert_eq!(mix(a, b, 1.0), b);
    }
}
