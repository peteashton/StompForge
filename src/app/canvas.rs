//! The drawing of the box, and everything done to it with the mouse.

use super::menus::entry;
use super::{App, colour, theme};
use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use stompforge::arrange::*;
use stompforge::check::{Issue, bosses, check, overlap};
use stompforge::export::{from_sheet, sheet_shape, to_sheet};
use stompforge::model::*;

/// Pixels within which guides catch and handles can be grabbed.
const SNAP_PX: f32 = 7.0;
const HANDLES: [(i8, i8); 8] = [(-1, -1), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)];

pub struct View {
    zoom: f32,
    pan: Vec2,
    drag: Option<Drag>,
    /// Guides in use, to be drawn.
    guides: Vec<Target>,
    /// The panel being dragged on.
    face: Face,
    menu: Option<Menu>,
    pub cursor: String,
}

impl Default for View {
    fn default() -> Self {
        View { zoom: 1.0, pan: Vec2::ZERO, drag: None, guides: vec![], face: Face::Front, menu: None, cursor: String::new() }
    }
}

impl View {
    pub fn zoom_by(&mut self, k: f32) {
        self.zoom = (self.zoom * k).clamp(0.3, 8.0);
    }
    pub fn fit(&mut self) {
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
    }
}

enum Drag {
    Parts { lead: usize, grab: (f64, f64), start: Vec<(usize, (f64, f64))> },
    Pcb { grab: (f64, f64) },
    PcbHandle((i8, i8), Pcb),
    Art { grab: (f64, f64) },
    /// Resizing keeps the opposite corner still.
    ArtHandle { corner: (i8, i8), fixed: (f64, f64) },
    /// A line of text, carried by its centre.
    Label { grab: (f64, f64) },
    /// Resizing text from a corner scales it about its centre.
    LabelHandle { start: Label },
    Band { from: Pos2 },
}

#[derive(Clone, Copy)]
enum Menu {
    Part,
    Pcb,
    Art,
    Label,
    Empty(Option<(Face, f64, f64)>),
}

/// Screen transform for this frame.
#[derive(Clone, Copy)]
struct Map {
    origin: Pos2,
    scale: f32,
}

impl Map {
    fn scr(&self, p: (f64, f64)) -> Pos2 {
        self.origin + Vec2::new(p.0 as f32, p.1 as f32) * self.scale
    }
    fn mm(&self, p: Pos2) -> (f64, f64) {
        (((p.x - self.origin.x) / self.scale) as f64, ((p.y - self.origin.y) / self.scale) as f64)
    }
    fn area(&self, c: (f64, f64), w: f64, h: f64) -> Rect {
        Rect::from_center_size(self.scr(c), Vec2::new(w as f32, h as f32) * self.scale)
    }
    fn tol(&self) -> f64 {
        (SNAP_PX / self.scale) as f64
    }
}

/// Which panel is under a sheet position, in that panel's (u, v).
fn panel_at(e: &Enclosure, x: f64, y: f64) -> Option<(Face, f64, f64)> {
    let (hw, hl, d) = (e.width / 2.0, e.length / 2.0, e.depth);
    let face = match (x.abs() <= hw, y.abs() <= hl) {
        (true, true) => Face::Front,
        (true, false) if y.abs() <= hl + d => {
            if y < 0.0 { Face::Top } else { Face::Bottom }
        }
        (false, true) if x.abs() <= hw + d => {
            if x < 0.0 { Face::Left } else { Face::Right }
        }
        _ => return None,
    };
    let (u, v) = from_sheet(e, face, x, y);
    Some((face, u, v))
}

fn part_at(p: &Project, m: (f64, f64)) -> Option<usize> {
    p.items.iter().enumerate().rev().find_map(|(i, it)| {
        let (bu, bv) = it.body_centre();
        let c = to_sheet(&p.enclosure, it.face, bu, bv);
        let s = sheet_shape(it.face, it.body());
        // The hole counts too, for bodies that sit off to one side.
        let hit = |s: Shape, c| overlap(s, c, Shape::Circle { d: 0.5 }, m) > 0.0;
        (hit(s, c) || hit(sheet_shape(it.face, it.hole()), sheet_pos(p, i))).then_some(i)
    })
}

fn rect_of_pcb(map: Map, b: Pcb) -> Rect {
    map.area((b.x, b.y), b.width, b.length)
}

fn rect_of_art(map: Map, a: &Artwork) -> Rect {
    map.area((a.x, a.y), a.width, a.height())
}

/// Space left around text when picking it or drawing its box.
const TEXT_PAD: f64 = 0.8;

fn turn(p: (f64, f64), degrees: f64) -> (f64, f64) {
    let (s, c) = degrees.to_radians().sin_cos();
    (p.0 * c - p.1 * s, p.0 * s + p.1 * c)
}

fn label_centre(p: &Project, t: &Label) -> (f64, f64) {
    to_sheet(&p.enclosure, t.face, t.u, t.v)
}

