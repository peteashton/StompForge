//! Side panels, status bar and the new-part window.

use super::menus::ALIGNMENTS;
use super::widgets::spin;
use super::{App, colour};
use eframe::egui::{self, Sense, Ui};
use std::ops::RangeInclusive;
use stompforge::arrange::*;
use stompforge::check::Issue;
use stompforge::model::*;

/// A grid row holding a length; whole millimetres unless `step` says finer.
fn row(ui: &mut Ui, label: &str, v: &mut f64, step: f64, range: RangeInclusive<f64>) {
    ui.label(label);
    spin(ui, v, step, range, " mm");
    ui.end_row();
}

fn num(ui: &mut Ui, label: &str, v: &mut f64, range: RangeInclusive<f64>) {
    row(ui, label, v, 1.0, range);
}

fn shape_editor(ui: &mut Ui, id: &str, s: &mut Shape, step: f64) {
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
        Shape::Circle { d } => row(ui, "  diameter", d, step, 0.5..=200.0),
        Shape::Rect { w, h } => {
            row(ui, "  width", w, step, 0.5..=200.0);
            row(ui, "  height", h, step, 0.5..=200.0);
        }
    }
}

fn part_editor(ui: &mut Ui, p: &mut Part) {
    ui.label("Name");
    ui.text_edit_singleline(&mut p.name);
    ui.end_row();
    ui.label("Label prefix").on_hover_text("Also chooses the tool: RV pots, SW switches, D LEDs, FS footswitches, J jacks, DC power");
    ui.text_edit_singleline(&mut p.prefix);
    ui.end_row();
    // Drill sizes are often given to a tenth of a millimetre.
    shape_editor(ui, "Hole", &mut p.hole, 0.1);
    shape_editor(ui, "Body", &mut p.body, 1.0);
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
                spin(ui, v, 1.0, 0.0..=100.0, " mm");
            }
        });
        ui.end_row();
    }
    ui.label("Mounting");
    ui.checkbox(&mut p.board, "soldered to the PCB");
    ui.end_row();
}

/// Three buttons for centring something; returns (horizontal, vertical).
fn centre_buttons(ui: &mut Ui) -> Option<(bool, bool)> {
    let mut out = None;
    ui.horizontal(|ui| {
        ui.label("Centre");
        for (x, y, name) in [(true, false, "Horizontal"), (false, true, "Vertical"), (true, true, "Both")] {
            if ui.button(name).clicked() {
                out = Some((x, y));
            }
        }
    });
    out
}

fn section(ui: &mut Ui, title: &str, open: bool, body: impl FnOnce(&mut Ui)) {
    egui::CollapsingHeader::new(egui::RichText::new(title).heading()).id_salt(title.split(' ').next()).default_open(open).show(ui, body);
}

/// A full-width heading strip for a part of a panel.
pub fn title_bar(ui: &mut Ui, title: &str) {
    let fill = ui.visuals().widgets.inactive.weak_bg_fill;
    egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(egui::RichText::new(title).strong().size(15.0));
    });
    ui.add_space(4.0);
}

fn template_size(e: &Enclosure) -> (f64, f64) {
    stompforge::export::drill_template(&Project { enclosure: e.clone(), ..Default::default() }).size
}

