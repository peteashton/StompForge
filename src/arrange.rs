//! Editing operations: snapping, aligning, distributing and resizing.
//! "X" and "Y" always mean across and down the screen (the unfolded sheet),
//! so the commands behave the same way on every panel.

use crate::export::{from_sheet, to_sheet};
use crate::model::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Enclosure,
    Pcb,
    Item(usize),
}

/// A line that a dragged centre can snap to, in sheet coordinates.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub axis: Axis,
    pub at: f64,
    pub source: Source,
}

/// Centre lines of the panel and PCB, and centres of the other parts on the
/// same panel. On a side panel, parts on the opposite side count too, so that
/// e.g. jacks can be matched up. `moving` parts are not targets.
pub fn targets(p: &Project, face: Face, moving: &[usize]) -> Vec<Target> {
    let e = &p.enclosure;
    let mid = match face {
        Face::Front => (0.0, 0.0),
        _ => to_sheet(e, face, 0.0, e.depth / 2.0),
    };
    let mut out = vec![];
    let mut both = |c: (f64, f64), source| {
        out.push(Target { axis: Axis::X, at: c.0, source });
        out.push(Target { axis: Axis::Y, at: c.1, source });
    };
    both(mid, Source::Enclosure);
    if face == Face::Front {
        if let Some(b) = p.pcb {
            both((b.x, b.y), Source::Pcb);
        }
    }
    for (i, it) in p.items.iter().enumerate() {
        if it.face == face && !moving.contains(&i) {
            both(to_sheet(e, face, it.u, it.v), Source::Item(i));
        }
    }
    // The same position along the box and down the side, shown on this panel.
    let opposite = match face {
        Face::Front => None,
        Face::Left => Some(Face::Right),
        Face::Right => Some(Face::Left),
        Face::Top => Some(Face::Bottom),
        Face::Bottom => Some(Face::Top),
    };
    for (i, it) in p.items.iter().enumerate() {
        if Some(it.face) == opposite && !moving.contains(&i) {
            both(to_sheet(e, face, it.u, it.v), Source::Item(i));
        }
    }
    out
}

fn to_grid(v: f64, grid: f64) -> f64 {
    if grid > 0.0 { (v / grid).round() * grid + 0.0 } else { v }
}

/// Snap a point: the nearest guide within `tol` wins, otherwise the grid.
/// Returns the guides that were used.
pub fn snap(c: (f64, f64), targets: &[Target], tol: f64, grid: f64) -> (f64, f64, Vec<Target>) {
    let mut hits = vec![];
    let mut one = |axis, v: f64| {
        let best = targets
            .iter()
            .filter(|t| t.axis == axis && (t.at - v).abs() <= tol)
            .min_by(|a, b| (a.at - v).abs().total_cmp(&(b.at - v).abs()));
        match best {
            Some(t) => {
                hits.push(*t);
                t.at
            }
            None => to_grid(v, grid),
        }
    };
    let x = one(Axis::X, c.0);
    let y = one(Axis::Y, c.1);
    (x, y, hits)
}

/// `snap` for a part on a panel. The grid is measured from the panel's own
/// origin, so positions along and down a side come out as whole steps.
pub fn snap_on(e: &Enclosure, face: Face, c: (f64, f64), targets: &[Target], tol: f64, grid: f64) -> (f64, f64, Vec<Target>) {
    let o = to_sheet(e, face, 0.0, 0.0);
    let shift = |t: &Target, by: f64| Target {
        at: t.at + by * match t.axis {
            Axis::X => o.0,
            Axis::Y => o.1,
        },
        ..*t
    };
    let local: Vec<Target> = targets.iter().map(|t| shift(t, -1.0)).collect();
    let (x, y, hits) = snap((c.0 - o.0, c.1 - o.1), &local, tol, grid);
    (x + o.0, y + o.1, hits.iter().map(|t| shift(t, 1.0)).collect())
}

