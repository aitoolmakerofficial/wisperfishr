//! The WhisperFish R mark: `assets/brand/whisperfish-r-mark.svg` recolored from the theme.

use eframe::egui::{self, Color32, Rect, Ui};

use super::svg_texture;
use crate::ui::theme::Palette;

const SVG: &str = include_str!("../../../assets/brand/whisperfish-r-mark.svg");

const PLACEHOLDERS: [&str; 4] = ["#ffb642", "#ffc66b", "#44301a", "#211506"];

pub fn paint(ui: &Ui, rect: Rect, palette: &Palette) {
    let colors = [palette.accent, palette.accent_hover, palette.accent_soft, palette.accent_ink];
    let side = rect.width().min(rect.height());
    let px = (side * ui.ctx().pixels_per_point()).round().max(1.0) as u32;
    let Some(texture) = svg_texture::texture(ui.ctx(), "whisperfish-r-mark", SVG, &PLACEHOLDERS, &colors, [px, px])
    else {
        return;
    };
    let square = Rect::from_center_size(rect.center(), egui::vec2(side, side));
    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(texture.id(), square, uv, Color32::WHITE);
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
        let svg = svg_texture::recolor(SVG, &PLACEHOLDERS, &colors);
        let image = svg_texture::rasterize(&svg, [48, 48]).expect("mark rasterizes");
        assert_eq!(image.size, [48, 48]);
        assert!(image.pixels.iter().any(|c| c.a() > 0));
    }
}