impl App {
    pub fn enclosure_panel(&mut self, ui: &mut Ui) {
        let wanted = self.settings.only_fitting;
        let sizes: Vec<_> = self.library.sizes().into_iter().filter(|s| wanted.is_none_or(|p| p.holds(template_size(s)))).collect();
        egui::ComboBox::from_id_salt("enclosure")
            .width(ui.available_width() - 8.0)
            .height(420.0)
            .selected_text(self.project.enclosure.name.clone())
            .show_ui(ui, |ui| {
                for size in &sizes {
                    let on = self.project.enclosure.upright() == *size;
                    let (w, l, h) = size.overall();
                    let item = egui::Button::selectable(on, &size.name).right_text(egui::RichText::new(format!("{l:.0} × {w:.0} × {h:.0}")).weak());
                    if ui.add(item).clicked() {
                        // Keep the orientation the user is working in.
                        self.project.enclosure = if self.project.enclosure.turned { size.rotated() } else { size.clone() };
                        self.entry = size.name.clone();
                    }
                }
            });
        if let Some(p) = wanted {
            ui.weak(format!("Only boxes whose template fits one {} sheet are listed (see Settings).", p.name()));
        }
        let e = self.project.enclosure.clone();
        let shape = if e.width > e.length { "landscape" } else { "portrait" };
        ui.horizontal(|ui| {
            if ui.button("Rotate").on_hover_text("Swap between portrait and landscape; the controls stay on their panels").clicked() {
                self.rotate_enclosure();
            }
            if ui.button("Rotate with controls").on_hover_text("Turn the box a quarter clockwise with everything on it, so all the parts keep their places").clicked() {
                self.rotate_with_contents();
            }
            ui.weak(shape);
        });
        egui::Grid::new("summary").num_columns(2).show(ui, |ui| {
            let (w, l, h) = e.overall();
            ui.label("Overall");
            ui.label(format!("{w:.1} × {l:.1} × {h:.1} mm")).on_hover_text("Across × down × height with the lid");
            ui.end_row();
            ui.label("Drilled face");
            ui.label(format!("{:.1} × {:.1} mm", e.width, e.length)).on_hover_text("The overall size less the draft on each side. Measure your box.");
            ui.end_row();
            ui.label("Largest PCB");
            match e.pcb_max {
                Some((w, l)) => ui.label(format!("{w} × {l} mm")).on_hover_text("Hammond's figure"),
                None => ui.weak("not given"),
            };
            ui.end_row();
        });
        egui::CollapsingHeader::new("Enclosure details").show(ui, |ui| {
            let e = &mut self.project.enclosure;
            let before = (e.width, e.length);
            egui::Grid::new("dims").show(ui, |ui| {
                ui.label("Name");
                ui.add(egui::TextEdit::singleline(&mut e.name).desired_width(140.0));
                ui.end_row();
                num(ui, "Width", &mut e.width, 20.0..=500.0);
                num(ui, "Height", &mut e.length, 20.0..=500.0);
                num(ui, "Depth", &mut e.depth, 10.0..=200.0);
                num(ui, "Wall", &mut e.wall, 0.0..=10.0);
                num(ui, "Draft per side", &mut e.taper, 0.0..=10.0);
                num(ui, "Corner boss", &mut e.boss, 0.0..=20.0);
                num(ui, "Corner radius", &mut e.corner_radius, 0.0..=30.0);
            });
            // The maker's board limit no longer applies to a different box.
            if (e.width, e.length) != before {
                e.pcb_max = None;
            }
            let known = self.library.contains(&self.entry);
            ui.horizontal(|ui| {
                let save = ui.add_enabled(known, egui::Button::new("Save"));
                if save.on_hover_text(format!("Change \"{}\" in your library", self.entry)).clicked() {
                    self.save_size(true);
                }
                let new = ui.button("Save as new");
                if new.on_hover_text("Add to your library under a different name").clicked() {
                    self.save_size(false);
                }
                if ui.add_enabled(known, egui::Button::new("Delete")).clicked() {
                    self.delete_size();
                }
            });
            if self.library.built_in_changed() && ui.button("Restore Hammond sizes").clicked() {
                self.library.restore_built_in();
                self.status = "Built-in sizes restored".into();
                self.save_library();
            }
        });
    }