/// A corner of the text's box, on the sheet.
fn label_corner(p: &Project, t: &Label, h: (i8, i8)) -> (f64, f64) {
    let (w, hh) = t.size_mm();
    let c = label_centre(p, t);
    let o = turn((h.0 as f64 * (w / 2.0 + TEXT_PAD), h.1 as f64 * (hh / 2.0 + TEXT_PAD)), t.sheet_turn());
    (c.0 + o.0, c.1 + o.1)
}

/// A sheet point in the text's own (unturned) frame, from its centre.
fn label_local(p: &Project, t: &Label, m: (f64, f64)) -> (f64, f64) {
    let c = label_centre(p, t);
    turn((m.0 - c.0, m.1 - c.1), -t.sheet_turn())
}

fn label_at(p: &Project, m: (f64, f64)) -> Option<usize> {
    if !p.text.show {
        return None;
    }
    p.labels.iter().enumerate().rev().find_map(|(i, t)| {
        let (w, h) = t.size_mm();
        let (x, y) = label_local(p, t, m);
        (x.abs() <= w / 2.0 + TEXT_PAD && y.abs() <= h / 2.0 + TEXT_PAD).then_some(i)
    })
}

fn label_handle_at(map: Map, p: &Project, t: &Label, at: Pos2) -> Option<(i8, i8)> {
    [(-1, -1), (1, -1), (1, 1), (-1, 1)].into_iter().find(|&h| map.scr(label_corner(p, t, h)).distance(at) <= SNAP_PX + 1.0)
}

fn handle_pos(r: Rect, h: (i8, i8)) -> Pos2 {
    r.center() + Vec2::new(h.0 as f32 * r.width() / 2.0, h.1 as f32 * r.height() / 2.0)
}

fn handle_at(r: Rect, p: Pos2, corners_only: bool) -> Option<(i8, i8)> {
    HANDLES
        .into_iter()
        .filter(|h| !corners_only || (h.0 != 0 && h.1 != 0))
        .find(|&h| handle_pos(r, h).distance(p) <= SNAP_PX + 1.0)
}

fn on_edge(r: Rect, p: Pos2) -> bool {
    r.expand(SNAP_PX * 0.8).contains(p) && !r.shrink(SNAP_PX * 0.8).contains(p)
}

fn handle_cursor(h: (i8, i8)) -> CursorIcon {
    match h {
        (0, _) => CursorIcon::ResizeVertical,
        (_, 0) => CursorIcon::ResizeHorizontal,
        (a, b) if a == b => CursorIcon::ResizeNwSe,
        _ => CursorIcon::ResizeNeSw,
    }
}

impl App {
    fn art_grabbable(&self) -> Option<&Artwork> {
        self.project.artwork.as_ref().filter(|a| !a.locked && !a.hidden)
    }

    /// Guide snapping, unless switched off or Alt is held.
    fn snapped(&self, c: (f64, f64), face: Face, moving: &[usize], map: Map, alt: bool) -> (f64, f64, Vec<Target>) {
        let guides = if self.settings.guides && !alt { targets(&self.project, face, moving) } else { vec![] };
        let grid = if alt { 0.0 } else { self.settings.grid };
        snap_on(&self.project.enclosure, face, c, &guides, map.tol(), grid)
    }

    /// Where the armed part would go with the pointer at `m`, and the guides
    /// that put it there.
    fn landing(&self, map: Map, m: (f64, f64), alt: bool) -> Option<(Face, f64, f64, Vec<Target>)> {
        let (face, ..) = panel_at(&self.project.enclosure, m.0, m.1)?;
        let (x, y, hits) = self.snapped(m, face, &[], map, alt);
        let (u, v) = from_sheet(&self.project.enclosure, face, x, y);
        Some((face, u, v, hits))
    }

