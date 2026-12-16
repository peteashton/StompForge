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

/// The inverse of `to_sheet`.
pub fn from_sheet(e: &Enclosure, face: Face, x: f64, y: f64) -> (f64, f64) {
    match face {
        Face::Front => (x, y),
        Face::Top => (x, -e.length / 2.0 - y),
        Face::Bottom => (x, y - e.length / 2.0),
        Face::Left => (y, -e.width / 2.0 - x),
        Face::Right => (y, x - e.width / 2.0),
    }
}

/// Centre and size of a panel on the unfolded sheet.
pub fn panel_rect(e: &Enclosure, face: Face) -> ((f64, f64), f64, f64) {
    let (w, l, d) = (e.width, e.length, e.depth);
    match face {
        Face::Front => ((0.0, 0.0), w, l),
        Face::Top => ((0.0, -l / 2.0 - d / 2.0), w, d),
        Face::Bottom => ((0.0, l / 2.0 + d / 2.0), w, d),
        Face::Left => ((-w / 2.0 - d / 2.0, 0.0), d, l),
        Face::Right => ((w / 2.0 + d / 2.0, 0.0), d, l),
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

pub(crate) fn rounded_rect(d: &mut Drawing, w: f64, h: f64, r: f64, ink: Ink) {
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

pub(crate) fn dim(s: Shape) -> String {
    match s {
        Shape::Circle { d } => format!("Ø{d:.1}"),
        Shape::Rect { w, h } => format!("{w:.1}X{h:.1}"),
    }
}

/// Fold-around drill template: the face with a tab for each side.
pub fn drill_template(p: &Project) -> Drawing {
    let e = &p.enclosure;
    let (w, l, depth, t) = (e.width, e.length, e.depth, e.taper);
    // Title above and scale bar below, unless only a side column fits on A4.
    let cross = (w + 2.0 * depth, l + 2.0 * depth);
    let beside = cross.1 + 19.0 > 203.0 && cross.0 + 60.0 <= 290.0 && cross.1 <= 203.0;
    let half_w = (cross.0 / 2.0).max(55.0) + 2.0;
    let (origin, size) = if beside {
        ((-cross.0 / 2.0 - 1.0, -cross.1 / 2.0 - 1.0), (cross.0 + 60.0, cross.1 + 2.0))
    } else {
        ((-half_w, -cross.1 / 2.0 - 10.0), (2.0 * half_w, cross.1 + 19.0))
    };
    let mut d = Drawing::new(origin, size);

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
        // The cross spans the hole edge to edge, so the centre is easy to punch.
        d.line((c.0 - sw / 2.0, c.1), (c.0 + sw / 2.0, c.1), Ink::Cut);
        d.line((c.0, c.1 - sh / 2.0), (c.0, c.1 + sh / 2.0), Ink::Cut);
        // The name reads the right way up for the panel, just clear of the hole.
        let turn = Label::panel_turn(it.face);
        let below = if turn % 180.0 == 90.0 { sw } else { sh } / 2.0 + 2.0;
        let (sin, cos) = turn.to_radians().sin_cos();
        d.label((c.0 - below * sin, c.1 + below * cos), turn, 1.6, &format!("{} {}", it.label, dim(real)), false, false);
    }

    if p.text.show && p.text.in_template {
        for t in &p.labels {
            let c = to_sheet(e, t.face, t.u, t.v);
            d.label(c, t.sheet_turn(), t.size, &t.text, t.bold, t.italic);
        }
    }

    // Centre of the title, top of the title, and the scale bar's position.
    let (tx, ty, bar) = if beside {
        let x = cross.0 / 2.0 + 29.0;
        (x, -cross.1 / 2.0 + 2.0, (x, -cross.1 / 2.0 + 24.0))
    } else {
        (0.0, -cross.1 / 2.0 - 9.2, (0.0, cross.1 / 2.0 + 4.0))
    };
    d.text((tx, ty), 3.0, &p.title);
    d.text((tx, ty + 4.2), 1.8, &e.name);
    if beside {
        d.text((tx, ty + 9.0), 2.0, "Print at 100%");
        d.text((tx, ty + 12.5), 2.0, "Check the 50 mm bar");
    } else {
        // One line under the name would reach the top tab.
        d.text((tx, ty + 6.8), 1.6, "Print at 100% - check the 50 mm bar");
    }
    let (bx, by) = bar;
    d.line((bx - 25.0, by), (bx + 25.0, by), Ink::Cut);
    for i in 0..=5 {
        let x = bx - 25.0 + 10.0 * i as f64;
        d.line((x, by - 1.5), (x, by + 1.5), Ink::Cut);
    }
    d.text((bx, by + 2.5), 1.8, "50 mm");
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFile {
    DrillPdf,
    DrillSvg,
    ControlsSvg,
    ControlsDxf,
    KeepoutsSvg,
    KeepoutsDxf,
    PositionsCsv,
}

impl ExportFile {
    pub const ALL: [ExportFile; 7] = [
        Self::DrillPdf,
        Self::DrillSvg,
        Self::ControlsSvg,
        Self::ControlsDxf,
        Self::KeepoutsSvg,
        Self::KeepoutsDxf,
        Self::PositionsCsv,
    ];

    pub fn file_name(self) -> &'static str {
        match self {
            Self::DrillPdf => "drill-template.pdf",
            Self::DrillSvg => "drill-template.svg",
            Self::ControlsSvg => "pcb-controls.svg",
            Self::ControlsDxf => "pcb-controls.dxf",
            Self::KeepoutsSvg => "pcb-keepouts.svg",
            Self::KeepoutsDxf => "pcb-keepouts.dxf",
            Self::PositionsCsv => "positions.csv",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::DrillPdf => "Drill template, ready to print",
            Self::DrillSvg => "Drill template, for a drawing program",
            Self::ControlsSvg => "Board-mounted controls, for EDA import",
            Self::ControlsDxf => "Board-mounted controls, DXF",
            Self::KeepoutsSvg => "Keep-out areas, for EDA import",
            Self::KeepoutsDxf => "Keep-out areas, DXF",
            Self::PositionsCsv => "Table of part positions",
        }
    }

    /// When you would want this file.
    pub fn hint(self) -> &'static str {
        match self {
            Self::DrillPdf => "Print this at 100%, cut out the cross shape, fold the tabs down the sides of the box, tape it on and centre-punch through the crosses.",
            Self::DrillSvg => "The same template as an editable vector drawing. Use it to add to the template in Inkscape, Illustrator and the like, or to send to a laser cutter or drilling service.",
            Self::ControlsSvg => "Outlines and shaft centres of the pots, switches and LEDs that mount on the board. Import it into KiCad (User.Comments or a similar layer) to place their footprints.",
            Self::ControlsDxf => "The same controls guide as DXF, for EDA or CAD programs that import DXF better than SVG.",
            Self::KeepoutsSvg => "Walls, screw bosses, jacks and other parts inside the box. Import it alongside the controls guide to see where the board and tall components must not go.",
            Self::KeepoutsDxf => "The same keep-out guide as DXF, for EDA or CAD programs that import DXF better than SVG.",
            Self::PositionsCsv => "A spreadsheet table of every part's position, side and hole size. Handy for typing exact coordinates or for your build notes.",
        }
    }

    fn render(self, p: &Project) -> Vec<u8> {
        match self {
            Self::DrillPdf => drill_template(p).to_pdf(),
            Self::DrillSvg => drill_template(p).to_svg().into_bytes(),
            Self::ControlsSvg => pcb_controls(p).to_svg().into_bytes(),
            Self::ControlsDxf => pcb_controls(p).to_dxf().into_bytes(),
            Self::KeepoutsSvg => pcb_keepouts(p).to_svg().into_bytes(),
            Self::KeepoutsDxf => pcb_keepouts(p).to_dxf().into_bytes(),
            Self::PositionsCsv => positions_csv(p).into_bytes(),
        }
    }
}

pub fn export(p: &Project, dir: &Path, files: &[ExportFile]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for f in files {
        std::fs::write(dir.join(f.file_name()), f.render(p))?;
    }
    Ok(())
}
