//! Fit checks. Parts are simple boxes and cylinders, so these are a guide,
//! not a substitute for a 3D model.

use crate::export::{panel_rect, sheet_shape, to_sheet};
use crate::model::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Warning,
    Error,
}

#[derive(Clone, Debug)]
pub struct Issue {
    pub severity: Severity,
    pub message: String,
    pub items: Vec<usize>,
    /// Text labels involved.
    pub labels: Vec<usize>,
}

/// Overlap depth of two shapes (positive = overlapping, negative = gap).
pub fn overlap(a: Shape, ac: (f64, f64), b: Shape, bc: (f64, f64)) -> f64 {
    use Shape::*;
    let (dx, dy) = ((ac.0 - bc.0).abs(), (ac.1 - bc.1).abs());
    match (a, b) {
        (Circle { d: d1 }, Circle { d: d2 }) => (d1 + d2) / 2.0 - dx.hypot(dy),
        (Rect { w: w1, h: h1 }, Rect { w: w2, h: h2 }) => {
            let (ox, oy) = ((w1 + w2) / 2.0 - dx, (h1 + h2) / 2.0 - dy);
            if ox < 0.0 || oy < 0.0 {
                -(-ox).max(0.0).hypot((-oy).max(0.0))
            } else {
                ox.min(oy)
            }
        }
        (Circle { d }, Rect { w, h }) | (Rect { w, h }, Circle { d }) => {
            let (ex, ey) = (dx - w / 2.0, dy - h / 2.0);
            if ex <= 0.0 && ey <= 0.0 {
                d / 2.0 + (-ex).min(-ey)
            } else {
                d / 2.0 - ex.max(0.0).hypot(ey.max(0.0))
            }
        }
    }
}

/// Axis-aligned box inside the enclosure; z is depth from the outer face.
#[derive(Clone, Copy, Debug)]
pub struct Box3 {
    pub x: (f64, f64),
    pub y: (f64, f64),
    pub z: (f64, f64),
}

impl Box3 {
    fn hits(&self, o: &Box3) -> bool {
        let f = |a: (f64, f64), b: (f64, f64)| a.0 < b.1 - 0.01 && b.0 < a.1 - 0.01;
        f(self.x, o.x) && f(self.y, o.y) && f(self.z, o.z)
    }
}

pub fn volume(e: &Enclosure, it: &Item) -> Box3 {
    let (w, h) = it.body().size();
    let (u, v) = it.body_centre();
    let (ix, iy) = e.inner_half();
    let span = |c: f64, s: f64| (c - s / 2.0, c + s / 2.0);
    let d = it.part.depth;
    match it.face {
        Face::Front => Box3 { x: span(u, w), y: span(v, h), z: (e.wall, e.wall + d) },
        Face::Top => Box3 { x: span(u, w), y: (-iy, -iy + d), z: span(v, h) },
        Face::Bottom => Box3 { x: span(u, w), y: (iy - d, iy), z: span(v, h) },
        Face::Left => Box3 { x: (-ix, -ix + d), y: span(u, w), z: span(v, h) },
        Face::Right => Box3 { x: (ix - d, ix), y: span(u, w), z: span(v, h) },
    }
}

/// Corner boss footprints in face coordinates.
pub fn bosses(e: &Enclosure) -> Vec<(Shape, (f64, f64))> {
    let (ix, iy) = e.inner_half();
    let s = Shape::Rect { w: e.boss, h: e.boss };
    let (x, y) = (ix - e.boss / 2.0, iy - e.boss / 2.0);
    if e.boss <= 0.0 {
        return vec![];
    }
    vec![(s, (-x, -y)), (s, (x, -y)), (s, (-x, y)), (s, (x, y))]
}

const MIN_WEB: f64 = 1.5;
const PCB_THICKNESS: f64 = 1.6;

