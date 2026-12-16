//! Turning SVG (artwork and the app icon) into pixels.

use crate::draw::Image;
use crate::model::Artwork;
use resvg::{tiny_skia, usvg};

#[derive(Default)]
pub struct Renderer {
    /// Installed fonts, loaded when first needed.
    fonts: Option<usvg::FontdbResolver>,
}

impl Renderer {
    pub fn parse(&mut self, svg: &str) -> Result<usvg::Tree, String> {
        let font = self.fonts.get_or_insert_with(usvg::FontdbResolver::system);
        let resolvers = usvg::Resolvers {
            // Never read other files on the artwork's say-so.
            image_href: usvg::ImageHrefResolver { resolve_string: Box::new(|_, _, _| None), ..Default::default() },
            font,
        };
        usvg::Tree::from_str(svg, &usvg::Options::default(), &resolvers).map_err(|e| e.to_string())
    }

    /// The box round everything drawn in the SVG, in its own units.
    pub fn content_box(&mut self, svg: &str) -> Option<(f64, f64, f64, f64)> {
        let tree = self.parse(svg).ok()?;
        let b = tree.root().abs_stroke_bounding_box()?;
        let (w, h) = (b.width() as f64, b.height() as f64);
        (w > 0.0 && h > 0.0).then_some((b.x() as f64, b.y() as f64, w, h))
    }

    /// The whole picture's size in its own units.
    pub fn whole_size(&mut self, svg: &str) -> Option<(f64, f64)> {
        let s = self.parse(svg).ok()?.size();
        Some((s.width() as f64, s.height() as f64))
    }

    /// The artwork as it sits on a face of `w` by `l` mm, on white paper,
    /// faded to its opacity and trimmed to the face.
    pub fn face(&mut self, art: &Artwork, w: f64, l: f64) -> Option<Image> {
        const PX_PER_MM: f64 = 300.0 / 25.4;
        let tree = self.parse(&art.svg).ok()?;
        let (pw, ph) = ((w * PX_PER_MM).round() as u32, (l * PX_PER_MM).round() as u32);
        let mut pixmap = tiny_skia::Pixmap::new(pw, ph)?;
        let (cx, cy) = ((art.x + w / 2.0) * PX_PER_MM, (art.y + l / 2.0) * PX_PER_MM);
        // Width as drawn, before any turning.
        let (sx, sy, sw, _) = art.source((tree.size().width() as f64, tree.size().height() as f64));
        let flat = if art.turns % 2 == 1 { art.height() } else { art.width };
        let scale = flat * PX_PER_MM / sw;
        let place = tiny_skia::Transform::from_translate(cx as f32, cy as f32)
            .pre_rotate(90.0 * (art.turns % 4) as f32)
            .pre_scale(scale as f32, scale as f32)
            .pre_translate(-(sx + sw / 2.0) as f32, -(sy + art.source((tree.size().width() as f64, tree.size().height() as f64)).3 / 2.0) as f32);
        resvg::render(&tree, place, &mut pixmap.as_mut());
        let fade = art.opacity.clamp(0.0, 1.0);
        let rgb = pixmap
            .pixels()
            .iter()
            .flat_map(|p| {
                let paper = 255.0 * (1.0 - fade * p.alpha() as f64 / 255.0);
                [p.red(), p.green(), p.blue()].map(|c| (c as f64 * fade + paper).round().min(255.0) as u8)
            })
            .collect();
        Some(Image { at: (-w / 2.0, -l / 2.0), size: (w, l), pixels: (pw, ph), rgb })
    }
}

/// A square SVG as straight (not premultiplied) RGBA.
pub fn square_rgba(svg: &str, px: u32) -> Option<Vec<u8>> {
    let tree = Renderer::default().parse(svg).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(px, px)?;
    let k = px as f32 / tree.size().width();
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut pixmap.as_mut());
    Some(pixmap.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect())
}
