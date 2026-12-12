//! Drill template, PCB guides and position list.

use crate::check::{bosses, volume};
use crate::draw::{Drawing, Ink};
use crate::model::*;
use std::path::Path;

/// Position of a face-local point on the unfolded sheet.
pub fn to_sheet(e: &Enclosure, face: Face, u: f64, v: f64) -> (f64, f64) {
    match face {
        Face::Front => (u, v),
        Face::Top => (u, -e.length / 2.0 - v),
        Face::Bottom => (u, e.length / 2.0 + v),
        Face::Left => (-e.width / 2.0 - v, u),
        Face::Right => (e.width / 2.0 + v, u),
    }
}

/// A shape's size as drawn on the sheet (side panels turn a quarter).
pub fn sheet_shape(face: Face, s: Shape) -> Shape {
    match face {
        Face::Left | Face::Right => s.turned(1),
        _ => s,
    }
}

fn shape(d: &mut Drawing, c: (f64, f64), s: Shape, ink: Ink, dashed: bool) {
    match s {
        Shape::Circle { d: dia } if dashed => {
            let n = ((dia * std::f64::consts::FRAC_PI_2) as usize).max(8);
            for i in 0..n {
                let p = |t: f64| {
                    let a = t / n as f64 * std::f64::consts::TAU;
                    (c.0 + dia / 2.0 * a.cos(), c.1 + dia / 2.0 * a.sin())
                };
                d.line(p(i as f64), p(i as f64 + 0.6), ink);
            }
        }
        Shape::Circle { d: dia } => d.circle(c, dia, ink),
        Shape::Rect { w, h } => d.rect(c, w, h, ink, dashed),
    }
}

fn rounded_rect(d: &mut Drawing, w: f64, h: f64, r: f64, ink: Ink) {
    let (x, y) = (w / 2.0, h / 2.0);
    let r = r.clamp(0.0, x.min(y));
    d.line((-x + r, -y), (x - r, -y), ink);
    d.line((-x + r, y), (x - r, y), ink);
    d.line((-x, -y + r), (-x, y - r), ink);
    d.line((x, -y + r), (x, y - r), ink);
    for (cx, cy, start) in [(x - r, y - r, 0.0f64), (-x + r, y - r, 90.0), (-x + r, -y + r, 180.0), (x - r, -y + r, 270.0)] {
        let p = |i: usize| {
            let a = (start + i as f64 * 15.0).to_radians();
            (cx + r * a.cos(), cy + r * a.sin())
        };
        for i in 0..6 {
            d.line(p(i), p(i + 1), ink);
        }
    }
}

fn dim(s: Shape) -> String {
    match s {
        Shape::Circle { d } => format!("Ø{d:.1}"),
        Shape::Rect { w, h } => format!("{w:.1}X{h:.1}"),
    }
}

/// Fold-around drill template: the face with a tab for each side.
pub fn drill_template(p: &Project) -> Drawing {
    let e = &p.enclosure;
    let (w, l, depth, t) = (e.width, e.length, e.depth, e.taper);
    let half_w = (w / 2.0 + depth).max(55.0) + 3.0;
    let top = -l / 2.0 - depth - 16.0;
    let bottom = l / 2.0 + depth + 12.0;
    let mut d = Drawing::new((-half_w, top), (2.0 * half_w, bottom - top));

    // Tabs: hinge on the face edge, a little wider at the rim for the draft.
    for face in [Face::Top, Face::Bottom, Face::Left, Face::Right] {
        let h = match face {
            Face::Top | Face::Bottom => w / 2.0,
            _ => l / 2.0,
        };
        // Corners are rounded, so tabs stop short to stay clear of each other.
        let h = h - e.corner_radius / 2.0;
        let at = |u: f64, v: f64| to_sheet(e, face, u, v);
        d.line(at(-h, 0.0), at(-h - t, depth), Ink::Cut);
        d.line(at(-h - t, depth), at(h + t, depth), Ink::Cut);
        d.line(at(h + t, depth), at(h, 0.0), Ink::Cut);
        d.dashed(at(-h, 0.0), at(h, 0.0), Ink::Guide);
    }
    rounded_rect(&mut d, w, l, e.corner_radius, Ink::Guide);
    d.dashed((0.0, -l / 2.0), (0.0, l / 2.0), Ink::Guide);
    d.dashed((-w / 2.0, 0.0), (w / 2.0, 0.0), Ink::Guide);

    for it in &p.items {
        let c = to_sheet(e, it.face, it.u, it.v);
        let real = it.hole().grown(p.hole_allowance);
        let s = sheet_shape(it.face, real);
        shape(&mut d, c, s, Ink::Cut, false);
        let (sw, sh) = s.size();
        d.cross(c, sw.max(sh) / 2.0 + 1.5, Ink::Cut);
        d.text((c.0, c.1 + sh / 2.0 + 2.0), 1.6, &format!("{} {}", it.label, dim(real)));
    }

    d.text((0.0, top + 2.0), 3.0, &p.title);
    d.text((0.0, top + 6.5), 2.0, &e.name);
    d.text((0.0, top + 10.5), 2.0, "Print at 100% - check the 50 mm bar");
    let y = bottom - 6.0;
    d.line((-25.0, y), (25.0, y), Ink::Cut);
    for i in 0..=5 {
        let x = -25.0 + 10.0 * i as f64;
        d.line((x, y - 1.5), (x, y + 1.5), Ink::Cut);
    }
    d.text((0.0, y + 2.5), 1.8, "50 mm");
    d
}

