//! Renders the artwork overlay to a texture.

use eframe::egui;
use resvg::{tiny_skia, usvg};
use std::hash::{Hash, Hasher};
use stompforge::model::Artwork;
use stompforge::raster::Renderer;

#[derive(Default)]
pub struct ArtCache {
    pub renderer: Renderer,
    tree: Option<(u64, usvg::Tree)>,
    texture: Option<(u64, u32, egui::TextureHandle)>,
}

fn key(svg: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    svg.hash(&mut h);
    h.finish()
}

impl ArtCache {
    /// Natural size in millimetres (SVG user units are 96 per inch).
    pub fn natural_size(&mut self, svg: &str) -> Result<(f64, f64), String> {
        let size = self.renderer.parse(svg)?.size();
        Ok((size.width() as f64 * 25.4 / 96.0, size.height() as f64 * 25.4 / 96.0))
    }

    /// A texture about `px` pixels wide, re-rendered only when the size has
    /// changed noticeably.
    pub fn texture(&mut self, ctx: &egui::Context, art: &Artwork, px: f32) -> Option<egui::TextureId> {
        let k = key(&art.svg);
        let crop_key = art.crop.map_or(0, |c| (c.0 + 3.0 * c.1 + 5.0 * c.2 + 7.0 * c.3).to_bits());
        let shown = k.wrapping_add(art.turns as u64 * 0x9e37_79b9).wrapping_add(crop_key);
        let largest = ctx.input(|i| i.max_texture_side).min(4096) as f64;
        let px = (px as f64).clamp(16.0, largest / art.aspect.max(1.0)) as u32;
        if let Some((tk, w, t)) = &self.texture {
            if *tk == shown && (px as f32 / *w as f32 - 1.0).abs() < 0.25 {
                return Some(t.id());
            }
        }
        if self.tree.as_ref().is_none_or(|t| t.0 != k) {
            self.tree = Some((k, self.renderer.parse(&art.svg).ok()?));
        }
        let tree = &self.tree.as_ref()?.1;
        let height = ((px as f64 * art.aspect).round() as u32).max(1);
        let mut pixmap = tiny_skia::Pixmap::new(px, height)?;
        // Width as drawn, before any turning.
        let flat = if art.turns % 2 == 1 { height } else { px } as f32;
        let (sx, sy, sw, sh) = art.source((tree.size().width() as f64, tree.size().height() as f64));
        let scale = flat / sw as f32;
        let place = tiny_skia::Transform::from_translate(px as f32 / 2.0, height as f32 / 2.0)
            .pre_rotate(90.0 * (art.turns % 4) as f32)
            .pre_scale(scale, scale)
            .pre_translate(-(sx + sw / 2.0) as f32, -(sy + sh / 2.0) as f32);
        resvg::render(tree, place, &mut pixmap.as_mut());
        let image = egui::ColorImage::from_rgba_premultiplied([px as usize, height as usize], pixmap.data());
        let texture = ctx.load_texture("artwork", image, egui::TextureOptions::LINEAR);
        let id = texture.id();
        self.texture = Some((shown, px, texture));
        Some(id)
    }
}
