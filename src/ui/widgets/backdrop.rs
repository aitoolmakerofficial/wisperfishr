//! The koi behind the transcript: `assets/brand/whisperfish-r-koi.svg` in the `illustration` color.

use std::sync::OnceLock;

use eframe::egui::{self, Color32, Rect, Ui};

use super::svg_texture;
use crate::ui::theme::Palette;

const SVG: &str = include_str!("../../../assets/brand/whisperfish-r-koi.svg");

const PLACEHOLDERS: [&str; 1] = ["#d99a3d"];

const RASTER_STEP: f32 = 64.0;

pub fn paint(ui: &Ui, rect: Rect, palette: &Palette) {
    static ASPECT: OnceLock<Option<f32>> = OnceLock::new();
    let Some(aspect) = *ASPECT.get_or_init(|| svg_texture::aspect(SVG)) else { return };
    if rect.width() < 1.0 || rect.height() < 1.0 {
        return;
    }
    let height = rect.height().min(rect.width() / aspect);
    let size = egui::vec2(height * aspect, height);
    let ppp = ui.ctx().pixels_per_point();
    let px_h = ((height * ppp / RASTER_STEP).ceil() * RASTER_STEP).max(RASTER_STEP);
    let px = [(px_h * aspect).round() as u32, px_h as u32];
    let Some(texture) = svg_texture::texture(ui.ctx(), "whisperfish-r-koi", SVG, &PLACEHOLDERS, &[palette.illustration], px)
    else {
        return;
    };
    let target = Rect::from_min_max(rect.max - size, rect.max);
    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    ui.painter().image(texture.id(), target, uv, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn koi_uses_its_placeholder_and_rasterizes() {
        assert!(SVG.to_ascii_lowercase().contains(PLACEHOLDERS[0]));
        let aspect = svg_texture::aspect(SVG).expect("koi parses");
        assert!(aspect > 1.0);
        let svg = svg_texture::recolor(SVG, &PLACEHOLDERS, &[Color32::RED]);
        assert!(!svg.to_ascii_lowercase().contains(PLACEHOLDERS[0]));
        let started = std::time::Instant::now();
        let image = svg_texture::rasterize(&svg, [(640.0 * aspect) as u32, 640]).expect("koi rasterizes");
        eprintln!("koi 640 px rasterized in {:?}", started.elapsed());
        assert!(image.pixels.iter().any(|c| c.a() > 0 && c.r() > c.g()));
    }
}