/// Carry parts to where a drag has taken them, which may be another panel.
/// `start` holds each part's sheet position when the drag began.
pub fn move_to(p: &mut Project, start: &[(usize, (f64, f64))], face: Face, dx: f64, dy: f64) {
    for &(i, (x, y)) in start {
        p.items[i].face = face;
        set_sheet_pos(p, i, x + dx, y + dy);
    }
}

pub fn sheet_pos(p: &Project, i: usize) -> (f64, f64) {
    let it = &p.items[i];
    to_sheet(&p.enclosure, it.face, it.u, it.v)
}

pub fn set_sheet_pos(p: &mut Project, i: usize, x: f64, y: f64) {
    let e = p.enclosure.clone();
    let it = &mut p.items[i];
    (it.u, it.v) = from_sheet(&e, it.face, x, y);
}

/// Move a part by a screen offset.
pub fn nudge(p: &mut Project, i: usize, dx: f64, dy: f64) {
    let (x, y) = sheet_pos(p, i);
    set_sheet_pos(p, i, x + dx, y + dy);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    CentreX,
    Right,
    Top,
    Middle,
    Bottom,
}

/// True if all the parts are on one panel (needed to line them up).
pub fn same_face(p: &Project, sel: &[usize]) -> bool {
    sel.windows(2).all(|w| p.items[w[0]].face == p.items[w[1]].face)
}

fn extent(values: impl Iterator<Item = f64>) -> (f64, f64) {
    values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)))
}

/// Line up hole centres.
pub fn align(p: &mut Project, sel: &[usize], how: Align) {
    if sel.len() < 2 || !same_face(p, sel) {
        return;
    }
    let pos: Vec<_> = sel.iter().map(|&i| sheet_pos(p, i)).collect();
    let (x0, x1) = extent(pos.iter().map(|c| c.0));
    let (y0, y1) = extent(pos.iter().map(|c| c.1));
    for (&i, c) in sel.iter().zip(&pos) {
        let (x, y) = match how {
            Align::Left => (x0, c.1),
            Align::CentreX => ((x0 + x1) / 2.0, c.1),
            Align::Right => (x1, c.1),
            Align::Top => (c.0, y0),
            Align::Middle => (c.0, (y0 + y1) / 2.0),
            Align::Bottom => (c.0, y1),
        };
        set_sheet_pos(p, i, x, y);
    }
}

/// Space hole centres evenly between the two outermost parts.
pub fn distribute(p: &mut Project, sel: &[usize], axis: Axis) {
    if sel.len() < 3 || !same_face(p, sel) {
        return;
    }
    let get = |c: (f64, f64)| if axis == Axis::X { c.0 } else { c.1 };
    let mut order: Vec<(f64, usize)> = sel.iter().map(|&i| (get(sheet_pos(p, i)), i)).collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (lo, hi) = (order[0].0, order[order.len() - 1].0);
    let step = (hi - lo) / (order.len() - 1) as f64;
    for (n, &(_, i)) in order.iter().enumerate() {
        let (x, y) = sheet_pos(p, i);
        let v = lo + step * n as f64;
        if axis == Axis::X {
            set_sheet_pos(p, i, v, y);
        } else {
            set_sheet_pos(p, i, x, v);
        }
    }
}

/// Move the parts as a group so that the group is centred on `centre`
/// in the chosen directions.
pub fn centre_group(p: &mut Project, sel: &[usize], centre: (f64, f64), x: bool, y: bool) {
    if sel.is_empty() || !same_face(p, sel) {
        return;
    }
    let pos: Vec<_> = sel.iter().map(|&i| sheet_pos(p, i)).collect();
    let (x0, x1) = extent(pos.iter().map(|c| c.0));
    let (y0, y1) = extent(pos.iter().map(|c| c.1));
    let dx = if x { centre.0 - (x0 + x1) / 2.0 } else { 0.0 };
    let dy = if y { centre.1 - (y0 + y1) / 2.0 } else { 0.0 };
    for &i in sel {
        nudge(p, i, dx, dy);
    }
}

