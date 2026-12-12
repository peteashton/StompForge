//! Renders the artwork overlay to a texture.

use eframe::egui;
use resvg::{tiny_skia, usvg};
use std::hash::{Hash, Hasher};
use stompforge::model::Artwork;

#[derive(Default)]
pub struct ArtCache {
    /// Installed fonts, loaded when some artwork first uses text.
    fonts: Option<usvg::FontdbResolver>,
    tree: Option<(u64, usvg::Tree)>,
    texture: Option<(u64, u32, egui::TextureHandle)>,
}

fn key(svg: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    svg.hash(&mut h);
    h.finish()
}

impl ArtCache {
    fn parse(&mut self, svg: &str) -> Result<usvg::Tree, String> {
        let font = self.fonts.get_or_insert_with(usvg::FontdbResolver::system);
        let resolvers = usvg::Resolvers {
            // Never read other files on the artwork's say-so.
            image_href: usvg::ImageHrefResolver { resolve_string: Box::new(|_, _, _| None), ..Default::default() },
            font,
        };
        usvg::Tree::from_str(svg, &usvg::Options::default(), &resolvers).map_err(|e| e.to_string())
    }

    /// Natural size in millimetres (SVG user units are 96 per inch).
    pub fn natural_size(&mut self, svg: &str) -> Result<(f64, f64), String> {
        let size = self.parse(svg)?.size();
        Ok((size.width() as f64 * 25.4 / 96.0, size.height() as f64 * 25.4 / 96.0))
    }

    /// A texture about `px` pixels wide, re-rendered only when the size has
    /// changed noticeably.
    pub fn texture(&mut self, ctx: &egui::Context, art: &Artwork, px: f32) -> Option<egui::TextureId> {
        let k = key(&art.svg);
        let largest = ctx.input(|i| i.max_texture_side).min(4096) as f64;
        let px = (px as f64).clamp(16.0, largest / art.aspect.max(1.0)) as u32;
        if let Some((tk, w, t)) = &self.texture {
            if *tk == k && (px as f32 / *w as f32 - 1.0).abs() < 0.25 {
                return Some(t.id());
            }
        }
        if self.tree.as_ref().is_none_or(|t| t.0 != k) {
            self.tree = Some((k, self.parse(&art.svg).ok()?));
        }
        let tree = &self.tree.as_ref()?.1;
        let scale = px as f32 / tree.size().width();
        let height = ((tree.size().height() * scale).round() as u32).max(1);
        let mut pixmap = tiny_skia::Pixmap::new(px, height)?;
        resvg::render(tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
        let image = egui::ColorImage::from_rgba_premultiplied([px as usize, height as usize], pixmap.data());
        let texture = ctx.load_texture("artwork", image, egui::TextureOptions::LINEAR);
        let id = texture.id();
        self.texture = Some((k, px, texture));
        Some(id)
    }
}
