//! The WhisperFish R mark: `assets/brand/whisperfish-r-mark.svg` recolored from the theme.

use eframe::egui::{self, Color32, ColorImage, Rect, TextureHandle, TextureOptions, Ui};
use resvg::{tiny_skia, usvg};

use crate::ui::theme::Palette;

const SVG: &str = include_str!("../../../assets/brand/whisperfish-r-mark.svg");

const PLACEHOLDERS: [&str; 4] = ["#ffb642", "#ffc66b", "#44301a", "#211506"];

#[derive(Clone)]
struct Cached {
    colors: [Color32; 4],
    texture: TextureHandle,
}

pub fn paint(ui: &Ui, rect: Rect, palette: &Palette) {
    let colors = [palette.accent, palette.accent_hover, palette.accent_soft, palette.accent_ink];
    let side = rect.width().min(rect.height());
    let px = (side * ui.ctx().pixels_per_point()).round().max(1.0) as u32;
    let id = egui::Id::NULL.with(("whisperfish-r-mark", px));
    let cached: Option<Cached> = ui.ctx().data(|d| d.get_temp(id));
    let texture = match cached {
        Some(c) if c.colors == colors => c.texture,
        _ => {
            let Some(image) = rasterize(px, &colors) else { return };
            let texture = ui.ctx().load_texture("whisperfish-r-mark", image, TextureOptions::LINEAR);
            ui.ctx().data_mut(|d| d.insert_temp(id, Cached { colors, texture: texture.clone() }));
            texture
        }
    };
    let square = Rect::from_center_size(rect.center(), egui::vec2(side, side));
    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(texture.id(), square, uv, Color32::WHITE);
}

fn rasterize(px: u32, colors: &[Color32; 4]) -> Option<ColorImage> {
    let svg = recolor(SVG, colors);
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(px, px)?;
    let scale = px as f32 / tree.size().width().max(tree.size().height());
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Some(ColorImage::from_rgba_premultiplied([px as usize, px as usize], pixmap.data()))
}

/// One pass, so a theme color equal to another placeholder is not replaced twice.
fn recolor(svg: &str, colors: &[Color32; 4]) -> String {
    let hex: Vec<String> = colors.iter().map(|c| format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())).collect();
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(pos) = rest.find('#') {
        out.push_str(&rest[..pos]);
        rest = &rest[pos..];
        match PLACEHOLDERS.iter().position(|p| rest.len() >= p.len() && rest[..p.len()].eq_ignore_ascii_case(p)) {
            Some(i) => {
                out.push_str(&hex[i]);
                rest = &rest[PLACEHOLDERS[i].len()..];
            }
            None => {
                out.push('#');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_uses_every_placeholder_and_rasterizes() {
        for p in PLACEHOLDERS {
            assert!(SVG.contains(p), "{p} missing from the mark");
        }
        let colors = [Color32::RED, Color32::GREEN, Color32::BLUE, Color32::BLACK];
        let image = rasterize(48, &colors).expect("mark rasterizes");
        assert_eq!(image.size, [48, 48]);
        assert!(image.pixels.iter().any(|c| c.a() > 0));
    }

    #[test]
    fn recolor_replaces_each_placeholder_once() {
        let amber = [
            Color32::from_rgb(0xff, 0xc6, 0x6b),
            Color32::from_rgb(0x44, 0x30, 0x1a),
            Color32::from_rgb(0x21, 0x15, 0x06),
            Color32::from_rgb(0x01, 0x02, 0x03),
        ];
        let out = recolor("#ffb642 #ffc66b #44301a #211506 url(#field)", &amber);
        assert_eq!(out, "#ffc66b #44301a #211506 #010203 url(#field)");
    }
}