    fn start_drag(&mut self, map: Map, at: Pos2, add: bool) {
        let m = map.mm(at);
        // Handles of whatever is selected come first.
        if let (true, Some(b)) = (self.pcb_selected, self.project.pcb) {
            if let Some(h) = handle_at(rect_of_pcb(map, b), at, false) {
                self.view.drag = Some(Drag::PcbHandle(h, b));
                return;
            }
        }
        if let (true, Some(a)) = (self.art_selected, self.art_grabbable()) {
            if let Some(h) = handle_at(rect_of_art(map, a), at, true) {
                let fixed = (a.x - h.0 as f64 * a.width / 2.0, a.y - h.1 as f64 * a.height() / 2.0);
                self.view.drag = Some(Drag::ArtHandle { corner: h, fixed });
                return;
            }
        }
        if let Some(t) = self.sel_label.and_then(|i| self.project.labels.get(i)).filter(|_| self.project.text.show) {
            if label_handle_at(map, &self.project, t, at).is_some() {
                self.view.drag = Some(Drag::LabelHandle { start: t.clone() });
                return;
            }
        }
        if let Some(i) = part_at(&self.project, m) {
            if add && !self.selected.contains(&i) {
                self.toggle_part(i);
            } else if !self.selected.contains(&i) {
                self.select_part(i);
            }
            let face = self.project.items[i].face;
            // Only parts on the same panel travel together.
            let start = self
                .selected
                .iter()
                .filter(|&&j| self.project.items[j].face == face)
                .map(|&j| (j, sheet_pos(&self.project, j)))
                .collect();
            let c = sheet_pos(&self.project, i);
            self.view.drag = Some(Drag::Parts { lead: i, grab: (c.0 - m.0, c.1 - m.1), start });
            return;
        }
        if let Some(i) = label_at(&self.project, m) {
            let c = label_centre(&self.project, &self.project.labels[i]);
            self.select_label(i);
            self.view.drag = Some(Drag::Label { grab: (c.0 - m.0, c.1 - m.1) });
            return;
        }
        if let Some(b) = self.project.pcb {
            let r = rect_of_pcb(map, b);
            if on_edge(r, at) || (self.pcb_selected && r.contains(at)) {
                self.clear_selection();
                self.pcb_selected = true;
                self.view.drag = Some(Drag::Pcb { grab: (b.x - m.0, b.y - m.1) });
                return;
            }
        }
        if let (true, Some(a)) = (self.art_selected, self.art_grabbable()) {
            if rect_of_art(map, a).contains(at) {
                self.view.drag = Some(Drag::Art { grab: (a.x - m.0, a.y - m.1) });
                return;
            }
        }
        if !add {
            self.clear_selection();
        }
        self.view.drag = Some(Drag::Band { from: at });
    }

    fn drag_to(&mut self, map: Map, at: Pos2, alt: bool) {
        let Some(drag) = self.view.drag.take() else { return };
        let m = map.mm(at);
        self.view.guides.clear();
        self.view.face = Face::Front;
        match &drag {
            Drag::Parts { lead, grab, start } => {
                let moving: Vec<usize> = start.iter().map(|s| s.0).collect();
                if let Some(&(_, from)) = start.iter().find(|s| s.0 == *lead) {
                    let centre = (m.0 + grab.0, m.1 + grab.1);
                    // The parts belong to whichever panel the one being held
                    // is over; off the box, they stay on the last one.
                    let face = panel_at(&self.project.enclosure, centre.0, centre.1).map_or(self.project.items[*lead].face, |p| p.0);
                    self.view.face = face;
                    let (x, y, hits) = self.snapped(centre, face, &moving, map, alt);
                    move_to(&mut self.project, start, face, x - from.0, y - from.1);
                    self.view.guides = hits;
                }
            }
            Drag::Pcb { grab } => {
                let guides = if self.settings.guides && !alt {
                    vec![
                        Target { axis: Axis::X, at: 0.0, source: Source::Enclosure },
                        Target { axis: Axis::Y, at: 0.0, source: Source::Enclosure },
                    ]
                } else {
                    vec![]
                };
                let grid = if alt { 0.0 } else { self.settings.grid };
                let (x, y, hits) = snap((m.0 + grab.0, m.1 + grab.1), &guides, map.tol(), grid);
                if let Some(b) = &mut self.project.pcb {
                    (b.x, b.y) = (x, y);
                    self.view.guides = hits;
                }
            }
            Drag::PcbHandle(h, start) => {
                let grid = if alt { 0.0 } else { self.settings.grid };
                self.project.pcb = Some(resize_pcb(*start, *h, m, grid));
            }
            Drag::Art { grab } => {
                let mut guides = vec![];
                if self.settings.guides && !alt {
                    for (c, source) in [(Some((0.0, 0.0)), Source::Enclosure), (self.project.pcb.map(|b| (b.x, b.y)), Source::Pcb)] {
                        if let Some(c) = c {
                            guides.push(Target { axis: Axis::X, at: c.0, source });
                            guides.push(Target { axis: Axis::Y, at: c.1, source });
                        }
                    }
                }
                let grid = if alt { 0.0 } else { self.settings.grid };
                let (x, y, hits) = snap((m.0 + grab.0, m.1 + grab.1), &guides, map.tol(), grid);
                if let Some(a) = &mut self.project.artwork {
                    (a.x, a.y) = (x, y);
                    self.view.guides = hits;
                }
            }
            Drag::ArtHandle { corner, fixed } => {
                if let Some(a) = &mut self.project.artwork {
                    let (hx, hy) = (corner.0 as f64, corner.1 as f64);
                    let width = ((m.0 - fixed.0) * hx).max((m.1 - fixed.1) * hy / a.aspect);
                    let grid = if alt { 0.0 } else { self.settings.grid };
                    a.width = if grid > 0.0 { (width / grid).round() * grid } else { width }.max(5.0);
                    a.x = fixed.0 + hx * a.width / 2.0;
                    a.y = fixed.1 + hy * a.height() / 2.0;
                }
            }
            Drag::Label { grab } => {
                if let Some(i) = self.sel_label.filter(|&i| i < self.project.labels.len()) {
                    let centre = (m.0 + grab.0, m.1 + grab.1);
                    let face = panel_at(&self.project.enclosure, centre.0, centre.1).map_or(self.project.labels[i].face, |p| p.0);
                    self.view.face = face;
                    let (x, y, hits) = self.snapped(centre, face, &[], map, alt);
                    let (u, v) = from_sheet(&self.project.enclosure, face, x, y);
                    // The text then turns to suit the panel it has landed on.
                    let t = &mut self.project.labels[i];
                    (t.face, t.u, t.v) = (face, u, v);
                    self.view.guides = hits;
                }
            }
            Drag::LabelHandle { start } => {
                if let Some(i) = self.sel_label.filter(|&i| i < self.project.labels.len()) {
                    let (w, h) = start.size_mm();
                    let (lx, ly) = label_local(&self.project, start, m);
                    let k = (lx.abs() / (w / 2.0 + TEXT_PAD)).max(ly.abs() / (h / 2.0 + TEXT_PAD));
                    let size = start.size * k;
                    self.project.labels[i].size = if alt { size } else { (size * 10.0).round() / 10.0 }.clamp(0.5, 60.0);
                }
            }
            Drag::Band { .. } => {}
        }
        self.view.drag = Some(drag);
    }

