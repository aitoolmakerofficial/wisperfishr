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

pub const GREEN: Palette = palette([
    0x0d120f, 0x111813, 0x151f19, 0x1c2921, 0x24362b, 0x35503f, 0x4e755c, 0xe2f0e5, 0xa4bcaa, 0x809886,
    0x5ee08a, 0x86e9a7, 0x05200e, 0x1d3a27, 0xff7770, 0x341e1c, 0xa84e43, 0x8fd3c4, 0x080e0a, 0x3faa68,
]);

pub const BLUE: Palette = palette([
    0x0c1016, 0x10161e, 0x141c26, 0x1b2532, 0x233142, 0x33465e, 0x4b6788, 0xe3ebf5, 0xa3b2c4, 0x7f8ea2,
    0x4fb3ff, 0x7cc6ff, 0x04182b, 0x17304a, 0xff7770, 0x351e22, 0xa84e4b, 0x97c58b, 0x080b10, 0x3d8fd9,
]);

pub const MONO: Palette = palette([
    0x111111, 0x161616, 0x1c1c1c, 0x262626, 0x313131, 0x474747, 0x6a6a6a, 0xececec, 0xababab, 0x8a8a8a,
    0xe6e6e6, 0xffffff, 0x141414, 0x383838, 0xff7770, 0x321d1c, 0xa3504a, 0x97c58b, 0x0a0a0a, 0x9a9a9a,
]);

pub const CONTRAST: Palette = palette([
    0x000000, 0x050505, 0x0b0b0b, 0x171717, 0x262626, 0x8c8c8c, 0xd0d0d0, 0xffffff, 0xd6d6d6, 0xb0b0b0,
    0xffe500, 0xfff176, 0x000000, 0x3d3600, 0xff5c5c, 0x3a0d0d, 0xff5c5c, 0x5cff8a, 0x000000, 0xb3a000,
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
