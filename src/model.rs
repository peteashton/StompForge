//! Data model. All lengths are millimetres.
//!
//! The enclosure is always viewed from outside the drilled face, x to the
//! right and y down, origin at the centre of the face.
//! On `Face::Front`, (u, v) = (x, y). On a side, u is the position along the
//! edge shared with the face (x for top/bottom, y for left/right) and v is
//! the distance down the side, measured from the outer surface of the face.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    Circle { d: f64 },
    Rect { w: f64, h: f64 },
}

impl Shape {
    pub fn size(self) -> (f64, f64) {
        match self {
            Shape::Circle { d } => (d, d),
            Shape::Rect { w, h } => (w, h),
        }
    }
    pub fn turned(self, quarter_turns: u8) -> Shape {
        match self {
            Shape::Rect { w, h } if quarter_turns % 2 == 1 => Shape::Rect { w: h, h: w },
            s => s,
        }
    }
    pub fn grown(self, by: f64) -> Shape {
        match self {
            Shape::Circle { d } => Shape::Circle { d: d + by },
            Shape::Rect { w, h } => Shape::Rect { w: w + by, h: h + by },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Enclosure {
    pub name: String,
    /// Drilled face, short and long dimensions.
    pub width: f64,
    pub length: f64,
    /// Outside depth of the body, without the lid.
    pub depth: f64,
    pub wall: f64,
    /// How much wider each side is at the open rim than at the face.
    pub taper: f64,
    /// Side of the square lost to the lid-screw boss in each inside corner.
    pub boss: f64,
    pub corner_radius: f64,
    /// Turned a quarter from the way it is stored in the library.
    #[serde(default)]
    pub turned: bool,
    /// The largest board the maker says will go in, across and down the face.
    #[serde(default)]
    pub pcb_max: Option<(f64, f64)>,
}

impl Enclosure {
    fn new(n: &str, width: f64, length: f64, depth: f64, wall: f64, taper: f64, boss: f64, r: f64) -> Self {
        Enclosure { name: n.into(), width, length, depth, wall, taper, boss, corner_radius: r, turned: false, pcb_max: None }
    }
    /// The same box turned a quarter: portrait to landscape or back.
    pub fn rotated(&self) -> Enclosure {
        let pcb_max = self.pcb_max.map(|(a, b)| (b, a));
        Enclosure { width: self.length, length: self.width, turned: !self.turned, pcb_max, ..self.clone() }
    }
    /// As stored in the library.
    pub fn upright(&self) -> Enclosure {
        if self.turned { self.rotated() } else { self.clone() }
    }
    /// Overall size including the lid, as a maker's catalogue gives it:
    /// across the face, down the face, and height.
    pub fn overall(&self) -> (f64, f64, f64) {
        (self.width + 2.0 * self.taper, self.length + 2.0 * self.taper, self.depth + LID)
    }
    pub fn volume(&self) -> f64 {
        let (w, l, h) = self.overall();
        w * l * h
    }
    /// Half extents of the inside cavity at the face.
    pub fn inner_half(&self) -> (f64, f64) {
        (self.width / 2.0 - self.wall, self.length / 2.0 - self.wall)
    }
}

/// Thickness of the lid on Hammond's 1590 boxes.
pub const LID: f64 = 4.0;

/// Hammond 1590 series, plain (not flanged) sizes: name, then length, width
/// and height with the lid, then the largest board (short side, long side).
/// From hammfg.com/electronics/small-case/diecast/1590 and the part pages
/// linked from it, December 2026.
#[rustfmt::skip]
const HAMMOND: &[(&str, f64, f64, f64, Option<(f64, f64)>)] = &[
    ("1590LLB", 51.0, 51.0, 25.0, Some((44.83, 44.83))),
    ("1590H", 53.0, 38.0, 31.0, Some((33.13, 47.63))),
    ("1590LB", 51.0, 51.0, 31.0, Some((44.7, 44.7))),
    ("1590A", 93.0, 39.0, 31.0, Some((32.7, 86.8))),
    ("1590G", 100.0, 50.0, 26.0, Some((44.23, 94.23))),
    ("1590G2", 100.0, 50.0, 31.0, Some((43.82, 93.82))),
    ("1590B", 112.0, 61.0, 31.0, Some((53.45, 105.05))),
    ("1590B2", 112.0, 61.0, 38.0, None),
    ("1590BS", 112.0, 61.0, 42.0, Some((52.97, 104.47))),
    ("1590N1", 121.0, 66.0, 40.0, Some((60.21, 115.91))),
    ("1590B3", 116.0, 77.0, 38.0, Some((69.67, 108.67))),
    ("1590Y", 92.0, 92.0, 42.0, Some((84.17, 84.17))),
    ("1590BB", 120.0, 94.0, 34.0, Some((85.16, 110.66))),
    ("1590S", 111.0, 82.0, 44.0, Some((74.68, 102.78))),
    ("1590BB2", 120.0, 94.0, 38.0, Some((84.83, 110.33))),
    ("1590BBS", 120.0, 94.0, 42.0, Some((85.98, 111.48))),
    ("1590Q", 120.0, 120.0, 34.0, Some((112.82, 112.82))),
    ("1590T", 120.0, 80.0, 59.0, Some((72.38, 112.38))),
    ("1590BX2", 254.0, 70.0, 35.0, None),
    ("1590P1", 153.0, 83.0, 50.0, Some((75.45, 145.35))),
    ("1590C", 120.0, 94.0, 57.0, Some((83.77, 109.27))),
    ("1590J", 145.0, 95.0, 49.0, Some((88.04, 138.14))),
    ("1590XX", 145.0, 121.0, 40.0, Some((114.0, 138.0))),
    ("1590CE", 120.0, 100.0, 65.0, Some((91.68, 112.38))),
    ("1590DD", 188.0, 120.0, 37.0, Some((110.26, 178.26))),
    ("1590U", 120.0, 120.0, 59.0, Some((111.74, 111.74))),
    ("1590BX", 254.0, 70.0, 50.0, None),
    ("1590KK", 125.0, 125.0, 57.0, Some((116.38, 116.38))),
    ("1590X", 145.0, 121.0, 56.0, Some((113.09, 137.09))),
    ("1590K", 125.0, 125.0, 79.0, Some((116.1, 116.1))),
    ("1590D", 188.0, 120.0, 56.0, Some((109.61, 177.86))),
    ("1590R1", 192.0, 112.0, 61.0, Some((102.42, 182.42))),
    ("1590DE", 200.0, 120.0, 64.0, None),
    ("1590E", 188.0, 120.0, 82.0, Some((107.67, 175.67))),
    ("1590EE", 200.0, 120.0, 85.0, Some((107.67, 175.67))),
];

/// Every built-in size, smallest first.
///
/// Hammond publish overall sizes, but not the size of the drilled face, which
/// is smaller by the draft on each side. Draft, wall, screw boss and corner
/// radius below were measured from drawings for six popular boxes and are
/// estimates for the others.
pub fn enclosures() -> Vec<Enclosure> {
    let mut all: Vec<Enclosure> = HAMMOND
        .iter()
        .map(|&(part, long, short, height, pcb_max)| {
            let depth = height - LID;
            // (wall, draft per side, boss, corner radius)
            let (wall, taper, boss, radius) = match part {
                "1590A" => (1.8, 0.7, 4.0, 5.3),
                "1590B" => (2.0, 0.6, 4.0, 5.5),
                "1590N1" => (1.8, 1.0, 4.0, 4.5),
                "1590BB" => (2.3, 1.3, 4.0, 4.3),
                "1590XX" => (2.3, 0.9, 4.8, 5.0),
                "1590DD" => (2.5, 1.2, 4.4, 5.0),
                _ => {
                    let wall = if long <= 115.0 { 2.0 } else if long <= 150.0 { 2.3 } else { 2.5 };
                    (wall, (depth * 0.26_f64).round() / 10.0, 4.0, 5.0)
                }
            };
            let alias = if part == "1590N1" { " (125B)" } else { "" };
            // Clear off the dust left by the subtraction.
            let face = |v: f64| ((v - 2.0 * taper) * 100.0).round() / 100.0;
            let mut e = Enclosure::new(&format!("Hammond {part}{alias}"), face(short), face(long), depth, wall, taper, boss, radius);
            e.pcb_max = pcb_max;
            e
        })
        .collect();
    all.sort_by(|a, b| a.volume().total_cmp(&b.volume()));
    all
}

/// A built-in size by its part number, such as "1590BB".
pub fn hammond(part: &str) -> Enclosure {
    let name = format!("Hammond {part}");
    let found = enclosures().into_iter().find(|e| e.name == name || e.name.starts_with(&format!("{name} ")));
    found.expect("a built-in size")
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub name: String,
    /// Prefix for automatic labels.
    pub prefix: String,
    /// Aperture cut in the enclosure.
    pub hole: Shape,
    /// Outline of the body behind the panel.
    pub body: Shape,
    /// Body centre relative to the hole centre, before rotation.
    #[serde(default)]
    pub offset: (f64, f64),
    /// How far the part reaches in from the inside of the wall.
    pub depth: f64,
    /// Outside knob or cap diameter.
    #[serde(default)]
    pub knob: Option<f64>,
    /// Soldered to the PCB (so it goes on the board guide).
    pub board: bool,
    /// Inside of face to near side of PCB, from the datasheet, if known.
    #[serde(default)]
    pub standoff: Option<f64>,
}

fn part(name: &str, prefix: &str, hole: f64, body: Shape, depth: f64, knob: Option<f64>, board: bool) -> Part {
    Part {
        name: name.into(),
        prefix: prefix.into(),
        hole: Shape::Circle { d: hole },
        body,
        offset: (0.0, 0.0),
        depth,
        knob,
        board,
        standoff: None,
    }
}

/// Typical values. Hole sizes follow common pedal practice; body sizes and
/// depths are nominal and vary between manufacturers.
pub fn parts() -> Vec<Part> {
    use Shape::{Circle as C, Rect as R};
    vec![
        part("Pot 9mm", "RV", 7.2, R { w: 9.8, h: 11.5 }, 10.0, Some(12.0), true),
        part("Pot 16mm", "RV", 7.2, C { d: 17.0 }, 10.0, Some(19.0), true),
        part("Pot 24mm", "RV", 8.5, C { d: 24.5 }, 12.0, Some(25.0), true),
        part("Rotary switch RS26", "SW", 10.0, C { d: 26.0 }, 18.0, Some(19.0), true),
        part("Toggle mini SPDT", "SW", 6.2, R { w: 8.0, h: 13.2 }, 16.0, None, true),
        part("Toggle mini DPDT", "SW", 6.2, R { w: 12.0, h: 13.2 }, 16.0, None, true),
        part("LED 3mm (bare)", "D", 3.2, C { d: 4.0 }, 6.0, None, false),
        part("LED 5mm (bare)", "D", 5.2, C { d: 6.0 }, 9.0, None, false),
        part("LED 5mm bezel", "D", 8.0, C { d: 10.0 }, 12.0, None, false),
        part("Footswitch 3PDT", "FS", 12.2, R { w: 17.5, h: 19.5 }, 24.0, Some(16.0), false),
        part("Footswitch SPST soft", "FS", 12.2, C { d: 14.0 }, 20.0, Some(14.0), false),
        part("Jack 1/4in compact", "J", 9.5, R { w: 16.0, h: 16.0 }, 22.0, None, false),
        part("Jack 1/4in open", "J", 9.7, C { d: 22.0 }, 28.0, None, false),
        part("DC jack 2.1mm (external nut)", "DC", 12.2, C { d: 14.0 }, 14.0, None, false),
        part("DC jack 2.1mm (inside nut)", "DC", 8.0, R { w: 9.0, h: 11.0 }, 14.0, None, false),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Face {
    Front,
    Top,
    Bottom,
    Left,
    Right,
}

impl Face {
    pub const ALL: [Face; 5] = [Face::Front, Face::Top, Face::Bottom, Face::Left, Face::Right];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub label: String,
    /// A full copy, so a project file opens without any library.
    pub part: Part,
    pub face: Face,
    pub u: f64,
    pub v: f64,
    /// Quarter turns clockwise.
    #[serde(default)]
    pub turns: u8,
}

impl Item {
    pub fn body(&self) -> Shape {
        self.part.body.turned(self.turns)
    }
    pub fn hole(&self) -> Shape {
        self.part.hole.turned(self.turns)
    }
    /// Body centre in face coordinates.
    pub fn body_centre(&self) -> (f64, f64) {
        let (x, y) = self.part.offset;
        let (dx, dy) = match self.turns % 4 {
            0 => (x, y),
            1 => (-y, x),
            2 => (-x, -y),
            _ => (y, -x),
        };
        (self.u + dx, self.v + dy)
    }
}

/// A single line of text on the box, such as a control's name. It is drawn in
/// capitals with a built-in line font, so every export matches the screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Label {
    pub text: String,
    pub face: Face,
    /// Centre, in the panel's own coordinates (as for parts).
    pub u: f64,
    pub v: f64,
    /// Height of the capital letters.
    pub size: f64,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    /// Clockwise degrees, added to the way up of the panel it is on.
    #[serde(default)]
    pub rotation: f64,
}

impl Label {
    pub fn new(text: &str, face: Face, u: f64, v: f64, size: f64) -> Label {
        Label { text: text.into(), face, u, v, size, bold: false, italic: false, rotation: 0.0 }
    }
    /// The way up of each panel on the unfolded sheet: the top is upside down
    /// and the sides are turned to read along the box.
    pub fn panel_turn(face: Face) -> f64 {
        match face {
            Face::Front | Face::Bottom => 0.0,
            Face::Top => 180.0,
            Face::Left => 90.0,
            Face::Right => 270.0,
        }
    }
    /// Clockwise degrees on the sheet.
    pub fn sheet_turn(&self) -> f64 {
        (Self::panel_turn(self.face) + self.rotation).rem_euclid(360.0)
    }
    /// Width and height of the text before it is turned.
    pub fn size_mm(&self) -> (f64, f64) {
        crate::draw::text_size(&self.text, self.size)
    }
    /// Width and height of the box around it on the sheet, turned.
    pub fn sheet_extent(&self) -> (f64, f64) {
        let (w, h) = self.size_mm();
        let (s, c) = self.sheet_turn().to_radians().sin_cos();
        (w * c.abs() + h * s.abs(), w * s.abs() + h * c.abs())
    }
}

/// Settings that apply to all the text.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextOptions {
    /// Show the text on the layout (and check it).
    pub show: bool,
    /// Print the text on the drill template.
    pub in_template: bool,
    /// Letter height for new text.
    pub size: f64,
}

impl Default for TextOptions {
    fn default() -> Self {
        TextOptions { show: true, in_template: true, size: 4.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pcb {
    pub width: f64,
    pub length: f64,
    pub x: f64,
    pub y: f64,
}

/// A vector image laid over the face as a guide. The SVG is stored in the
/// project so that the file stays self-contained.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Artwork {
    pub name: String,
    pub svg: String,
    /// Centre, relative to the face centre.
    pub x: f64,
    pub y: f64,
    pub width: f64,
    /// Height divided by width.
    pub aspect: f64,
    pub opacity: f64,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub hidden: bool,
    /// Quarter turns clockwise. `width` and `aspect` are as shown, after turning.
    #[serde(default)]
    pub turns: u8,
    /// The part of the SVG that is shown (x, y, width, height in its own
    /// units), when it has been trimmed to its content.
    #[serde(default)]
    pub crop: Option<(f64, f64, f64, f64)>,
}

impl Artwork {
    /// The part of the SVG that is drawn, given the whole picture's size.
    pub fn source(&self, whole: (f64, f64)) -> (f64, f64, f64, f64) {
        self.crop.unwrap_or((0.0, 0.0, whole.0, whole.1))
    }

    /// Show `new` (x, y, width, height in the SVG's units) in place of what
    /// is shown now, keeping the picture's scale and its place on the box.
    pub fn show_part(&mut self, whole: (f64, f64), new: (f64, f64, f64, f64)) {
        let old = self.source(whole);
        let odd = self.turns % 2 == 1;
        // Millimetres per SVG unit, from the width as drawn before turning.
        let flat = if odd { self.height() } else { self.width };
        let k = flat / old.2;
        // Move the centre by the shift of the picture's centre, turned.
        let (dx, dy) = ((new.0 + new.2 / 2.0 - old.0 - old.2 / 2.0) * k, (new.1 + new.3 / 2.0 - old.1 - old.3 / 2.0) * k);
        let (s, c) = (90.0 * self.turns as f64).to_radians().sin_cos();
        self.x += dx * c - dy * s;
        self.y += dx * s + dy * c;
        let (fw, fh) = (new.2 * k, new.3 * k);
        let (w, h) = if odd { (fh, fw) } else { (fw, fh) };
        self.width = w;
        self.aspect = h / w;
        self.crop = if new == (0.0, 0.0, whole.0, whole.1) { None } else { Some(new) };
    }

    /// Turn a quarter clockwise about its centre.
    pub fn quarter(&mut self) {
        let (w, h) = (self.height(), self.width);
        self.turns = (self.turns + 1) % 4;
        self.width = w;
        self.aspect = h / w;
    }
    pub fn height(&self) -> f64 {
        self.width * self.aspect
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub title: String,
    pub enclosure: Enclosure,
    pub items: Vec<Item>,
    #[serde(default)]
    pub pcb: Option<Pcb>,
    /// Added to every hole size in the drill template (e.g. powder coat).
    #[serde(default)]
    pub hole_allowance: f64,
    /// False: the board's front (F) side faces the drilled face, so KiCad's
    /// view matches the view from outside. True: controls are on the back of
    /// the board, so the guide is mirrored left to right.
    #[serde(default)]
    pub mirror_pcb: bool,
    #[serde(default)]
    pub artwork: Option<Artwork>,
    #[serde(default)]
    pub labels: Vec<Label>,
    #[serde(default)]
    pub text: TextOptions,
}

impl Default for Project {
    fn default() -> Self {
        Project {
            title: "Untitled pedal".into(),
            enclosure: hammond("1590B"),
            items: vec![],
            pcb: None,
            hole_allowance: 0.0,
            mirror_pcb: false,
            artwork: None,
            labels: vec![],
            text: TextOptions::default(),
        }
    }
}

impl Project {
    pub fn next_label(&self, prefix: &str) -> String {
        (1..)
            .map(|n| format!("{prefix}{n}"))
            .find(|l| self.items.iter().all(|i| &i.label != l))
            .unwrap()
    }
    pub fn add(&mut self, part: Part, face: Face, u: f64, v: f64) -> usize {
        let label = self.next_label(&part.prefix);
        self.items.push(Item { label, part, face, u, v, turns: 0 });
        self.items.len() - 1
    }

    /// A small 1590BB layout used on first start and by the tests.
    pub fn example() -> Project {
        let lib = parts();
        let p = |n: &str| lib.iter().find(|p| p.name == n).unwrap().clone();
        let mut pr = Project { title: "Example".into(), enclosure: hammond("1590BB"), ..Default::default() };
        for u in [-25.0, 25.0] {
            pr.add(p("Pot 16mm"), Face::Front, u, -37.0);
        }
        pr.add(p("Pot 16mm"), Face::Front, 0.0, -18.0);
        pr.add(p("Toggle mini SPDT"), Face::Front, 0.0, 5.0);
        pr.add(p("LED 5mm (bare)"), Face::Front, 0.0, 22.0);
        pr.add(p("Footswitch 3PDT"), Face::Front, 0.0, 40.0);
        pr.add(p("Jack 1/4in compact"), Face::Right, -20.0, 17.0);
        pr.add(p("Jack 1/4in compact"), Face::Left, -20.0, 17.0);
        pr.add(p("DC jack 2.1mm (inside nut)"), Face::Top, 0.0, 17.0);
        pr.pcb = Some(Pcb { width: 70.0, length: 78.0, x: 0.0, y: -12.0 });
        pr
    }
}