/// Both PCB guides share this page, so they land on top of each other.
fn pcb_page(e: &Enclosure) -> Drawing {
    Drawing::new((-e.width / 2.0 - 1.0, -e.length / 2.0 - 1.0), (e.width + 2.0, e.length + 2.0))
}

/// Board-mounted controls: body outline, shaft centre and label.
pub fn pcb_controls(p: &Project) -> Drawing {
    let m = if p.mirror_pcb { -1.0 } else { 1.0 };
    let mut d = pcb_page(&p.enclosure);
    for it in p.items.iter().filter(|i| i.part.board && i.face == Face::Front) {
        let (bx, by) = it.body_centre();
        shape(&mut d, (m * bx, by), it.body(), Ink::Cut, false);
        d.cross((m * it.u, it.v), 2.5, Ink::Guide);
        let h = it.body().size().1;
        d.text((m * bx, by + h / 2.0 - 2.6), 1.4, &it.label);
    }
    if let Some(b) = p.pcb {
        d.rect((m * b.x, b.y), b.width, b.length, Ink::Cut, false);
    }
    d
}

/// Everything the board has to avoid: walls, bosses and other parts.
pub fn pcb_keepouts(p: &Project) -> Drawing {
    let e = &p.enclosure;
    let m = if p.mirror_pcb { -1.0 } else { 1.0 };
    let mut d = pcb_page(e);
    let (ix, iy) = e.inner_half();
    d.rect((0.0, 0.0), 2.0 * ix, 2.0 * iy, Ink::Guide, false);
    for (s, c) in bosses(e) {
        shape(&mut d, c, s, Ink::Guide, false);
    }
    for it in p.items.iter().filter(|i| !(i.part.board && i.face == Face::Front)) {
        let (c, s) = if it.face == Face::Front {
            let (x, y) = it.body_centre();
            ((x, y), it.body())
        } else {
            let b = volume(e, it);
            (((b.x.0 + b.x.1) / 2.0, (b.y.0 + b.y.1) / 2.0), Shape::Rect { w: b.x.1 - b.x.0, h: b.y.1 - b.y.0 })
        };
        let c = (m * c.0, c.1);
        shape(&mut d, c, s, Ink::Cut, true);
        d.text((c.0, c.1 - 0.7), 1.4, &it.label);
    }
    d
}

/// Centres relative to the face centre, x right and y down (as in KiCad).
pub fn positions_csv(p: &Project) -> String {
    let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out = String::from("label,part,face,x_mm,y_mm,rotation_deg,board_mounted,hole\n");
    for it in &p.items {
        // Front parts are mirrored with the board; side values stay as drawn.
        let x = if p.mirror_pcb && it.face == Face::Front { -it.u } else { it.u };
        out += &format!(
            "{},{},{:?},{:.3},{:.3},{},{},{}\n",
            q(&it.label),
            q(&it.part.name),
            it.face,
            x + 0.0,
            it.v,
            it.turns as u32 * 90,
            it.part.board,
            q(&dim(it.hole().grown(p.hole_allowance)))
        );
    }
    out
}

pub fn export_all(p: &Project, dir: &Path) -> std::io::Result<Vec<String>> {
    std::fs::create_dir_all(dir)?;
    let drill = drill_template(p);
    let controls = pcb_controls(p);
    let keepouts = pcb_keepouts(p);
    let files: Vec<(&str, Vec<u8>)> = vec![
        ("drill-template.pdf", drill.to_pdf()),
        ("drill-template.svg", drill.to_svg().into_bytes()),
        ("pcb-controls.svg", controls.to_svg().into_bytes()),
        ("pcb-controls.dxf", controls.to_dxf().into_bytes()),
        ("pcb-keepouts.svg", keepouts.to_svg().into_bytes()),
        ("pcb-keepouts.dxf", keepouts.to_dxf().into_bytes()),
        ("positions.csv", positions_csv(p).into_bytes()),
    ];
    for (name, data) in &files {
        std::fs::write(dir.join(name), data)?;
    }
    Ok(files.iter().map(|f| f.0.to_string()).collect())
}
