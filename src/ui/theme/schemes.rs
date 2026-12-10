//! Palettes of the non-default color schemes; Amber lives in `amber.rs`.

use eframe::egui::Color32;

use super::Palette;

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// Roles in `Palette` field order.
const fn palette(c: [u32; 20]) -> Palette {
    Palette {
        desktop: hex(c[0]),
        window: hex(c[1]),
        surface: hex(c[2]),
        surface_raised: hex(c[3]),
        surface_hover: hex(c[4]),
        border: hex(c[5]),
        border_strong: hex(c[6]),
        text: hex(c[7]),
        muted: hex(c[8]),
        faint: hex(c[9]),
        accent: hex(c[10]),
        accent_hover: hex(c[11]),
        accent_ink: hex(c[12]),
        accent_soft: hex(c[13]),
        danger: hex(c[14]),
        danger_soft: hex(c[15]),
        danger_border: hex(c[16]),
        success: hex(c[17]),
        overlay: hex(c[18]),
        illustration: hex(c[19]),
    }
}

pub const GRAPHITE: Palette = palette([
    0x111214, 0x16171a, 0x1d1f23, 0x25282e, 0x2f333b, 0x3c414b, 0x555c6a, 0xedeeef, 0xa1a6b0, 0x7c828d,
    0x6c8cff, 0x8ca6ff, 0x0d1326, 0x1e2742, 0xf87171, 0x361d20, 0xa34247, 0x7dd39e, 0x0b0c0e, 0x5b76d6,
]);

pub const WARM_PAPER: Palette = palette([
    0xeae4d8, 0xf3eee3, 0xfaf7f0, 0xffffff, 0xede6d8, 0xd4c9b5, 0xb5a489, 0x29231c, 0x6b6052, 0x8c806f,
    0xb85014, 0x9e430e, 0xfffbf5, 0xf2dfd0, 0xc43e38, 0xf7e0de, 0xd98782, 0x3d7a47, 0x211b14, 0xc97b32,
]);

pub const CLEAN_LIGHT: Palette = palette([
    0xe6e8ec, 0xf2f4f7, 0xf9fafb, 0xffffff, 0xe9ecf0, 0xd1d5db, 0x9ca3af, 0x18181b, 0x52525b, 0x71717a,
    0x2563eb, 0x1d4ed8, 0xffffff, 0xdbeafe, 0xdc2626, 0xfee2e2, 0xfca5a5, 0x16a34a, 0x111827, 0x3b82f6,
]);

pub const HIGH_CONTRAST: Palette = palette([
    0x000000, 0x000000, 0x0a0a0a, 0x141414, 0x242424, 0x8a8a8a, 0xffffff, 0xffffff, 0xd4d4d4, 0xa8a8a8,
    0xffd60a, 0xffe55c, 0x000000, 0x383000, 0xff5252, 0x3b0a0a, 0xff5252, 0x4ade80, 0x000000, 0xffd60a,
]);

#[cfg(test)]
mod tests {
    use crate::core::types::ColorScheme;
    use crate::ui::theme::palette;

    fn luminance(c: eframe::egui::Color32) -> f32 {
        let lin = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    }

    fn contrast(a: eframe::egui::Color32, b: eframe::egui::Color32) -> f32 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn every_scheme_is_readable_and_distinct() {
        for sc in ColorScheme::ALL {
            let p = palette(sc);
            assert!(contrast(p.text, p.window) >= 7.0, "{sc:?} text");
            assert!(contrast(p.muted, p.surface) >= 4.5, "{sc:?} muted");
            assert!(contrast(p.accent_ink, p.accent) >= 4.5, "{sc:?} accent ink");
            assert!(contrast(p.accent, p.window) >= 3.0, "{sc:?} accent");
            assert_ne!(p.danger, p.success, "{sc:?}");
        }
        for (i, a) in ColorScheme::ALL.iter().enumerate() {
            for b in &ColorScheme::ALL[i + 1..] {
                assert_ne!(palette(*a).accent, palette(*b).accent, "{a:?} {b:?}");
            }
        }
    }
}