    fn selection_panel(&mut self, ui: &mut Ui) {
        match self.selected[..] {
            [] => {
                ui.weak("No parts selected.");
            }
            [i] => {
                let e = self.project.enclosure.clone();
                let mut keep = None;
                let it = &mut self.project.items[i];
                egui::Grid::new("item").show(ui, |ui| {
                    ui.label("Label");
                    ui.add(egui::TextEdit::singleline(&mut it.label).desired_width(90.0));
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
                        it.v = if it.face == Face::Front { 0.0 } else { (e.depth / 2.0).round() };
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
                ui.collapsing("Part details", |ui| {
                    egui::Grid::new("part").show(ui, |ui| part_editor(ui, &mut it.part));
                    if ui.button("Save").on_hover_text("Save to your library (under a name of its own)").clicked() {
                        keep = Some(it.part.clone());
                    }
                });
                if let Some(p) = keep {
                    self.add_to_library(p);
                }
                if let Some((x, y)) = centre_buttons(ui) {
                    self.centre_selected(false, x, y);
                }
            }
            _ => {
                let level = same_face(&self.project, &self.selected);
                ui.label(format!("{} parts selected", self.selected.len()));
                if !level {
                    ui.weak("Select parts on one panel to line them up.");
                }
                ui.add_enabled_ui(level, |ui| {
                    ui.label("Align");
                    for chunk in ALIGNMENTS.chunks(3) {
                        ui.horizontal(|ui| {
                            for &(how, name) in chunk {
                                if ui.add_sized([72.0, 23.0], egui::Button::new(name)).clicked() {
                                    align(&mut self.project, &self.selected, how);
                                }
                            }
                        });
                    }
                    ui.label("Space evenly");
                    ui.add_enabled_ui(self.selected.len() > 2, |ui| {
                        ui.horizontal(|ui| {
                            for (axis, name) in [(Axis::X, "Horizontally"), (Axis::Y, "Vertically")] {
                                if ui.button(name).clicked() {
                                    distribute(&mut self.project, &self.selected, axis);
                                }
                            }
                        });
                    });
                    if let Some((x, y)) = centre_buttons(ui) {
                        self.centre_selected(false, x, y);
                    }
                });
            }
        }
    }

    fn pcb_panel(&mut self, ui: &mut Ui) {
        if let Some(b) = &mut self.project.pcb {
            egui::Grid::new("pcb").show(ui, |ui| {
                num(ui, "Width", &mut b.width, 5.0..=500.0);
                num(ui, "Height", &mut b.length, 5.0..=500.0);
                num(ui, "Centre x", &mut b.x, -250.0..=250.0);
                num(ui, "Centre y", &mut b.y, -250.0..=250.0);
            });
            if let Some((x, y)) = centre_buttons(ui) {
                self.centre_pcb(x, y);
            }
            if ui.button("Remove outline").clicked() {
                self.project.pcb = None;
                self.pcb_selected = false;
            }
        } else if ui.button("Add PCB outline").clicked() {
            self.add_pcb();
        }
        ui.checkbox(&mut self.project.mirror_pcb, "Mirror PCB guides").on_hover_text(
            "Tick if the controls are on the BACK (B.Cu) side of the board. Leave clear if the front (F.Cu) side faces the drilled face.",
        );
    }

    fn text_panel(&mut self, ui: &mut Ui) {
        ui.checkbox(&mut self.project.text.show, "Show text on the layout").on_hover_text("Also switches the fit checks for text off");
        ui.checkbox(&mut self.project.text.in_template, "Print on the drill template");
        egui::Grid::new("text options").show(ui, |ui| {
            num(ui, "Size of new text", &mut self.project.text.size, 1.5..=60.0);
            ui.label("Font");
            ui.weak("Line font, capitals").on_hover_text("One built-in font, so the screen, the template and the CAD files all match");
            ui.end_row();
        });
        ui.add_space(4.0);
        let depth = (self.project.enclosure.depth / 2.0).round();
        let focus_now = std::mem::take(&mut self.focus_text);
        let mut pick = None;
        let (mut copy, mut remove) = (false, false);
        for n in 0..self.project.labels.len() {
            let open = self.sel_label == Some(n);
            let shown = self.project.labels[n].text.clone();
            let title = if shown.trim().is_empty() { "(empty)".to_string() } else { shown };
            let title = egui::RichText::new(format!("{title}  ·  {:?}", self.project.labels[n].face));
            let focus = focus_now && open;
            let r = egui::CollapsingHeader::new(if open { title.strong() } else { title }).id_salt(("label", n)).open(Some(open)).show(ui, |ui| {
                let t = &mut self.project.labels[n];
                egui::Grid::new(("label grid", n)).show(ui, |ui| {
                    ui.label("Text");
                    let edit = ui.add(egui::TextEdit::singleline(&mut t.text).desired_width(120.0));
                    if focus {
                        edit.request_focus();
                    }
                    ui.end_row();
                    ui.label("Panel");
                    let before = t.face;
                    egui::ComboBox::from_id_salt(("label face", n)).selected_text(format!("{:?}", t.face)).show_ui(ui, |ui| {
                        for f in Face::ALL {
                            ui.selectable_value(&mut t.face, f, format!("{f:?}"));
                        }
                    });
                    if t.face != before {
                        t.u = 0.0;
                        t.v = if t.face == Face::Front { 0.0 } else { depth };
                    }
                    ui.end_row();
                    let (a, b) = match t.face {
                        Face::Front => ("x from centre", "y from centre"),
                        Face::Top | Face::Bottom => ("x from centre", "down from face"),
                        _ => ("y from centre", "down from face"),
                    };
                    num(ui, a, &mut t.u, -250.0..=250.0);
                    num(ui, b, &mut t.v, -250.0..=250.0);
                    ui.label("Size");
                    spin(ui, &mut t.size, 0.5, 1.5..=60.0, " mm");
                    ui.end_row();
                    ui.label("Style");
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut t.bold, "Bold");
                        ui.checkbox(&mut t.italic, "Italic");
                    });
                    ui.end_row();
                    ui.label("Rotation");
                    ui.horizontal(|ui| {
                        spin(ui, &mut t.rotation, 15.0, -360.0..=360.0, "°");
                        if ui.small_button("+90°").on_hover_text("Relative to the usual way up for the panel").clicked() {
                            t.rotation = (t.rotation + 90.0).rem_euclid(360.0);
                        }
                    });
                    ui.end_row();
                });
                ui.horizontal(|ui| {
                    copy = ui.button("Duplicate").clicked();
                    remove = ui.button("Delete").clicked();
                });
            });
            if r.header_response.clicked() {
                pick = Some(if open { None } else { Some(n) });
            }
        }
        if let Some(p) = pick {
            self.clear_selection();
            self.sel_label = p;
        }
        if copy {
            self.duplicate_label();
        }
        if remove {
            self.delete_selected();
        }
    }

    fn artwork_panel(&mut self, ui: &mut Ui) {
        let Some(a) = &mut self.project.artwork else { return };
        ui.label(&a.name);
        let mut centre = None;
        ui.horizontal(|ui| {
            ui.label("Opacity");
            let mut percent = (a.opacity * 100.0).round();
            if ui.add(egui::Slider::new(&mut percent, 5.0..=100.0).suffix("%").integer()).changed() {
                a.opacity = percent / 100.0;
            }
        });
        ui.add_enabled_ui(!a.locked, |ui| {
            egui::Grid::new("art").show(ui, |ui| {
                num(ui, "Width", &mut a.width, 5.0..=1000.0);
                let mut height = a.height();
                ui.label("Height");
                if spin(ui, &mut height, 1.0, 1.0..=2000.0, " mm") {
                    a.width = height / a.aspect;
                }
                ui.end_row();
                num(ui, "Centre x", &mut a.x, -500.0..=500.0);
                num(ui, "Centre y", &mut a.y, -500.0..=500.0);
            });
            centre = centre_buttons(ui);
        });
        ui.add_enabled_ui(!a.locked, |ui| {
            ui.horizontal(|ui| {
                ui.label("Rotation");
                if ui.button(format!("{}°  turn", a.turns as u32 * 90)).on_hover_text("Turn a quarter clockwise").clicked() {
                    a.quarter();
                }
            });
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut a.locked, "Lock");
            ui.checkbox(&mut a.hidden, "Hide");
        });
        if a.locked || a.hidden {
            self.art_selected = false;
        }
        let mut trim = None;
        ui.add_enabled_ui(!a.locked, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Trim to content").on_hover_text("Shrink the box to the drawn parts, so it measures what you see").clicked() {
                    trim = Some(true);
                }
                if ui.add_enabled(a.crop.is_some(), egui::Button::new("Untrim")).on_hover_text("Back to the whole drawing").clicked() {
                    trim = Some(false);
                }
            });
        });
        let remove = ui.button("Remove artwork").clicked();
        if let Some(t) = trim {
            self.trim_artwork(t);
        }
        if let Some((x, y)) = centre {
            self.centre_artwork(x, y);
        }
        if remove {
            self.project.artwork = None;
            self.art_selected = false;
        }
    }

    pub fn right_panel(&mut self, ui: &mut Ui) {
        section(ui, "Project", true, |ui| {
            egui::Grid::new("project").show(ui, |ui| {
                ui.label("Title");
                ui.add(egui::TextEdit::singleline(&mut self.project.title).desired_width(150.0));
                ui.end_row();
                row(ui, "Hole allowance", &mut self.project.hole_allowance, 0.1, 0.0..=2.0);
            });
        });
        section(ui, "Selection", true, |ui| self.selection_panel(ui));
        section(ui, "PCB", true, |ui| self.pcb_panel(ui));
        // Only once some artwork has been imported.
        if self.project.artwork.is_some() {
            section(ui, "Artwork", true, |ui| self.artwork_panel(ui));
        }
        if !self.project.labels.is_empty() {
            section(ui, "Text", true, |ui| self.text_panel(ui));
        }
    }

    pub fn fit_checks(&mut self, ui: &mut Ui, issues: &[Issue]) {
        title_bar(ui, &format!("Fit checks ({})", issues.len()));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(4.0);
            if issues.is_empty() {
                ui.weak("No problems found.");
            }
            for issue in issues {
                let text = egui::RichText::new(&issue.message).color(colour(issue.severity));
                if ui.add(egui::Label::new(text).wrap().sense(Sense::click())).clicked() {
                    self.clear_selection();
                    self.selected = issue.items.clone();
                    if let Some(&n) = issue.labels.first() {
                        self.sel_label = Some(n);
                    }
                }
                ui.add_space(7.0);
            }
        });
    }

    pub fn status_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(&self.status);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.weak(&self.view.cursor);
            });
        });
    }

    pub fn part_window(&mut self, ctx: &egui::Context) {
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