/// Drag one edge or corner of the PCB. `handle` is -1, 0 or 1 per axis; the
/// opposite edge stays put and the size is rounded to `grid`.
pub fn resize_pcb(b: Pcb, handle: (i8, i8), to: (f64, f64), grid: f64) -> Pcb {
    let side = |centre: f64, size: f64, h: i8, to: f64| {
        if h == 0 {
            return (centre, size);
        }
        let h = h as f64;
        let fixed = centre - h * size / 2.0;
        let new = to_grid((to - fixed) * h, grid).max(5.0);
        (fixed + h * new / 2.0, new)
    };
    let (x, width) = side(b.x, b.width, handle.0, to.0);
    let (y, length) = side(b.y, b.length, handle.1, to.1);
    Pcb { x, y, width, length }
}

/// Turn the enclosure between portrait and landscape. Parts stay on their
/// panels (so a footswitch stays at the bottom) and keep their relative
/// places, rounded to `grid`. The PCB outline turns with the box.
pub fn rotate_enclosure(p: &mut Project, grid: f64) {
    let old = p.enclosure.clone();
    p.enclosure = old.rotated();
    let (kx, ky) = (p.enclosure.width / old.width, p.enclosure.length / old.length);
    let scale = |v: f64, k: f64| to_grid(v * k, grid);
    for it in &mut p.items {
        match it.face {
            Face::Front => (it.u, it.v) = (scale(it.u, kx), scale(it.v, ky)),
            Face::Top | Face::Bottom => it.u = scale(it.u, kx),
            Face::Left | Face::Right => it.u = scale(it.u, ky),
        }
    }
    if let Some(b) = &mut p.pcb {
        *b = Pcb { width: b.length, length: b.width, x: scale(b.x, kx), y: scale(b.y, ky) };
    }
    if let Some(a) = &mut p.artwork {
        (a.x, a.y) = (scale(a.x, kx), scale(a.y, ky));
    }
}

/// Turn the whole box a quarter clockwise, with everything on it, so that all
/// the parts, text and the PCB keep their places relative to the box. Each
/// panel moves round to the next: the top becomes the right, the right the
/// bottom, and so on.
pub fn rotate_with_contents(p: &mut Project) {
    let old = p.enclosure.clone();
    let new = old.rotated();
    let side = |f: Face| u8::from(matches!(f, Face::Left | Face::Right));
    let next = |f: Face| match f {
        Face::Front => Face::Front,
        Face::Top => Face::Right,
        Face::Right => Face::Bottom,
        Face::Bottom => Face::Left,
        Face::Left => Face::Top,
    };
    let carry = |face: Face, u: f64, v: f64| {
        let (x, y) = to_sheet(&old, face, u, v);
        let to = next(face);
        let (u, v) = from_sheet(&new, to, -y, x);
        (to, u, v)
    };
    for it in &mut p.items {
        let to;
        (to, it.u, it.v) = carry(it.face, it.u, it.v);
        it.turns = ((it.turns + side(it.face) + 1 + 4 - side(to)) % 4) as u8;
        it.face = to;
    }
    for t in &mut p.labels {
        let was = t.face;
        (t.face, t.u, t.v) = carry(t.face, t.u, t.v);
        // Everything but the front keeps its place on the way round.
        if was == Face::Front {
            t.rotation = (t.rotation + 90.0).rem_euclid(360.0);
        }
    }
    p.enclosure = new;
    if let Some(b) = &mut p.pcb {
        *b = Pcb { width: b.length, length: b.width, x: -b.y, y: b.x };
    }
    if let Some(a) = &mut p.artwork {
        (a.x, a.y) = (-a.y, a.x);
        a.quarter();
    }
}
