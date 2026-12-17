//! Menu bar, shared menu entries, keyboard shortcuts and help.

use stompforge::export::{from_sheet, to_sheet};
use stompforge::print::Paper;
use super::files::{After, confirm};
use super::{App, Clip};
use eframe::egui::{self, Button, Key, KeyboardShortcut, Modifiers, Ui};
use stompforge::arrange::*;
use stompforge::model::*;

const CMD: Modifiers = Modifiers::COMMAND;

fn cmd_shift() -> Modifiers {
    Modifiers::COMMAND | Modifiers::SHIFT
}

/// A menu entry with its shortcut; true when chosen.
pub fn entry(ui: &mut Ui, enabled: bool, text: &str, shortcut: Option<(Modifiers, Key)>) -> bool {
    let mut b = Button::new(text);
    if let Some((m, k)) = shortcut {
        b = b.shortcut_text(ui.ctx().format_shortcut(&KeyboardShortcut::new(m, k)));
    }
    let clicked = ui.add_enabled(enabled, b).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

pub const ALIGNMENTS: [(Align, &str); 6] = [
    (Align::Left, "Left"),
    (Align::CentreX, "Centre"),
    (Align::Right, "Right"),
    (Align::Top, "Top"),
    (Align::Middle, "Middle"),
    (Align::Bottom, "Bottom"),
];

impl App {
    /// Align, distribute and centre the selection.
    pub fn arrange_entries(&mut self, ui: &mut Ui) {
        let n = self.selected.len();
        let level = n > 0 && same_face(&self.project, &self.selected);
        ui.add_enabled_ui(level && n > 1, |ui| {
            ui.menu_button("Align", |ui| {
                for (how, name) in ALIGNMENTS {
                    if entry(ui, true, name, None) {
                        align(&mut self.project, &self.selected, how);
                    }
                }
            });
        });
        ui.add_enabled_ui(level && n > 2, |ui| {
            ui.menu_button("Distribute", |ui| {
                for (axis, name) in [(Axis::X, "Horizontally"), (Axis::Y, "Vertically")] {
                    if entry(ui, true, name, None) {
                        distribute(&mut self.project, &self.selected, axis);
                    }
                }
            });
        });
        let on_front = level && self.project.items[self.selected[0]].face == Face::Front;
        for (on_pcb, title, ok) in [(false, "Centre on panel", level), (true, "Centre on PCB", on_front && self.project.pcb.is_some())] {
            ui.add_enabled_ui(ok, |ui| {
                ui.menu_button(title, |ui| {
                    for (x, y, name) in [(true, false, "Horizontally"), (false, true, "Vertically"), (true, true, "Both")] {
                        if entry(ui, true, name, None) {
                            self.centre_selected(on_pcb, x, y);
                        }
                    }
                });
            });
        }
    }

    pub fn pcb_entries(&mut self, ui: &mut Ui) {
        if self.project.pcb.is_none() {
            if entry(ui, true, "Add PCB outline", None) {
                self.add_pcb();
            }
            return;
        }
        for (x, y, name) in [(true, false, "Centre horizontally"), (false, true, "Centre vertically"), (true, true, "Centre both")] {
            if entry(ui, true, name, None) {
                self.centre_pcb(x, y);
            }
        }
        if entry(ui, true, "Remove PCB outline", None) {
            self.project.pcb = None;
            self.pcb_selected = false;
        }
    }

    pub fn artwork_entries(&mut self, ui: &mut Ui) {
        if entry(ui, true, "Import SVG…", None) {
            self.import_artwork_dialog();
        }
        let Some(a) = self.project.artwork.clone() else { return };
        for (x, y, name) in [(true, false, "Centre horizontally"), (false, true, "Centre vertically"), (true, true, "Centre both")] {
            if entry(ui, !a.locked, name, None) {
                self.centre_artwork(x, y);
            }
        }
        if entry(ui, !a.locked, "Turn a quarter clockwise", None) {
            if let Some(art) = &mut self.project.artwork {
                art.quarter();
            }
        }
        if entry(ui, !a.locked, "Trim to content", None) {
            self.trim_artwork(true);
        }
        if entry(ui, !a.locked && a.crop.is_some(), "Untrim", None) {
            self.trim_artwork(false);
        }
        let (mut locked, mut hidden) = (a.locked, a.hidden);
        ui.checkbox(&mut locked, "Lock position");
        ui.checkbox(&mut hidden, "Hide");
        if let Some(art) = &mut self.project.artwork {
            art.locked = locked;
            art.hidden = hidden;
        }
        if locked || hidden {
            self.art_selected = false;
        }
        if entry(ui, true, "Remove artwork", None) {
            self.project.artwork = None;
            self.art_selected = false;
        }
    }

    pub fn edit_entries(&mut self, ui: &mut Ui) {
        let parts = !self.selected.is_empty();
        let some = parts || self.sel_label.is_some();
        if entry(ui, some, "Cut", Some((CMD, Key::X))) {
            self.copy(ui.ctx());
            self.delete_selected();
        }
        if entry(ui, some, "Copy", Some((CMD, Key::C))) {
            self.copy(ui.ctx());
        }
        if entry(ui, !self.clipboard.is_empty(), "Paste", Some((CMD, Key::V))) {
            self.paste(self.clipboard.clone());
        }
        if entry(ui, some, "Duplicate", Some((CMD, Key::D))) {
            self.duplicate();
        }
        if entry(ui, parts, "Rotate", Some((Modifiers::NONE, Key::R))) {
            self.rotate_selected();
        }
        let any = some || self.pcb_selected || self.art_selected || self.sel_label.is_some();
        if entry(ui, any, "Delete", Some((Modifiers::NONE, Key::Delete))) {
            self.delete_selected();
        }
    }

    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub fn menu_bar(&mut self, ui: &mut Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if entry(ui, true, "New", Some((CMD, Key::N))) {
                    self.unless_unsaved(ui.ctx(), After::New);
                }
                if entry(ui, true, "Open…", Some((CMD, Key::O))) {
                    self.unless_unsaved(ui.ctx(), After::Open);
                }
                ui.add_enabled_ui(!self.settings.recent.is_empty(), |ui| {
                    ui.menu_button("Open recent", |ui| {
                        for path in self.settings.recent.clone() {
                            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                            if ui.button(name).on_hover_text(path.display().to_string()).clicked() {
                                ui.close();
                                self.unless_unsaved(ui.ctx(), After::Load(path));
                            }
                        }
                        ui.separator();
                        if ui.button("Clear recent files").clicked() {
                            ui.close();
                            self.settings.recent.clear();
                            self.save_settings();
                        }
                    });
                });
                if entry(ui, true, "Save", Some((CMD, Key::S))) {
                    self.save(false);
                }
                if entry(ui, true, "Save as…", Some((cmd_shift(), Key::S))) {
                    self.save(true);
                }
                if entry(ui, self.path.is_some() && self.project != self.saved, "Revert to saved", None)
                    && confirm("Revert to saved?", "This throws away the changes you have made since the last save.")
                {
                    if let Some(p) = self.path.clone() {
                        self.load(p);
                    }
                }
                ui.separator();
                if entry(ui, true, "Import artwork…", None) {
                    self.import_artwork_dialog();
                }
                if entry(ui, true, "Export…", Some((CMD, Key::E))) {
                    self.show_export = true;
                }
                if entry(ui, true, "Print…", Some((CMD, Key::P))) {
                    self.open_print();
                }
                ui.separator();
                if entry(ui, true, "Settings…", Some((CMD, Key::Comma))) {
                    self.show_settings = true;
                }
                ui.separator();
                if entry(ui, true, "Quit", None) {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Edit", |ui| {
                if entry(ui, !self.undo.is_empty(), "Undo", Some((CMD, Key::Z))) {
                    self.step(true);
                }
                if entry(ui, !self.redo.is_empty(), "Redo", Some((cmd_shift(), Key::Z))) {
                    self.step(false);
                }
                ui.separator();
                self.edit_entries(ui);
                if entry(ui, !self.project.items.is_empty(), "Select all", Some((CMD, Key::A))) {
                    self.select_all();
                }
            });
            ui.menu_button("Arrange", |ui| {
                self.arrange_entries(ui);
                ui.separator();
                if entry(ui, true, "Rotate enclosure", None) {
                    self.rotate_enclosure();
                }
                if entry(ui, true, "Rotate enclosure and controls", None) {
                    self.rotate_with_contents();
                }
                ui.menu_button("PCB outline", |ui| self.pcb_entries(ui));
                ui.menu_button("Artwork", |ui| self.artwork_entries(ui));
            });
            ui.menu_button("View", |ui| {
                if entry(ui, true, "Zoom in", Some((CMD, Key::Equals))) {
                    self.view.zoom_by(1.25);
                }
                if entry(ui, true, "Zoom out", Some((CMD, Key::Minus))) {
                    self.view.zoom_by(0.8);
                }
                if entry(ui, true, "Fit to window", Some((CMD, Key::Num0))) {
                    self.view.fit();
                }
            });
            ui.menu_button("Help", |ui| {
                if entry(ui, true, "Mouse and keyboard", None) {
                    self.show_help = true;
                }
                if entry(ui, true, "About StompForge", None) {
                    self.show_about = true;
                }
            });
        });
    }

    pub fn keys(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        // The system turns the clipboard shortcuts into events of their own.
        for event in ctx.input(|i| i.events.clone()) {
            match event {
                egui::Event::Copy => self.copy(ctx),
                egui::Event::Cut => {
                    self.copy(ctx);
                    self.delete_selected();
                }
                egui::Event::Paste(text) => match Clip::parse(&text) {
                    Some(clip) => self.paste(clip),
                    None => self.status = "The clipboard does not hold StompForge parts".into(),
                },
                _ => {}
            }
        }
        let pressed = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        // Shifted shortcuts first: a plain one would also match them.
        if pressed(cmd_shift(), Key::Z) || pressed(CMD, Key::Y) {
            self.step(false);
        } else if pressed(CMD, Key::Z) {
            self.step(true);
        }
        if pressed(cmd_shift(), Key::S) {
            self.save(true);
        } else if pressed(CMD, Key::S) {
            self.save(false);
        }
        if pressed(CMD, Key::N) {
            self.unless_unsaved(ctx, After::New);
        }
        if pressed(CMD, Key::O) {
            self.unless_unsaved(ctx, After::Open);
        }
        if pressed(CMD, Key::P) {
            self.open_print();
        }
        if pressed(CMD, Key::Comma) {
            self.show_settings = true;
        }
        // macOS has its own Quit shortcut.
        if !cfg!(target_os = "macos") && pressed(CMD, Key::Q) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if pressed(CMD, Key::E) {
            self.show_export = true;
        }
        if pressed(CMD, Key::A) {
            self.select_all();
        }
        if pressed(CMD, Key::D) {
            self.duplicate();
        }
        if pressed(CMD, Key::Equals) || pressed(CMD, Key::Plus) {
            self.view.zoom_by(1.25);
        }
        if pressed(CMD, Key::Minus) {
            self.view.zoom_by(0.8);
        }
        if pressed(CMD, Key::Num0) {
            self.view.fit();
        }
        // An open dropdown or menu gets Escape first.
        if !egui::Popup::is_any_open(ctx) && pressed(Modifiers::NONE, Key::Escape) {
            self.armed = None;
            self.armed_text = false;
            self.clear_selection();
        }
        if pressed(Modifiers::NONE, Key::Delete) || pressed(Modifiers::NONE, Key::Backspace) {
            self.delete_selected();
        }
        if pressed(Modifiers::NONE, Key::R) {
            self.rotate_selected();
        }
        let shift = ctx.input(|i| i.modifiers.shift);
        let step = if self.settings.grid > 0.0 { self.settings.grid } else { 0.1 } * if shift { 10.0 } else { 1.0 };
        for (key, x, y) in [(Key::ArrowLeft, -1.0, 0.0), (Key::ArrowRight, 1.0, 0.0), (Key::ArrowUp, 0.0, -1.0), (Key::ArrowDown, 0.0, 1.0)] {
            if pressed(Modifiers::NONE, key) {
                let (dx, dy) = (x * step, y * step);
                for &i in &self.selected {
                    nudge(&mut self.project, i, dx, dy);
                }
                if let (true, Some(b)) = (self.pcb_selected, &mut self.project.pcb) {
                    b.x += dx;
                    b.y += dy;
                }
                if let (true, Some(a)) = (self.art_selected, &mut self.project.artwork) {
                    a.x += dx;
                    a.y += dy;
                }
                if let Some(i) = self.sel_label.filter(|&i| i < self.project.labels.len()) {
                    let e = self.project.enclosure.clone();
                    let t = &mut self.project.labels[i];
                    let (x, y) = to_sheet(&e, t.face, t.u, t.v);
                    (t.u, t.v) = from_sheet(&e, t.face, x + dx, y + dy);
                }
            }
        }
    }

    pub fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let mut open = true;
        let mut changed = false;
        let mut theme_changed = false;
        egui::Window::new("Settings").open(&mut open).collapsible(false).resizable(false).default_pos([260.0, 90.0]).show(ctx, |ui| {
            egui::Grid::new("settings").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
                ui.label("Appearance");
                ui.horizontal(|ui| {
                    for (v, n) in [(0, "Follow system"), (1, "Light"), (2, "Dark")] {
                        theme_changed |= ui.radio_value(&mut self.settings.theme, v, n).changed();
                    }
                });
                ui.end_row();

                ui.label("Enclosure list");
                ui.vertical(|ui| {
                    changed |= ui.radio_value(&mut self.settings.only_fitting, None, "All sizes").changed();
                    for p in [Paper::A4, Paper::A3] {
                        let text = format!("Only those fitting one {} sheet", p.name());
                        changed |= ui.radio_value(&mut self.settings.only_fitting, Some(p), text).changed();
                    }
                    ui.weak("Bigger templates are split over several sheets when printed.");
                });
                ui.end_row();

                ui.label("Grid");
                let names = [(0.0, "Off"), (0.1, "0.1 mm"), (0.5, "0.5 mm"), (1.0, "1 mm"), (1.27, "1.27 mm"), (2.54, "2.54 mm")];
                let now = names.iter().find(|(v, _)| *v == self.settings.grid).map_or("Custom", |n| n.1);
                egui::ComboBox::from_id_salt("grid").selected_text(now).show_ui(ui, |ui| {
                    for (v, n) in names {
                        changed |= ui.selectable_value(&mut self.settings.grid, v, n).changed();
                    }
                });
                ui.end_row();

                ui.label("Placing parts");
                ui.vertical(|ui| {
                    changed |= ui.checkbox(&mut self.settings.guides, "Snap to guides").changed();
                    changed |= ui.checkbox(&mut self.settings.knobs, "Show knobs").changed();
                });
                ui.end_row();

                #[cfg(any(target_os = "linux", target_os = "windows"))]
                {
                    ui.label("File type");
                    ui.vertical(|ui| {
                        if ui.button("Open .stomp files with StompForge").on_hover_text("For the current user only").clicked() {
                            self.settings_note = Some(super::platform::register_file_type().unwrap_or_else(|e| format!("Could not do that: {e}")));
                        }
                        if let Some(note) = &self.settings_note {
                            ui.weak(note);
                        }
                    });
                    ui.end_row();
                }

                ui.label("Toolbox");
                ui.horizontal(|ui| {
                    changed |= ui.radio_value(&mut self.settings.tool_columns, 1, "One column").changed();
                    changed |= ui.radio_value(&mut self.settings.tool_columns, 2, "Two columns").changed();
                });
                ui.end_row();
            });
        });
        self.show_settings = open;
        if theme_changed {
            self.apply_theme(ctx);
        }
        if changed || theme_changed {
            self.save_settings();
        }
    }

    fn about_window(&mut self, ctx: &egui::Context) {
        let icon = self.about_icon.get_or_insert_with(|| {
            let px = 256;
            let rgba = stompforge::raster::square_rgba(include_str!("../../assets/icon/stompforge.svg"), px).unwrap_or_default();
            let image = egui::ColorImage::from_rgba_unmultiplied([px as usize; 2], &rgba);
            ctx.load_texture("about icon", image, egui::TextureOptions::LINEAR)
        });
        let icon = icon.clone();
        let mut close = ctx.input(|i| i.key_pressed(Key::Escape));
        egui::Window::new("About StompForge")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .fixed_size([360.0, 0.0])
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 9.0;
                ui.vertical_centered(|ui| {
                    ui.add_space(8.0);
                    ui.add(egui::Image::new(&icon).fit_to_exact_size(egui::vec2(112.0, 112.0)));
                    ui.add_space(2.0);
                    ui.heading("StompForge");
                    ui.label(format!("Version {}  ·  {}", env!("CARGO_PKG_VERSION"), env!("STOMPFORGE_BUILD_DATE")));
                    ui.add_space(6.0);
                    ui.label("Enclosure-first layout for guitar pedals.");
                    ui.add_space(4.0);
                    ui.label("Designed by Peter Ashton; implemented by Claude.");
                    ui.hyperlink_to("hackingandmaking.com", "https://hackingandmaking.com");
                    ui.hyperlink_to("YouTube: @hackingandmaking", "https://youtube.com/@hackingandmaking");
                    ui.hyperlink_to("GitHub Repository", "https://github.com/peteashton/StompForge");
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("Copyright © 2026 Peter Ashton").weak());
                    ui.label(egui::RichText::new("Free software under the GNU General Public License, version 3, with no warranty. The Inter font is under the SIL Open Font License.").weak().small());
                    ui.add_space(6.0);
                    if ui.button("  Close  ").clicked() {
                        close = true;
                    }
                    ui.add_space(4.0);
                });
            });
        if close {
            self.show_about = false;
        }
    }

    pub fn help_windows(&mut self, ctx: &egui::Context) {
        let cmd = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl" };
        egui::Window::new("Mouse and keyboard").open(&mut self.show_help).collapsible(false).resizable(false).show(ctx, |ui| {
            egui::Grid::new("help").striped(true).show(ui, |ui| {
                for (what, how) in [
                    ("Place a part", "Pick its tool, click the box (Shift keeps it picked)".to_string()),
                    ("Other variants", "Hold or right-click a tool".to_string()),
                    ("Move", "Drag, or use the arrow keys (Shift for ten steps)".to_string()),
                    ("Select several", format!("Shift or {cmd}-click, or drag a box over empty space")),
                    ("Move without snapping", "Hold Alt while dragging".to_string()),
                    ("Resize PCB or artwork", "Click it, then drag a handle".to_string()),
                    ("More commands", "Right-click".to_string()),
                    ("Pan", "Scroll, or drag with the middle or right button".to_string()),
                    ("Zoom", format!("{cmd}-scroll or pinch; {cmd} with + - 0")),
                    ("Rotate / delete", "R / Delete".to_string()),
                    ("Print", format!("{cmd} P")),
                ] {
                    ui.strong(what);
                    ui.label(how);
                    ui.end_row();
                }
            });
        });
        if self.show_about {
            self.about_window(ctx);
        }
    }
}