    fn end_drag(&mut self, map: Map, at: Option<Pos2>) {
        if let (Some(Drag::Band { from }), Some(to)) = (self.view.drag.take(), at) {
            let band = Rect::from_two_pos(from, to);
            for i in 0..self.project.items.len() {
                if band.contains(map.scr(sheet_pos(&self.project, i))) && !self.selected.contains(&i) {
                    self.selected.push(i);
                }
            }
        }
        self.view.guides.clear();
    }

    fn click(&mut self, map: Map, at: Pos2, add: bool, alt: bool) {
        let m = map.mm(at);
        if let Some(part) = self.armed.clone() {
            if let Some((face, u, v, _)) = self.landing(map, m, alt) {
                let i = self.project.add(part, face, u, v);
                self.select_part(i);
                // Shift keeps the part armed for placing several.
                if !add {
                    self.armed = None;
                }
                return;
            }
        }
        if self.armed_text {
            if let Some((face, u, v, _)) = self.landing(map, m, alt) {
                let size = self.project.text.size;
                self.project.labels.push(Label::new("Text", face, u, v, size));
                self.select_label(self.project.labels.len() - 1);
                self.editing_text = Some(self.project.labels.len() - 1);
                self.edit_fresh = true;
                if !add {
                    self.armed_text = false;
                }
                return;
            }
        }
        let pcb = self.project.pcb.map(|b| rect_of_pcb(map, b));
        if let Some(i) = part_at(&self.project, m) {
            if add { self.toggle_part(i) } else { self.select_part(i) }
        } else if let Some(i) = label_at(&self.project, m) {
            self.select_label(i);
        } else if pcb.is_some_and(|r| on_edge(r, at)) {
            self.clear_selection();
            self.pcb_selected = true;
        } else if self.art_grabbable().is_some_and(|a| rect_of_art(map, a).contains(at)) {
            self.clear_selection();
            self.art_selected = true;
        } else if pcb.is_some_and(|r| r.contains(at)) {
            self.clear_selection();
            self.pcb_selected = true;
        } else if !add {
            self.clear_selection();
        }
    }

