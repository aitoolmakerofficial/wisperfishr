//! SVG artwork recolored from the theme, rasterized with resvg and kept as a texture.

use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};
use resvg::{tiny_skia, usvg};

#[derive(Clone)]
struct Cached {
    colors: Vec<Color32>,
    texture: TextureHandle,
}

/// The texture of `svg` at `size` pixels, recolored; rasterized again only when the size or the
/// colors change.
pub fn texture(
    ctx: &egui::Context,
    name: &'static str,
    svg: &str,
    placeholders: &[&str],
    colors: &[Color32],
    size: [u32; 2],
) -> Option<TextureHandle> {
    let id = egui::Id::NULL.with((name, size));
    let cached: Option<Cached> = ctx.data(|d| d.get_temp(id));
    match cached {
        Some(c) if c.colors == colors => Some(c.texture),
        _ => {
            let image = rasterize(&recolor(svg, placeholders, colors), size)?;
            let texture = ctx.load_texture(name, image, TextureOptions::LINEAR);
            ctx.data_mut(|d| d.insert_temp(id, Cached { colors: colors.to_vec(), texture: texture.clone() }));
            Some(texture)
        }
    }
}

/// Width over height of the SVG's own size.
pub fn aspect(svg: &str) -> Option<f32> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
    Some(tree.size().width() / tree.size().height())
}

/// The SVG fitted into `size` pixels with its proportions kept, centered.
pub fn rasterize(svg: &str, size: [u32; 2]) -> Option<ColorImage> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(size[0], size[1])?;
    let (w, h) = (tree.size().width(), tree.size().height());
    let scale = (size[0] as f32 / w).min(size[1] as f32 / h);
    let dx = (size[0] as f32 - w * scale) / 2.0;
    let dy = (size[1] as f32 - h * scale) / 2.0;
    let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Some(ColorImage::from_rgba_premultiplied([size[0] as usize, size[1] as usize], pixmap.data()))
}

/// One pass, so a theme color equal to another placeholder is not replaced twice.
pub fn recolor(svg: &str, placeholders: &[&str], colors: &[Color32]) -> String {
    let hex: Vec<String> = colors.iter().map(|c| format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())).collect();
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(pos) = rest.find('#') {
        out.push_str(&rest[..pos]);
        rest = &rest[pos..];
        match placeholders.iter().position(|p| rest.len() >= p.len() && rest[..p.len()].eq_ignore_ascii_case(p)) {
            Some(i) => {
                out.push_str(&hex[i]);
                rest = &rest[placeholders[i].len()..];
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
    fn recolor_replaces_each_placeholder_once() {
        let placeholders = ["#ffb642", "#ffc66b", "#44301a", "#211506"];
        let amber = [
            Color32::from_rgb(0xff, 0xc6, 0x6b),
            Color32::from_rgb(0x44, 0x30, 0x1a),
            Color32::from_rgb(0x21, 0x15, 0x06),
            Color32::from_rgb(0x01, 0x02, 0x03),
        ];
        let out = recolor("#ffb642 #ffc66b #44301a #211506 url(#field)", &placeholders, &amber);
        assert_eq!(out, "#ffc66b #44301a #211506 #010203 url(#field)");
    }
}
