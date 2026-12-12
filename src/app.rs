//! The egui front end.

use crate::check::{bosses, check, Issue, Severity};
use crate::export::{export_all, sheet_shape, to_sheet};
use crate::model::*;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::path::PathBuf;

/// The user's own parts and enclosures, kept between projects.
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Library {
    parts: Vec<Part>,
    enclosures: Vec<Enclosure>,
}

fn library_path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("stompforge").join("library.json"))
}

pub struct App {
    project: Project,
    path: Option<PathBuf>,
    library: Library,
    selected: Option<usize>,
    armed: Option<Part>,
    drag: Option<(usize, f64, f64)>,
    snap: f64,
    zoom: f32,
    pan: Vec2,
    status: String,
    new_part: Option<Part>,
    undo: Vec<Project>,
    redo: Vec<Project>,
    committed: Project,
    saved: Project,
}

pub fn run(file: Option<PathBuf>) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 820.0]),
        ..Default::default()
    };
    eframe::run_native("StompForge", options, Box::new(move |_| Ok(Box::new(App::new(file)))))
}

fn num(ui: &mut egui::Ui, label: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>) {
    ui.label(label);
    ui.add(egui::DragValue::new(v).range(range).speed(0.1).max_decimals(2).suffix(" mm"));
    ui.end_row();
}

fn shape_editor(ui: &mut egui::Ui, id: &str, s: &mut Shape) {
    let (w, h) = s.size();
    ui.label(id);
    ui.horizontal(|ui| {
        if ui.radio(matches!(s, Shape::Circle { .. }), "circle").clicked() {
            *s = Shape::Circle { d: w };
        }
        if ui.radio(matches!(s, Shape::Rect { .. }), "rectangle").clicked() {
            *s = Shape::Rect { w, h };
        }
    });
    ui.end_row();
    match s {
        Shape::Circle { d } => num(ui, "  diameter", d, 0.5..=200.0),
        Shape::Rect { w, h } => {
            num(ui, "  width", w, 0.5..=200.0);
            num(ui, "  height", h, 0.5..=200.0);
        }
    }
}

fn part_editor(ui: &mut egui::Ui, p: &mut Part) {
    ui.label("Name");
    ui.text_edit_singleline(&mut p.name);
    ui.end_row();
    ui.label("Label prefix");
    ui.text_edit_singleline(&mut p.prefix);
    ui.end_row();
    shape_editor(ui, "Hole", &mut p.hole);
    shape_editor(ui, "Body", &mut p.body);
    num(ui, "Body offset x", &mut p.offset.0, -100.0..=100.0);
    num(ui, "Body offset y", &mut p.offset.1, -100.0..=100.0);
    num(ui, "Depth behind panel", &mut p.depth, 0.0..=150.0);
    for (name, field, start) in [("Knob / cap", &mut p.knob, 19.0), ("PCB standoff", &mut p.standoff, 7.0)] {
        ui.label(name);
        ui.horizontal(|ui| {
            let mut on = field.is_some();
            if ui.checkbox(&mut on, "").changed() {
                *field = on.then_some(start);
            }
            if let Some(v) = field {
                ui.add(egui::DragValue::new(v).range(0.0..=100.0).speed(0.1).suffix(" mm"));
            }
        });
        ui.end_row();
    }
    ui.label("Mounting");
    ui.checkbox(&mut p.board, "soldered to the PCB");
    ui.end_row();
}

impl App {
    fn new(file: Option<PathBuf>) -> Self {
        let library = library_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let project = Project::example();
        let mut app = App {
            committed: project.clone(),
            saved: project.clone(),
            project,
            path: None,
            library,
            selected: None,
            armed: None,
            drag: None,
            snap: 0.5,
            zoom: 1.0,
            pan: Vec2::ZERO,
            status: "Pick a part on the left, then click on the box. Drag to move.".into(),
            new_part: None,
            undo: vec![],
            redo: vec![],
        };
        if let Some(f) = file {
            app.load(f);
        }
        app
    }