    fn secondary_click(&mut self, map: Map, at: Pos2) {
        let m = map.mm(at);
        self.armed = None;
        self.armed_text = false;
        let pcb = self.project.pcb.map(|b| rect_of_pcb(map, b));
        self.view.menu = Some(if let Some(i) = part_at(&self.project, m) {
            if !self.selected.contains(&i) {
                self.select_part(i);
            }
            Menu::Part
        } else if let Some(i) = label_at(&self.project, m) {
            self.select_label(i);
            Menu::Label
        } else if pcb.is_some_and(|r| on_edge(r, at)) {
            self.clear_selection();
            self.pcb_selected = true;
            Menu::Pcb
        } else if self.art_selected && self.art_grabbable().is_some_and(|a| rect_of_art(map, a).contains(at)) {
            Menu::Art
        } else {
            self.clear_selection();
            Menu::Empty(panel_at(&self.project.enclosure, m.0, m.1))
        });
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(190.0);
        let Some(menu) = self.view.menu else { return };
        match menu {
            Menu::Part => {
                self.edit_entries(ui);
                ui.separator();
                self.arrange_entries(ui);
                ui.menu_button("Move to panel", |ui| {
                    for face in Face::ALL {
                        if entry(ui, true, &format!("{face:?}"), None) {
                            let depth = (self.project.enclosure.depth / 2.0).round();
                            for &i in &self.selected {
                                let it = &mut self.project.items[i];
                                if it.face != face {
                                    it.face = face;
                                    it.u = 0.0;
                                    it.v = if face == Face::Front { 0.0 } else { depth };
                                }
                            }
                        }
                    }
                });
            }
            Menu::Pcb => {
                self.pcb_entries(ui);
                // With the PCB over the artwork, offer both.
                if self.project.artwork.is_some() {
                    ui.separator();
                    ui.menu_button("Artwork", |ui| self.artwork_entries(ui));
                }
            }
            Menu::Art => self.artwork_entries(ui),
            Menu::Label => {
                self.edit_entries(ui);
                ui.separator();
                ui.menu_button("Centre on panel", |ui| {
                    for (x, y, name) in [(true, false, "Horizontally"), (false, true, "Vertically"), (true, true, "Both")] {
                        if entry(ui, true, name, None) {
                            self.centre_label(x, y);
                        }
                    }
                });
                ui.menu_button("Move to panel", |ui| {
                    for face in Face::ALL {
                        if entry(ui, true, &format!("{face:?}"), None) {
                            let depth = (self.project.enclosure.depth / 2.0).round();
                            if let Some(t) = self.sel_label.and_then(|i| self.project.labels.get_mut(i)) {
                                if t.face != face {
                                    t.face = face;
                                    t.u = 0.0;
                                    t.v = if face == Face::Front { 0.0 } else { depth };
                                }
                            }
                        }
                    }
                });
                if entry(ui, true, "Reset rotation", None) {
                    if let Some(t) = self.sel_label.and_then(|i| self.project.labels.get_mut(i)) {
                        t.rotation = 0.0;
                    }
                }
            }
            Menu::Empty(at) => {
                if let Some((face, u, v)) = at {
                    let grid = self.settings.grid.max(0.1);
                    let (u, v) = ((u / grid).round() * grid + 0.0, (v / grid).round() * grid + 0.0);
                    ui.menu_button("Add part here", |ui| {
                        for p in parts().into_iter().chain(self.library.parts.clone()) {
                            if entry(ui, true, &p.name, None) {
                                let i = self.project.add(p, face, u, v);
                                self.select_part(i);
                            }
                        }
                    });
                }
                if entry(ui, !self.clipboard.is_empty(), "Paste", None) {
                    self.paste(self.clipboard.clone());
                }
                if entry(ui, !self.project.items.is_empty(), "Select all", None) {
                    self.select_all();
                }
                ui.separator();
                ui.menu_button("PCB outline", |ui| self.pcb_entries(ui));
                ui.menu_button("Artwork", |ui| self.artwork_entries(ui));
                if entry(ui, true, "Rotate enclosure", None) {
                    self.rotate_enclosure();
                }
                if entry(ui, true, "Rotate enclosure and controls", None) {
                    self.rotate_with_contents();
                }
                if entry(ui, true, "Fit to window", None) {
                    self.view.fit();
                }
            }
        }
    }