pub fn check(p: &Project) -> Vec<Issue> {
    let e = &p.enclosure;
    let mut out = Vec::new();
    let mut add = |severity, message: String, items: Vec<usize>| out.push(Issue { severity, message, items, labels: vec![] });
    use Severity::*;
    let (ix, iy) = e.inner_half();
    let eps = 0.01;

    for (i, it) in p.items.iter().enumerate() {
        let n = &it.label;
        let b = volume(e, it);
        if b.x.0 < -ix - eps || b.x.1 > ix + eps || b.y.0 < -iy - eps || b.y.1 > iy + eps {
            add(Error, format!("{n}: body does not fit between the walls"), vec![i]);
        }
        if b.z.1 > e.depth + eps {
            add(Error, format!("{n}: reaches {:.1} mm past the open rim", b.z.1 - e.depth), vec![i]);
        }
        if b.z.0 < e.wall - eps {
            add(Error, format!("{n}: body fouls the inside of the drilled face"), vec![i]);
        }
        let corner = bosses(e).iter().any(|(s, c)| {
            if it.face == Face::Front {
                overlap(it.body(), it.body_centre(), *s, *c) > eps
            } else {
                let half = s.size().0 / 2.0;
                b.hits(&Box3 { x: (c.0 - half, c.0 + half), y: (c.1 - half, c.1 + half), z: (e.wall, e.depth) })
            }
        });
        if corner {
            add(Error, format!("{n}: clashes with a corner screw boss"), vec![i]);
        }
        // Hole must sit inside its panel with some metal around it.
        let (hw, hh) = it.hole().grown(p.hole_allowance).size();
        let (ulim, vmin, vmax) = match it.face {
            Face::Front => (e.width / 2.0, -e.length / 2.0, e.length / 2.0),
            Face::Top | Face::Bottom => (e.width / 2.0, 0.0, e.depth),
            _ => (e.length / 2.0, 0.0, e.depth),
        };
        if it.u.abs() + hw / 2.0 > ulim - 1.0 || it.v - hh / 2.0 < vmin + 1.0 || it.v + hh / 2.0 > vmax - 1.0 {
            add(Error, format!("{n}: hole is off the panel or within 1 mm of its edge"), vec![i]);
        }
    }

    for i in 0..p.items.len() {
        for j in i + 1..p.items.len() {
            let (a, b) = (&p.items[i], &p.items[j]);
            let pair = format!("{} and {}", a.label, b.label);
            if a.face == b.face {
                if overlap(a.body(), a.body_centre(), b.body(), b.body_centre()) > eps {
                    add(Error, format!("{pair}: bodies overlap"), vec![i, j]);
                }
                let gap = -overlap(a.hole().grown(p.hole_allowance), (a.u, a.v), b.hole().grown(p.hole_allowance), (b.u, b.v));
                if gap < MIN_WEB {
                    add(Warning, format!("{pair}: less than {MIN_WEB} mm of metal between holes"), vec![i, j]);
                }
                if let (Face::Front, Some(k1), Some(k2)) = (a.face, a.part.knob, b.part.knob) {
                    if overlap(Shape::Circle { d: k1 }, (a.u, a.v), Shape::Circle { d: k2 }, (b.u, b.v)) > eps {
                        add(Warning, format!("{pair}: knobs or caps touch"), vec![i, j]);
                    }
                } else if a.face == Face::Front {
                    let cover = |k: &Item, o: &Item| {
                        k.part.knob.is_some_and(|d| overlap(Shape::Circle { d }, (k.u, k.v), o.hole(), (o.u, o.v)) > eps)
                    };
                    if cover(a, b) || cover(b, a) {
                        add(Warning, format!("{pair}: a knob covers the neighbouring hole"), vec![i, j]);
                    }
                }
            } else if volume(e, a).hits(&volume(e, b)) {
                add(Error, format!("{pair}: collide inside the box"), vec![i, j]);
            }
        }
    }

    let mut heights: Vec<(f64, usize)> = p
        .items
        .iter()
        .enumerate()
        .filter(|(_, it)| it.part.board && it.face == Face::Front)
        .filter_map(|(i, it)| it.part.standoff.map(|s| (s, i)))
        .collect();
    heights.sort_by(|a, b| a.0.total_cmp(&b.0));
    if let (Some(lo), Some(hi)) = (heights.first().copied(), heights.last().copied()) {
        if hi.0 - lo.0 > 0.5 {
            let m = format!(
                "Board standoffs differ: {} needs {:.1} mm, {} needs {:.1} mm",
                p.items[lo.1].label, lo.0, p.items[hi.1].label, hi.0
            );
            add(Warning, m, vec![lo.1, hi.1]);
        }
    }

    if let Some(pcb) = p.pcb {
        let shape = Shape::Rect { w: pcb.width, h: pcb.length };
        let c = (pcb.x, pcb.y);
        if pcb.x.abs() + pcb.width / 2.0 > ix + eps || pcb.y.abs() + pcb.length / 2.0 > iy + eps {
            add(Error, "PCB outline does not fit between the walls".into(), vec![]);
        }
        if let Some((w, l)) = e.pcb_max {
            if pcb.width > w + eps || pcb.length > l + eps {
                add(Warning, format!("PCB is bigger than Hammond's maximum for this box ({w} × {l} mm)"), vec![]);
            }
        }
        if bosses(e).iter().any(|(s, bc)| overlap(shape, c, *s, *bc) > eps) {
            add(Warning, "PCB outline needs notches for the corner bosses".into(), vec![]);
        }
        let board_z = heights.first().map(|h| e.wall + h.0);
        for (i, it) in p.items.iter().enumerate() {
            if it.part.board && it.face == Face::Front {
                if (it.u - pcb.x).abs() > pcb.width / 2.0 || (it.v - pcb.y).abs() > pcb.length / 2.0 {
                    add(Warning, format!("{}: board-mounted but outside the PCB outline", it.label), vec![i]);
                }
            } else if let Some(z) = board_z {
                let slab = Box3 {
                    x: (pcb.x - pcb.width / 2.0, pcb.x + pcb.width / 2.0),
                    y: (pcb.y - pcb.length / 2.0, pcb.y + pcb.length / 2.0),
                    z: (z, z + PCB_THICKNESS),
                };
                if volume(e, it).hits(&slab) {
                    add(Warning, format!("{}: passes through the PCB (cut-out needed)", it.label), vec![i]);
                }
            }
        }
    }
    if p.text.show {
        for (n, t) in p.labels.iter().enumerate() {
            let name = format!("Text \"{}\"", t.text);
            let c = to_sheet(e, t.face, t.u, t.v);
            let (w, h) = t.sheet_extent();
            let boxed = Shape::Rect { w, h };
            let (pc, pw, ph) = panel_rect(e, t.face);
            if (c.0 - pc.0).abs() + w / 2.0 > pw / 2.0 + eps || (c.1 - pc.1).abs() + h / 2.0 > ph / 2.0 + eps {
                out.push(Issue { severity: Warning, message: format!("{name} sticks out past the edge of its panel"), items: vec![], labels: vec![n] });
            }
            for (i, it) in p.items.iter().enumerate().filter(|(_, it)| it.face == t.face) {
                let at = to_sheet(e, it.face, it.u, it.v);
                let hole = sheet_shape(it.face, it.hole().grown(p.hole_allowance));
                let knob = it.part.knob.map(|d| Shape::Circle { d });
                if overlap(boxed, c, hole, at) > eps {
                    out.push(Issue { severity: Warning, message: format!("{name} runs into the hole for {}", it.label), items: vec![i], labels: vec![n] });
                } else if knob.is_some_and(|k| overlap(boxed, c, k, at) > eps) {
                    out.push(Issue { severity: Warning, message: format!("{name} is under the knob of {}", it.label), items: vec![i], labels: vec![n] });
                }
            }
        }
    }
    out.sort_by(|a, b| b.severity.cmp(&a.severity));
    out
}
