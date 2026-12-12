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
}

impl Enclosure {
    fn new(n: &str, width: f64, length: f64, depth: f64, wall: f64, taper: f64, boss: f64, r: f64) -> Self {
        Enclosure { name: n.into(), width, length, depth, wall, taper, boss, corner_radius: r, turned: false }
    }
    /// The same box turned a quarter: portrait to landscape or back.
    pub fn rotated(&self) -> Enclosure {
        Enclosure { width: self.length, length: self.width, turned: !self.turned, ..self.clone() }
    }
    /// As stored in the library.
    pub fn upright(&self) -> Enclosure {
        if self.turned { self.rotated() } else { self.clone() }
    }
    /// Half extents of the inside cavity at the face.
    pub fn inner_half(&self) -> (f64, f64) {
        (self.width / 2.0 - self.wall, self.length / 2.0 - self.wall)
    }
}

/// Figures as published at stompboxlayout.com/enclosures (from Hammond
/// drawings and STEP models), December 2026. Check against your own box.
pub fn enclosures() -> Vec<Enclosure> {
    vec![
        Enclosure::new("Hammond 1590A", 37.1, 91.2, 27.0, 1.8, 0.7, 4.0, 5.3),
        Enclosure::new("Hammond 1590B", 59.3, 111.2, 27.0, 2.0, 0.6, 4.0, 5.5),
        Enclosure::new("Hammond 125B (1590N1)", 63.6, 119.3, 35.8, 1.8, 1.0, 4.0, 4.5),
        Enclosure::new("Hammond 1590BB", 91.4, 116.9, 30.0, 2.3, 1.3, 4.0, 4.3),
        Enclosure::new("Hammond 1590XX", 119.4, 143.4, 35.2, 2.3, 0.9, 4.8, 5.0),
        Enclosure::new("Hammond 1590DD", 117.7, 185.7, 33.0, 2.5, 1.2, 4.4, 5.0),
    ]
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
        part("LED 3mm (bare)", "D", 3.2, C { d: 4.0 }, 6.0, None, true),
        part("LED 5mm (bare)", "D", 5.2, C { d: 6.0 }, 9.0, None, true),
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
}

impl Artwork {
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
}

impl Default for Project {
    fn default() -> Self {
        Project {
            title: "Untitled pedal".into(),
            enclosure: enclosures().remove(1),
            items: vec![],
            pcb: None,
            hole_allowance: 0.0,
            mirror_pcb: false,
            artwork: None,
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
        let mut pr = Project { title: "Example".into(), enclosure: enclosures().remove(3), ..Default::default() };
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