    pub fn canvas(&mut self, ui: &mut egui::Ui, issues: &[Issue]) {
        // What was typed into the box over the text, last frame.
        if let Some((n, text, done)) = self.pending_edit.take() {
            if n < self.project.labels.len() {
                if done && text.trim().is_empty() {
                    self.project.labels.remove(n);
                    self.clear_selection();
                } else {
                    self.project.labels[n].text = text;
                    if done {
                        self.editing_text = None;
                    }
                }
            }
        }
        let e = self.project.enclosure.clone();
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let span = Vec2::new((e.width + 2.0 * e.depth) as f32, (e.length + 2.0 * e.depth) as f32);
        let base = (resp.rect.width() / span.x).min(resp.rect.height() / span.y) * 0.94;
        if let Some(pos) = resp.hover_pos() {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta(), i.zoom_delta()));
            self.view.pan += scroll;
            if pinch != 1.0 {
                let old = self.view.zoom;
                self.view.zoom_by(pinch);
                let rel = pos - resp.rect.center() - self.view.pan;
                self.view.pan += rel * (1.0 - self.view.zoom / old);
            }
        }
        if resp.dragged_by(PointerButton::Secondary) || resp.dragged_by(PointerButton::Middle) {
            self.view.pan += resp.drag_delta();
        }
        let map = Map { origin: resp.rect.center() + self.view.pan, scale: (base * self.view.zoom).max(0.5) };

        // Mouse handling comes before drawing so the picture is current.
        let (add, alt, press) = ui.input(|i| (i.modifiers.shift || i.modifiers.command, i.modifiers.alt, i.pointer.press_origin()));
        if let Some(pos) = resp.interact_pointer_pos() {
            if resp.clicked() {
                self.click(map, pos, add, alt);
            }
            if resp.double_clicked() {
                if let Some(i) = label_at(&self.project, map.mm(pos)) {
                    self.select_label(i);
                    self.editing_text = Some(i);
                    self.edit_fresh = true;
                }
            }
            if resp.drag_started_by(PointerButton::Primary) {
                self.start_drag(map, press.unwrap_or(pos), add);
            }
            if resp.dragged_by(PointerButton::Primary) {
                self.drag_to(map, pos, alt);
            }
            if resp.secondary_clicked() {
                self.secondary_click(map, pos);
            }
        }
        if resp.drag_stopped_by(PointerButton::Primary) {
            self.end_drag(map, resp.interact_pointer_pos());
        }
        resp.context_menu(|ui| self.menu(ui));

        let dark = ui.visuals().dark_mode;
        let ink = ui.visuals().text_color();
        let faint = ui.visuals().weak_text_color();
        let accent = theme::accent();
        let metal = if dark { Color32::from_gray(52) } else { Color32::from_gray(222) };
        let line = Stroke::new(1.0, faint);

        // A part waiting to be placed is shown, snapped and fit-checked, as if
        // it were already there under the pointer.
        let mut guides = self.view.guides.clone();
        let mut guide_face = self.view.face;
        let ghost = self.armed.as_ref().filter(|_| self.view.drag.is_none()).and_then(|part| {
            let (face, u, v, hits) = self.landing(map, map.mm(resp.hover_pos()?), alt)?;
            (guides, guide_face) = (hits, face);
            let mut with = self.project.clone();
            let i = with.add(part.clone(), face, u, v);
            let issues = check(&with);
            Some((with, issues, i))
        });
        let (shown, issues, ghost) = match &ghost {
            Some((with, issues, i)) => (with, issues.as_slice(), Some(*i)),
            None => (&self.project, issues, None),
        };

        // Panels.
        let (w, l, d) = (e.width, e.length, e.depth);
        let panels = [
            (Face::Front, (0.0, 0.0), w, l),
            (Face::Top, (0.0, -l / 2.0 - d / 2.0), w, d),
            (Face::Bottom, (0.0, l / 2.0 + d / 2.0), w, d),
            (Face::Left, (-w / 2.0 - d / 2.0, 0.0), d, l),
            (Face::Right, (w / 2.0 + d / 2.0, 0.0), d, l),
        ];
        for (face, c, pw, ph) in panels {
            let r = if face == Face::Front { e.corner_radius as f32 * map.scale } else { 0.0 };
            painter.rect(map.area(c, pw, ph), r, metal, line, StrokeKind::Inside);
        }

        if let Some(a) = self.project.artwork.as_ref().filter(|a| !a.hidden) {
            let px = a.width as f32 * map.scale * ui.ctx().pixels_per_point();
            if let Some(id) = self.art.texture(ui.ctx(), a, px) {
                let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                painter.image(id, rect_of_art(map, a), uv, Color32::WHITE.gamma_multiply(a.opacity as f32));
            }
        }

        for (face, c, _, ph) in panels {
            let at = map.scr((c.0, c.1 - ph / 2.0)) + Vec2::new(0.0, 3.0);
            painter.text(at, Align2::CENTER_TOP, format!("{face:?}"), FontId::proportional(11.0), faint);
        }
        let (ix, iy) = e.inner_half();
        painter.rect_stroke(map.area((0.0, 0.0), 2.0 * ix, 2.0 * iy), 0.0, Stroke::new(0.5, faint), StrokeKind::Middle);
        for (s, c) in bosses(&e) {
            painter.rect_filled(map.area(c, s.size().0, s.size().1), 2.0, faint.gamma_multiply(0.4));
        }
        if let Some(b) = self.project.pcb {
            let cyan = Color32::from_rgb(0, 165, 195);
            let width = if self.pcb_selected { 2.5 } else { 1.5 };
            painter.rect(rect_of_pcb(map, b), 0.0, cyan.gamma_multiply(0.10), Stroke::new(width, cyan), StrokeKind::Middle);
            let at = rect_of_pcb(map, b).left_top() + Vec2::new(4.0, 2.0);
            painter.text(at, Align2::LEFT_TOP, "PCB", FontId::proportional(11.0), cyan);
        }

        let draw = |c: (f64, f64), s: Shape, fill: Color32, stroke: Stroke| match s {
            Shape::Circle { d } => {
                painter.circle(map.scr(c), d as f32 / 2.0 * map.scale, fill, stroke);
            }
            Shape::Rect { w, h } => {
                painter.rect(map.area(c, w, h), 1.0, fill, stroke, StrokeKind::Middle);
            }
        };
        for (i, it) in shown.items.iter().enumerate() {
            let worst = issues.iter().filter(|x| x.items.contains(&i)).map(|x| x.severity).max();
            let tint = match worst {
                Some(s) => colour(s),
                None if it.part.board => Color32::from_rgb(60, 130, 200),
                None => Color32::from_rgb(140, 120, 180),
            };
            let (bu, bv) = it.body_centre();
            let body = to_sheet(&e, it.face, bu, bv);
            let chosen = self.selected.contains(&i) || ghost == Some(i);
            let width = if chosen { 3.0 } else { 1.2 };
            draw(body, sheet_shape(it.face, it.body()), tint.gamma_multiply(0.22), Stroke::new(width, tint));
            let c = to_sheet(&e, it.face, it.u, it.v);
            if let (true, Some(k)) = (self.settings.knobs, it.part.knob) {
                draw(c, Shape::Circle { d: k }, Color32::TRANSPARENT, Stroke::new(0.7, faint));
            }
            draw(c, sheet_shape(it.face, it.hole()), ui.visuals().extreme_bg_color, Stroke::new(1.2, ink));
            let p = map.scr(c);
            // The cross fills the hole, and grows with the zoom.
            let (hw, hh) = sheet_shape(it.face, it.hole()).size();
            let (rx, ry) = (hw as f32 / 2.0 * map.scale, hh as f32 / 2.0 * map.scale);
            painter.line_segment([p - Vec2::X * rx, p + Vec2::X * rx], Stroke::new(0.8, ink));
            painter.line_segment([p - Vec2::Y * ry, p + Vec2::Y * ry], Stroke::new(0.8, ink));
            let size = sheet_shape(it.face, it.body()).size();
            if chosen {
                painter.rect_stroke(map.area(body, size.0, size.1).expand(4.0), 3.0, Stroke::new(1.0, accent), StrokeKind::Middle);
            }
            // The name sits inside the bottom edge of the part, turned to read the
            // right way up on the panel it is on.
            let turn = Label::panel_turn(it.face).to_radians();
            let (sin, cos) = (turn.sin() as f32, turn.cos() as f32);
            let spin = |v: Vec2| Vec2::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos);
            let half = if Label::panel_turn(it.face) % 180.0 == 90.0 { size.0 } else { size.1 } as f32 * map.scale / 2.0;
            let galley = painter.layout_no_wrap(it.label.clone(), FontId::proportional(12.0), ink);
            let anchor = map.scr(body) + spin(Vec2::new(0.0, half - 2.0));
            let corner = anchor + spin(Vec2::new(-galley.size().x / 2.0, -galley.size().y));
            painter.add(egui::epaint::TextShape::new(corner, galley, ink).with_angle(turn as f32));
        }

        // Text: drawn with the same line font the exports use.
        let text_line = |t: &Label, colour: Color32, width: f32| {
            let centre = label_centre(&self.project, t);
            for (a, b) in stompforge::draw::text_strokes(&t.text, t.size, t.bold, t.italic) {
                let at = |p: (f64, f64)| {
                    let r = turn(p, t.sheet_turn());
                    map.scr((centre.0 + r.0, centre.1 + r.1))
                };
                painter.line_segment([at(a), at(b)], Stroke::new(width, colour));
            }
        };
        if self.project.text.show {
            for (n, t) in self.project.labels.iter().enumerate() {
                let worst = issues.iter().filter(|x| x.labels.contains(&n)).map(|x| x.severity).max();
                let colour = if self.sel_label == Some(n) { accent } else { worst.map_or(ink, super::colour) };
                if self.editing_text != Some(n) {
                    text_line(t, colour, (1.2 + 0.05 * t.size as f32 * map.scale / 4.0).min(3.0));
                }
                if self.sel_label == Some(n) {
                    let corners: Vec<Pos2> = [(-1, -1), (1, -1), (1, 1), (-1, 1)].iter().map(|&h| map.scr(label_corner(&self.project, t, h))).collect();
                    painter.add(egui::Shape::closed_line(corners.clone(), Stroke::new(1.0, accent)));
                    for p in corners {
                        painter.rect(Rect::from_center_size(p, Vec2::splat(8.0)), 2.0, Color32::WHITE, Stroke::new(1.5, accent), StrokeKind::Middle);
                    }
                }
            }
            // The text tool shows what it would place.
            if let (true, None, Some(pos)) = (self.armed_text, &self.view.drag, resp.hover_pos()) {
                if let Some((face, u, v, hits)) = self.landing(map, map.mm(pos), alt) {
                    (guides, guide_face) = (hits, face);
                    let preview = Label::new("Text", face, u, v, self.project.text.size);
                    text_line(&preview, accent, 1.5);
                    self.view.cursor = format!("{face:?}   {u:.1}, {v:.1} mm");
                }
            }
        }

        // Editing text where it sits: a box over the text, then back to the line font.
        let mut edited: Option<(usize, String, bool)> = None;
        if let Some(n) = self.editing_text.filter(|&n| n < self.project.labels.len() && self.project.text.show) {
            let t = &self.project.labels[n];
            let centre = map.scr(label_centre(&self.project, t));
            let wide = (t.size_mm().0 as f32 * map.scale + 40.0).max(90.0);
            let id = ui.scope_id().with(("canvas text", n));
            let mut buf = t.text.clone();
            let edit = egui::TextEdit::singleline(&mut buf)
                .id(id)
                .font(FontId::proportional(14.0))
                .align(egui::Align2::CENTER_CENTER)
                .desired_width(wide);
            let r = ui.put(Rect::from_center_size(centre, Vec2::new(wide, 24.0)), edit);
            if self.edit_fresh {
                self.edit_fresh = false;
                r.request_focus();
                if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
                    let n = buf.chars().count();
                    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n))));
                    state.store(ui.ctx(), id);
                }
            }
            edited = Some((n, buf, r.lost_focus()));
        }
        self.pending_edit = edited;

        // Handles for resizing.
        let handles = |r: Rect, corners_only: bool| {
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, accent), StrokeKind::Middle);
            for h in HANDLES {
                if !corners_only || (h.0 != 0 && h.1 != 0) {
                    let at = Rect::from_center_size(handle_pos(r, h), Vec2::splat(8.0));
                    painter.rect(at, 2.0, Color32::WHITE, Stroke::new(1.5, accent), StrokeKind::Middle);
                }
            }
        };
        if let (true, Some(b)) = (self.pcb_selected, self.project.pcb) {
            handles(rect_of_pcb(map, b), false);
        }
        if let (true, Some(a)) = (self.art_selected, self.art_grabbable()) {
            handles(rect_of_art(map, a), true);
        }

        let turned = if e.width > e.length { "landscape" } else { "portrait" };
        let title = format!("{}  ·  {turned}", e.name);
        painter.text(resp.rect.left_top() + Vec2::new(10.0, 6.0), Align2::LEFT_TOP, title, FontId::proportional(13.0), faint);

        // Guides: the line snapped to, and an outline of what it belongs to.
        let guide = if dark { Color32::from_rgb(60, 220, 100) } else { Color32::from_rgb(20, 150, 60) };
        let outline = |r: Rect| {
            painter.rect_stroke(r.expand(2.0), 3.0, Stroke::new(2.0, guide), StrokeKind::Outside);
        };
        for t in &guides {
            let [a, b] = match t.axis {
                Axis::X => {
                    let x = map.scr((t.at, 0.0)).x;
                    [Pos2::new(x, resp.rect.top()), Pos2::new(x, resp.rect.bottom())]
                }
                Axis::Y => {
                    let y = map.scr((0.0, t.at)).y;
                    [Pos2::new(resp.rect.left(), y), Pos2::new(resp.rect.right(), y)]
                }
            };
            painter.line_segment([a, b], Stroke::new(1.0, guide));
            match t.source {
                Source::Enclosure => {
                    if let Some(&(_, c, pw, ph)) = panels.iter().find(|p| p.0 == guide_face) {
                        outline(map.area(c, pw, ph));
                    }
                }
                Source::Pcb => {
                    if let Some(b) = self.project.pcb {
                        outline(rect_of_pcb(map, b));
                    }
                }
                Source::Item(i) => {
                    if let Some(it) = self.project.items.get(i) {
                        let (bu, bv) = it.body_centre();
                        let s = sheet_shape(it.face, it.body()).size();
                        outline(map.area(to_sheet(&e, it.face, bu, bv), s.0, s.1));
                    }
                }
            }
        }

        // Rubber band, part ghost, cursor shape and position readout.
        let hover = resp.hover_pos();
        if let (Some(Drag::Band { from }), Some(to)) = (&self.view.drag, resp.interact_pointer_pos()) {
            let band = Rect::from_two_pos(*from, to);
            painter.rect(band, 0.0, accent.gamma_multiply(0.12), Stroke::new(1.0, accent), StrokeKind::Middle);
        }
        self.view.cursor.clear();
        let Some(pos) = hover else { return };
        let m = map.mm(pos);
        if let Some((face, u, v)) = panel_at(&e, m.0, m.1) {
            self.view.cursor = format!("{face:?}   {u:.1}, {v:.1} mm");
        }
        if let Some(it) = ghost.and_then(|i| shown.items.get(i)) {
            self.view.cursor = format!("{:?}   {:.1}, {:.1} mm", it.face, it.u + 0.0, it.v + 0.0);
        }
        if self.armed_text {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            return;
        }
        if let Some(p) = &self.armed {
            let (w, h) = p.body.size();
            let stroke = Stroke::new(1.0, ink);
            match p.body {
                _ if ghost.is_some() => {}
                Shape::Circle { .. } => {
                    painter.circle_stroke(pos, w as f32 / 2.0 * map.scale, stroke);
                }
                Shape::Rect { .. } => {
                    painter.rect_stroke(Rect::from_center_size(pos, Vec2::new(w as f32, h as f32) * map.scale), 1.0, stroke, StrokeKind::Middle);
                }
            }
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            return;
        }
        let pcb_handle = self.project.pcb.filter(|_| self.pcb_selected).and_then(|b| handle_at(rect_of_pcb(map, b), pos, false));
        let art_handle = self.art_grabbable().filter(|_| self.art_selected).and_then(|a| handle_at(rect_of_art(map, a), pos, true));
        let text_handle = self.sel_label.and_then(|i| self.project.labels.get(i)).and_then(|t| label_handle_at(map, &self.project, t, pos));
        if text_handle.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeNwSe);
        } else if let Some(h) = pcb_handle.or(art_handle) {
            ui.ctx().set_cursor_icon(handle_cursor(h));
        } else if part_at(&self.project, m).is_some() || label_at(&self.project, m).is_some() || self.project.pcb.is_some_and(|b| on_edge(rect_of_pcb(map, b), pos)) {
            ui.ctx().set_cursor_icon(CursorIcon::Move);
        }
    }
}