    fn set_project(&mut self, p: Project) {
        self.committed = p.clone();
        self.saved = p.clone();
        self.project = p;
        self.selected = None;
        self.undo.clear();
        self.redo.clear();
    }

    fn load(&mut self, path: PathBuf) {
        let read = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|s| serde_json::from_str::<Project>(&s).map_err(|e| e.to_string()));
        match read {
            Ok(p) => {
                self.set_project(p);
                self.status = format!("Opened {}", path.display());
                self.path = Some(path);
            }
            Err(e) => self.status = format!("Could not open {}: {e}", path.display()),
        }
    }

    fn save(&mut self, choose: bool) {
        let path = match (&self.path, choose) {
            (Some(p), false) => Some(p.clone()),
            _ => rfd::FileDialog::new()
                .add_filter("StompForge project", &["json"])
                .set_file_name(format!("{}.json", self.project.title))
                .save_file(),
        };
        let Some(path) = path else { return };
        let json = serde_json::to_string_pretty(&self.project).expect("project serialises");
        match std::fs::write(&path, json) {
            Ok(()) => {
                self.saved = self.project.clone();
                self.status = format!("Saved {}", path.display());
                self.path = Some(path);
            }
            Err(e) => self.status = format!("Save failed: {e}"),
        }
    }

    /// True if it is fine to throw away the current project.
    fn may_discard(&self) -> bool {
        self.project == self.saved
            || rfd::MessageDialog::new()
                .set_title("Unsaved changes")
                .set_description("Discard the changes you have not saved?")
                .set_buttons(rfd::MessageButtons::YesNo)
                .show()
                == rfd::MessageDialogResult::Yes
    }

    fn save_library(&mut self) {
        let Some(path) = library_path() else { return };
        let result = std::fs::create_dir_all(path.parent().unwrap())
            .and_then(|()| std::fs::write(&path, serde_json::to_string_pretty(&self.library).unwrap()));
        if let Err(e) = result {
            self.status = format!("Could not save your library: {e}");
        }
    }

    /// Record an undo step once an edit (including a whole drag) has finished.
    fn history(&mut self, busy: bool) {
        if !busy && self.project != self.committed {
            self.undo.push(std::mem::replace(&mut self.committed, self.project.clone()));
            self.redo.clear();
        }
    }

    fn step(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some(p) = from.pop() {
            to.push(std::mem::replace(&mut self.project, p));
            self.committed = self.project.clone();
            self.selected = None;
        }
    }

    fn delete_selected(&mut self) {
        if let Some(i) = self.selected.take() {
            if i < self.project.items.len() {
                self.project.items.remove(i);
            }
        }
    }

    fn snapped(&self, v: f64) -> f64 {
        if self.snap > 0.0 {
            (v / self.snap).round() * self.snap
        } else {
            v
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let pressed = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) {
            self.step(false);
        } else if pressed(Modifiers::COMMAND, Key::Z) {
            self.step(true);
        }
        if pressed(Modifiers::COMMAND, Key::S) {
            self.save(false);
        }
        if pressed(Modifiers::NONE, Key::Escape) {
            self.armed = None;
            self.selected = None;
        }
        if pressed(Modifiers::NONE, Key::Delete) || pressed(Modifiers::NONE, Key::Backspace) {
            self.delete_selected();
        }
        let Some(i) = self.selected else { return };
        let step = if self.snap > 0.0 { self.snap } else { 0.1 };
        for (key, dx, dy) in [(Key::ArrowLeft, -1.0, 0.0), (Key::ArrowRight, 1.0, 0.0), (Key::ArrowUp, 0.0, -1.0), (Key::ArrowDown, 0.0, 1.0)] {
            if pressed(Modifiers::NONE, key) {
                let it = &mut self.project.items[i];
                // Arrows move the way they point on screen, on every panel.
                let (du, dv) = match it.face {
                    Face::Front | Face::Bottom => (dx, dy),
                    Face::Top => (dx, -dy),
                    Face::Left => (dy, -dx),
                    Face::Right => (dy, dx),
                };
                it.u += du * step;
                it.v += dv * step;
            }
        }
        if pressed(Modifiers::NONE, Key::R) {
            let it = &mut self.project.items[i];
            it.turns = (it.turns + 1) % 4;
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("New").clicked() && self.may_discard() {
                let p = Project { enclosure: self.project.enclosure.clone(), ..Default::default() };
                self.set_project(p);
                self.path = None;
            }
            if ui.button("Open…").clicked() && self.may_discard() {
                if let Some(f) = rfd::FileDialog::new().add_filter("StompForge project", &["json"]).pick_file() {
                    self.load(f);
                }
            }
            if ui.button("Save").clicked() {
                self.save(false);
            }
            if ui.button("Save as…").clicked() {
                self.save(true);
            }
            if ui.button("Export all…").clicked() {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.status = match export_all(&self.project, &dir) {
                        Ok(f) => format!("Wrote {} files to {}", f.len(), dir.display()),
                        Err(e) => format!("Export failed: {e}"),
                    };
                }
            }
            ui.separator();
            if ui.add_enabled(!self.undo.is_empty(), egui::Button::new("Undo")).clicked() {
                self.step(true);
            }
            if ui.add_enabled(!self.redo.is_empty(), egui::Button::new("Redo")).clicked() {
                self.step(false);
            }
            ui.separator();
            ui.label("Snap");
            egui::ComboBox::from_id_salt("snap")
                .width(70.0)
                .selected_text(if self.snap > 0.0 { format!("{} mm", self.snap) } else { "off".into() })
                .show_ui(ui, |ui| {
                    for (v, n) in [(0.0, "off"), (0.1, "0.1 mm"), (0.5, "0.5 mm"), (1.0, "1 mm"), (1.27, "1.27 mm"), (2.54, "2.54 mm")] {
                        ui.selectable_value(&mut self.snap, v, n);
                    }
                });
            if ui.button("Fit view").clicked() {
                self.zoom = 1.0;
                self.pan = Vec2::ZERO;
            }
            if self.project != self.saved {
                ui.label("• unsaved changes");
            }
        });
    }

    fn left_panel(&mut self, ui: &mut egui::Ui) {
        ui.heading("Enclosure");
        let presets: Vec<Enclosure> = enclosures().into_iter().chain(self.library.enclosures.clone()).collect();
        egui::ComboBox::from_id_salt("enclosure")
            .width(220.0)
            .selected_text(self.project.enclosure.name.clone())
            .show_ui(ui, |ui| {
                for e in &presets {
                    ui.selectable_value(&mut self.project.enclosure, e.clone(), &e.name);
                }
            });
        ui.collapsing("Dimensions / custom", |ui| {
            let mut e = self.project.enclosure.clone();
            egui::Grid::new("dims").show(ui, |ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut e.name);
                ui.end_row();
                num(ui, "Width", &mut e.width, 20.0..=500.0);
                num(ui, "Height (length)", &mut e.length, 20.0..=500.0);
                num(ui, "Depth", &mut e.depth, 10.0..=200.0);
                num(ui, "Wall", &mut e.wall, 0.0..=10.0);
                num(ui, "Draft per side", &mut e.taper, 0.0..=10.0);
                num(ui, "Corner boss", &mut e.boss, 0.0..=20.0);
                num(ui, "Corner radius", &mut e.corner_radius, 0.0..=30.0);
            });
            // An edited preset must not keep claiming to be that preset.
            if e != self.project.enclosure && presets.iter().any(|p| p.name == e.name) {
                e.name = format!("{} (modified)", e.name);
            }
            self.project.enclosure = e;
            if ui.button("Keep in my library").clicked() {
                let e = self.project.enclosure.clone();
                self.library.enclosures.retain(|x| x.name != e.name);
                self.library.enclosures.push(e);
                self.save_library();
            }
        });
        ui.separator();
        ui.heading("Parts");
        let builtin = parts();
        let mine = self.library.parts.clone();
        for (i, p) in builtin.iter().chain(mine.iter()).enumerate() {
            let on = self.armed.as_ref() == Some(p);
            ui.horizontal(|ui| {
                if ui.selectable_label(on, &p.name).clicked() {
                    self.armed = (!on).then(|| p.clone());
                }
                if i >= builtin.len() && ui.small_button("✖").on_hover_text("Remove from my library").clicked() {
                    self.library.parts.remove(i - builtin.len());
                    self.save_library();
                }
            });
        }
        if ui.button("Define a new part…").clicked() {
            let mut p = parts()[1].clone();
            p.name = "My part".into();
            p.prefix = "X".into();
            self.new_part = Some(p);
        }
    }

    fn right_panel(&mut self, ui: &mut egui::Ui, issues: &[Issue]) {
        ui.heading("Project");
        egui::Grid::new("project").show(ui, |ui| {
            ui.label("Title");
            ui.text_edit_singleline(&mut self.project.title);
            ui.end_row();
            num(ui, "Hole allowance", &mut self.project.hole_allowance, 0.0..=2.0);
        });
        let mut has_pcb = self.project.pcb.is_some();
        if ui.checkbox(&mut has_pcb, "PCB outline").changed() {
            let e = &self.project.enclosure;
            self.project.pcb = has_pcb.then(|| Pcb { width: e.width - 14.0, length: e.length * 0.6, x: 0.0, y: -e.length * 0.12 });
        }
        if let Some(b) = &mut self.project.pcb {
            egui::Grid::new("pcb").show(ui, |ui| {
                num(ui, "  width", &mut b.width, 5.0..=500.0);
                num(ui, "  height", &mut b.length, 5.0..=500.0);
                num(ui, "  centre x", &mut b.x, -250.0..=250.0);
                num(ui, "  centre y", &mut b.y, -250.0..=250.0);
            });
        }
        ui.checkbox(&mut self.project.mirror_pcb, "Mirror PCB guides")
            .on_hover_text("Tick if the controls are on the BACK (B.Cu) side of the board. Leave clear if the front (F.Cu) side faces the drilled face.");
        ui.separator();

        ui.heading("Selected part");
        match self.selected.filter(|&i| i < self.project.items.len()) {
            None => {
                ui.label("Nothing selected.");
            }
            Some(i) => {
                let mut duplicate = false;
                let mut delete = false;
                let mut keep = None;
                let e = self.project.enclosure.clone();
                let it = &mut self.project.items[i];
                egui::Grid::new("item").show(ui, |ui| {
                    ui.label("Label");
                    ui.text_edit_singleline(&mut it.label);
                    ui.end_row();
                    ui.label("Panel");
                    let before = it.face;
                    egui::ComboBox::from_id_salt("face").selected_text(format!("{:?}", it.face)).show_ui(ui, |ui| {
                        for f in Face::ALL {
                            ui.selectable_value(&mut it.face, f, format!("{f:?}"));
                        }
                    });
                    if it.face != before {
                        it.u = 0.0;
                        it.v = if it.face == Face::Front { 0.0 } else { e.depth / 2.0 };
                    }
                    ui.end_row();
                    let (a, b) = match it.face {
                        Face::Front => ("x from centre", "y from centre"),
                        Face::Top | Face::Bottom => ("x from centre", "down from face"),
                        _ => ("y from centre", "down from face"),
                    };
                    num(ui, a, &mut it.u, -250.0..=250.0);
                    num(ui, b, &mut it.v, -250.0..=250.0);
                    ui.label("Rotation");
                    if ui.button(format!("{}°  (R)", it.turns as u32 * 90)).clicked() {
                        it.turns = (it.turns + 1) % 4;
                    }
                    ui.end_row();
                });
                ui.collapsing("Part dimensions", |ui| {
                    egui::Grid::new("part").show(ui, |ui| part_editor(ui, &mut it.part));
                    if ui.button("Keep in my library").clicked() {
                        keep = Some(it.part.clone());
                    }
                });
                ui.horizontal(|ui| {
                    duplicate = ui.button("Duplicate").clicked();
                    delete = ui.button("Delete").clicked();
                });
                if let Some(p) = keep {
                    self.add_to_library(p);
                }
                if duplicate {
                    let mut c = self.project.items[i].clone();
                    c.label = self.project.next_label(&c.part.prefix);
                    c.u += 5.0;
                    self.project.items.push(c);
                    self.selected = Some(self.project.items.len() - 1);
                }
                if delete {
                    self.delete_selected();
                }
            }
        }
        ui.separator();
        ui.heading(format!("Fit checks ({})", issues.len()));
        if issues.is_empty() {
            ui.label("No problems found.");
        }
        for issue in issues {
            let c = colour(issue.severity);
            let text = egui::RichText::new(&issue.message).color(c);
            if ui.add(egui::Label::new(text).wrap().sense(Sense::click())).clicked() {
                self.selected = issue.items.first().copied();
            }
        }
    }

    fn add_to_library(&mut self, p: Part) {
        if parts().iter().any(|b| b.name == p.name) {
            self.status = "Give the part a new name first.".into();
            return;
        }
        self.library.parts.retain(|x| x.name != p.name);
        self.status = format!("Added {} to your library", p.name);
        self.library.parts.push(p);
        self.save_library();
    }

    fn canvas(&mut self, ui: &mut egui::Ui, issues: &[Issue]) {
        let e = self.project.enclosure.clone();
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let span = Vec2::new((e.width + 2.0 * e.depth) as f32, (e.length + 2.0 * e.depth) as f32);
        if let Some(pos) = resp.hover_pos() {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            let factor = (scroll * 0.002).exp() * pinch;
            if factor != 1.0 {
                let old = self.zoom;
                self.zoom = (self.zoom * factor).clamp(0.3, 8.0);
                let k = self.zoom / old;
                let rel = pos - resp.rect.center() - self.pan;
                self.pan += rel * (1.0 - k);
            }
        }
        if resp.dragged_by(egui::PointerButton::Secondary) || resp.dragged_by(egui::PointerButton::Middle) {
            self.pan += resp.drag_delta();
        }
        let scale = ((resp.rect.width() / span.x).min(resp.rect.height() / span.y) * 0.94 * self.zoom).max(0.5);
        let origin = resp.rect.center() + self.pan;
        let scr = |p: (f64, f64)| origin + Vec2::new(p.0 as f32, p.1 as f32) * scale;
        let mm = |p: Pos2| (((p.x - origin.x) / scale) as f64, ((p.y - origin.y) / scale) as f64);
        let area = |c: (f64, f64), w: f64, h: f64| Rect::from_center_size(scr(c), Vec2::new(w as f32, h as f32) * scale);

        let dark = ui.visuals().dark_mode;
        let ink = ui.visuals().text_color();
        let faint = ui.visuals().weak_text_color();
        let metal = if dark { Color32::from_gray(48) } else { Color32::from_gray(225) };
        let line = Stroke::new(1.0, faint);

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
            let r = if face == Face::Front { e.corner_radius as f32 * scale } else { 0.0 };
            painter.rect(area(c, pw, ph), r, metal, line, StrokeKind::Inside);
            let at = scr((c.0, c.1 - ph / 2.0)) + Vec2::new(0.0, 3.0);
            painter.text(at, Align2::CENTER_TOP, format!("{face:?}"), FontId::proportional(11.0), faint);
        }
        let (ix, iy) = e.inner_half();
        painter.rect_stroke(area((0.0, 0.0), 2.0 * ix, 2.0 * iy), 0.0, Stroke::new(0.5, faint), StrokeKind::Middle);
        for (s, c) in bosses(&e) {
            painter.rect_filled(area(c, s.size().0, s.size().1), 2.0, faint.gamma_multiply(0.4));
        }
        if let Some(b) = self.project.pcb {
            let green = Color32::from_rgb(40, 150, 80);
            painter.rect(area((b.x, b.y), b.width, b.length), 0.0, green.gamma_multiply(0.12), Stroke::new(1.5, green), StrokeKind::Middle);
        }

        let draw = |c: (f64, f64), s: Shape, fill: Color32, stroke: Stroke| match s {
            Shape::Circle { d } => {
                painter.circle(scr(c), d as f32 / 2.0 * scale, fill, stroke);
            }
            Shape::Rect { w, h } => {
                painter.rect(area(c, w, h), 1.0, fill, stroke, StrokeKind::Middle);
            }
        };
        for (i, it) in self.project.items.iter().enumerate() {
            let worst = issues.iter().filter(|x| x.items.contains(&i)).map(|x| x.severity).max();
            let base = match worst {
                Some(s) => colour(s),
                None if it.part.board => Color32::from_rgb(60, 130, 200),
                None => Color32::from_rgb(140, 120, 180),
            };
            let (bu, bv) = it.body_centre();
            let body = to_sheet(&e, it.face, bu, bv);
            let width = if self.selected == Some(i) { 3.0 } else { 1.2 };
            draw(body, sheet_shape(it.face, it.body()), base.gamma_multiply(0.22), Stroke::new(width, base));
            let c = to_sheet(&e, it.face, it.u, it.v);
            if let Some(k) = it.part.knob {
                draw(c, Shape::Circle { d: k }, Color32::TRANSPARENT, Stroke::new(0.7, faint));
            }
            draw(c, sheet_shape(it.face, it.hole()), ui.visuals().extreme_bg_color, Stroke::new(1.2, ink));
            let p = scr(c);
            for v in [Vec2::X, Vec2::Y] {
                painter.line_segment([p - v * 5.0, p + v * 5.0], Stroke::new(0.8, ink));
            }
            let h = sheet_shape(it.face, it.body()).size().1 as f32 * scale;
            painter.text(scr(body) + Vec2::new(0.0, h / 2.0 - 2.0), Align2::CENTER_BOTTOM, &it.label, FontId::proportional(12.0), ink);
        }

        // Which panel is under a sheet position, in that panel's (u, v).
        let panel_at = |x: f64, y: f64| -> Option<(Face, f64, f64)> {
            let (hw, hl) = (w / 2.0, l / 2.0);
            match (x.abs() <= hw, y.abs() <= hl) {
                (true, true) => Some((Face::Front, x, y)),
                (true, false) if y.abs() <= hl + d => Some(if y < 0.0 { (Face::Top, x, -y - hl) } else { (Face::Bottom, x, y - hl) }),
                (false, true) if x.abs() <= hw + d => Some(if x < 0.0 { (Face::Left, y, -x - hw) } else { (Face::Right, y, x - hw) }),
                _ => None,
            }
        };
        let hit = |items: &[Item], p: Pos2| {
            let m = mm(p);
            items.iter().enumerate().rev().find_map(|(i, it)| {
                let (bu, bv) = it.body_centre();
                let c = to_sheet(&e, it.face, bu, bv);
                let s = sheet_shape(it.face, it.body());
                (crate::check::overlap(s, c, Shape::Circle { d: 0.5 }, m) > 0.0).then_some(i)
            })
        };

        if let Some(pos) = resp.interact_pointer_pos() {
            if resp.clicked() {
                let (x, y) = mm(pos);
                match (self.armed.clone(), panel_at(x, y)) {
                    (Some(part), Some((f, u, v))) => {
                        let (u, v) = (self.snapped(u), self.snapped(v));
                        self.selected = Some(self.project.add(part, f, u, v));
                        // Shift keeps the part armed for placing several.
                        if !ui.input(|i| i.modifiers.shift) {
                            self.armed = None;
                        }
                    }
                    _ => self.selected = hit(&self.project.items, pos),
                }
            }
            if resp.drag_started_by(egui::PointerButton::Primary) {
                let start = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
                self.selected = hit(&self.project.items, start);
                self.drag = self.selected.map(|i| {
                    let it = &self.project.items[i];
                    let c = to_sheet(&e, it.face, it.u, it.v);
                    let m = mm(start);
                    (i, c.0 - m.0, c.1 - m.1)
                });
            }
            if resp.dragged_by(egui::PointerButton::Primary) {
                if let Some((i, gx, gy)) = self.drag {
                    let m = mm(pos);
                    let (x, y) = (m.0 + gx, m.1 + gy);
                    let face = self.project.items[i].face;
                    let (u, v) = match face {
                        Face::Front => (x, y),
                        Face::Top => (x, -y - l / 2.0),
                        Face::Bottom => (x, y - l / 2.0),
                        Face::Left => (y, -x - w / 2.0),
                        Face::Right => (y, x - w / 2.0),
                    };
                    let (u, v) = (self.snapped(u), self.snapped(v));
                    let it = &mut self.project.items[i];
                    it.u = u;
                    it.v = v;
                }
            }
        }
        if resp.drag_stopped() {
            self.drag = None;
        }
        if let (Some(p), Some(pos)) = (&self.armed, resp.hover_pos()) {
            let (w, h) = p.body.size();
            let ghost = Stroke::new(1.0, ink);
            match p.body {
                Shape::Circle { .. } => painter.circle_stroke(pos, w as f32 / 2.0 * scale, ghost),
                Shape::Rect { .. } => painter.rect_stroke(Rect::from_center_size(pos, Vec2::new(w as f32, h as f32) * scale), 1.0, ghost, StrokeKind::Middle),
            };
        }
    }

    fn part_window(&mut self, ctx: &egui::Context) {
        let Some(mut p) = self.new_part.take() else { return };
        let mut open = true;
        let mut add = false;
        egui::Window::new("New part").open(&mut open).collapsible(false).default_pos([320.0, 120.0]).show(ctx, |ui| {
            egui::Grid::new("new").show(ui, |ui| part_editor(ui, &mut p));
            add = ui.button("Add to my library").clicked();
        });
        if add && !parts().iter().any(|b| b.name == p.name) {
            self.armed = Some(p.clone());
            self.add_to_library(p);
        } else if open {
            if add {
                self.status = "Give the part a new name first.".into();
            }
            self.new_part = Some(p);
        }
    }
}

fn colour(s: Severity) -> Color32 {
    match s {
        Severity::Error => Color32::from_rgb(214, 60, 60),
        Severity::Warning => Color32::from_rgb(200, 135, 20),
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) && !self.may_discard() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        self.keys(&ctx);
        egui::Panel::top("tools").show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("status").show(ui, |ui| ui.label(&self.status));
        egui::Panel::left("left").default_size(250.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.left_panel(ui));
        });
        let issues = check(&self.project);
        egui::Panel::right("right").default_size(280.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.right_panel(ui, &issues));
        });
        // The panel above may have added or removed items.
        let issues = check(&self.project);
        egui::CentralPanel::default().show(ui, |ui| self.canvas(ui, &issues));
        self.part_window(&ctx);
        let busy = ctx.input(|i| i.pointer.any_down()) || ctx.egui_wants_keyboard_input();
        self.history(busy);
    }
}
