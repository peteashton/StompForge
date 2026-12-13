//! The pages offered by the Print dialog.

use crate::draw::{Drawing, Ink, pdf};
use crate::export::{dim, drill_template, pcb_controls, pcb_keepouts, rounded_rect};
use crate::model::*;
use crate::raster::Renderer;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sheet {
    Drill,
    Layout,
    Overlay,
    Positions,
    Bits,
}

impl Sheet {
    pub const ALL: [Sheet; 5] = [Self::Drill, Self::Layout, Self::Overlay, Self::Positions, Self::Bits];

    pub fn name(self) -> &'static str {
        match self {
            Self::Drill => "Drill template",
            Self::Layout => "Face layout",
            Self::Overlay => "PCB overlay",
            Self::Positions => "Position table",
            Self::Bits => "Drill bit list",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Drill => "The fold-around template, full size. Cut it out, fold it over the box and centre-punch.",
            Self::Layout => "The face as it will look, full size, with knobs and labels. Good for checking spacing by eye.",
            Self::Overlay => "Board controls and keep-outs on one full-size page, to compare with a printed or finished board.",
            Self::Positions => "Every part with its side, position and hole size.",
            Self::Bits => "Which hole sizes to drill, and how many of each.",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Paper {
    #[default]
    A4,
    A3,
    Letter,
}

impl Paper {
    pub const ALL: [Paper; 3] = [Self::A4, Self::A3, Self::Letter];

    /// Also the name the print system knows it by.
    pub fn name(self) -> &'static str {
        match self {
            Self::A4 => "A4",
            Self::A3 => "A3",
            Self::Letter => "Letter",
        }
    }

    /// Portrait width and height in mm.
    pub fn size(self) -> (f64, f64) {
        match self {
            Self::A4 => (210.0, 297.0),
            Self::A3 => (297.0, 420.0),
            Self::Letter => (215.9, 279.4),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub sheets: Vec<Sheet>,
    pub artwork: bool,
    pub paper: Paper,
}

impl Default for Options {
    fn default() -> Self {
        Options { sheets: vec![Sheet::Drill], artwork: false, paper: Paper::A4 }
    }
}

pub struct Page {
    pub name: &'static str,
    pub drawing: Drawing,
    /// Paper size in the orientation used (mm).
    pub paper: (f64, f64),
    /// False if the drawing is too big for the paper at full size.
    pub fits: bool,
}

/// Choose portrait or landscape.
fn place(name: &'static str, drawing: Drawing, paper: Paper) -> Page {
    let (pw, ph) = paper.size();
    let (w, h) = drawing.size;
    let holds = |p: (f64, f64)| w <= p.0 && h <= p.1;
    let size = if !holds((pw, ph)) && (holds((ph, pw)) || w > h) { (ph, pw) } else { (pw, ph) };
    Page { name, fits: holds(size), drawing, paper: size }
}

fn scale_bar(d: &mut Drawing, x: f64, y: f64) {
    d.line((x - 25.0, y), (x + 25.0, y), Ink::Cut);
    for i in 0..=5 {
        let tick = x - 25.0 + 10.0 * i as f64;
        d.line((tick, y - 1.5), (tick, y + 1.5), Ink::Cut);
    }
    d.text((x, y + 2.5), 1.8, "50 mm");
}

/// An empty full-size page around the face, with a title and scale bar.
fn face_page(p: &Project, heading: &str, notes: &[&str]) -> Drawing {
    let e = &p.enclosure;
    let half = (e.width / 2.0 + 1.0).max(60.0);
    let top = -e.length / 2.0 - 16.0;
    let mut d = Drawing::new((-half, top), (2.0 * half, e.length + 30.0));
    d.text((0.0, top + 1.0), 3.0, &p.title);
    d.text((0.0, top + 5.5), 2.0, &format!("{heading} - {}", e.name));
    for (i, note) in notes.iter().enumerate() {
        d.text((0.0, top + 9.0 + 3.0 * i as f64), 1.6, note);
    }
    scale_bar(&mut d, 0.0, e.length / 2.0 + 7.0);
    d
}

fn drill_page(p: &Project, art: bool, renderer: &mut Renderer) -> Drawing {
    let mut d = drill_template(p);
    if let Some(a) = p.artwork.as_ref().filter(|_| art) {
        d.image = renderer.face(a, p.enclosure.width, p.enclosure.length);
    }
    d
}

fn layout_page(p: &Project, art: bool, renderer: &mut Renderer) -> Drawing {
    let e = &p.enclosure;
    let mut d = face_page(p, "Face layout", &["Seen from outside, full size"]);
    if let Some(a) = p.artwork.as_ref().filter(|_| art) {
        d.image = renderer.face(a, e.width, e.length);
    }
    rounded_rect(&mut d, e.width, e.length, e.corner_radius, Ink::Cut);
    for it in p.items.iter().filter(|i| i.face == Face::Front) {
        let c = (it.u, it.v);
        match it.hole() {
            Shape::Circle { d: dia } => d.circle(c, dia, Ink::Cut),
            Shape::Rect { w, h } => d.rect(c, w, h, Ink::Cut, false),
        }
        d.cross(c, 2.0, Ink::Cut);
        let mut reach = it.hole().size().1 / 2.0;
        if let Some(k) = it.part.knob {
            d.circle(c, k, Ink::Guide);
            reach = reach.max(k / 2.0);
        }
        d.text((c.0, c.1 + reach + 1.0), 1.6, &it.label);
    }
    d
}

fn overlay_page(p: &Project) -> Drawing {
    let side = if p.mirror_pcb { "Mirrored: controls on the back of the board" } else { "Seen from outside the drilled face" };
    let mut d = face_page(p, "PCB overlay", &[side, "Solid: board and its controls. Dashed: keep clear"]);
    d.prims.extend(pcb_keepouts(p).prims);
    d.prims.extend(pcb_controls(p).prims);
    d
}

/// Rows of text in columns, split over as many pages as needed. `columns` are
/// the left edges in mm.
fn table(p: &Project, heading: &str, note: &str, columns: &[(f64, &str)], rows: &[Vec<String>], paper: Paper) -> Vec<Drawing> {
    let (pw, ph) = paper.size();
    let (w, h) = (pw - 24.0, ph - 24.0);
    let per_page = ((h - 30.0) / 5.0) as usize;
    let pages = rows.len().div_ceil(per_page).max(1);
    (0..pages)
        .map(|n| {
            let mut d = Drawing::new((0.0, 0.0), (w, h));
            d.text_left((0.0, 0.0), 3.5, &p.title);
            let count = if pages > 1 { format!(" ({} of {pages})", n + 1) } else { String::new() };
            d.text_left((0.0, 6.0), 2.4, &format!("{heading} - {}{count}", p.enclosure.name));
            d.text_left((0.0, 11.0), 1.8, note);
            for &(x, name) in columns {
                d.text_left((x, 18.0), 2.4, name);
            }
            d.line((0.0, 22.5), (w, 22.5), Ink::Cut);
            for (r, row) in rows.iter().skip(n * per_page).take(per_page).enumerate() {
                let y = 25.0 + 5.0 * r as f64;
                for (&(x, _), cell) in columns.iter().zip(row) {
                    d.text_left((x, y), 2.2, cell);
                }
                d.line((0.0, y + 3.6), (w, y + 3.6), Ink::Guide);
            }
            d
        })
        .collect()
}

fn short(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn positions(p: &Project, paper: Paper) -> Vec<Drawing> {
    let rows: Vec<Vec<String>> = p
        .items
        .iter()
        .map(|it| {
            vec![
                short(&it.label, 7),
                short(&it.part.name, 33),
                format!("{:?}", it.face),
                format!("{:.1}", it.u + 0.0),
                format!("{:.1}", it.v + 0.0),
                dim(it.hole().grown(p.hole_allowance)),
            ]
        })
        .collect();
    let columns = [(0.0, "Label"), (16.0, "Part"), (87.0, "Side"), (108.0, "X"), (126.0, "Y"), (144.0, "Hole")];
    let note = "mm. Front: from the face centre, Y down. Sides: X from the middle, Y from the face";
    table(p, "Positions", note, &columns, &rows, paper)
}

fn bits(p: &Project, paper: Paper) -> Vec<Drawing> {
    let mut sizes: Vec<((f64, f64), String, Vec<&str>)> = vec![];
    for it in &p.items {
        let hole = it.hole().grown(p.hole_allowance);
        let name = dim(hole);
        match sizes.iter_mut().find(|s| s.1 == name) {
            Some(s) => s.2.push(&it.label),
            None => sizes.push((hole.size(), name, vec![&it.label])),
        }
    }
    sizes.sort_by(|a, b| a.0.0.total_cmp(&b.0.0).then(a.0.1.total_cmp(&b.0.1)));
    let mut rows = vec![];
    for (_, name, labels) in sizes {
        // Long lists of parts run on to further lines.
        for (i, chunk) in labels.chunks(12).enumerate() {
            let first = i == 0;
            rows.push(vec![
                if first { name.clone() } else { String::new() },
                if first { labels.len().to_string() } else { String::new() },
                chunk.join(", "),
            ]);
        }
    }
    let columns = [(0.0, "Hole (mm)"), (32.0, "Count"), (52.0, "Parts")];
    table(p, "Drill bits", "Smallest first", &columns, &rows, paper)
}

/// The chosen pages, in the order of `Sheet::ALL`.
pub fn pages(p: &Project, o: &Options, renderer: &mut Renderer) -> Vec<Page> {
    let mut out = vec![];
    for sheet in Sheet::ALL.into_iter().filter(|s| o.sheets.contains(s)) {
        let drawings = match sheet {
            Sheet::Drill => vec![drill_page(p, o.artwork, renderer)],
            Sheet::Layout => vec![layout_page(p, o.artwork, renderer)],
            Sheet::Overlay => vec![overlay_page(p)],
            Sheet::Positions => positions(p, o.paper),
            Sheet::Bits => bits(p, o.paper),
        };
        out.extend(drawings.into_iter().map(|d| place(sheet.name(), d, o.paper)));
    }
    out
}

pub fn to_pdf(pages: &[Page]) -> Vec<u8> {
    let list: Vec<_> = pages.iter().map(|p| (&p.drawing, p.paper)).collect();
    pdf(&list)
}
