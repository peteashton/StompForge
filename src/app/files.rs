//! Projects, settings, library, recovery copies, artwork and export.

use super::{App, Library};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use stompforge::export::{ExportFile, export};
use stompforge::model::*;
use stompforge::project_file::{self, EXTENSION};

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub print: stompforge::print::Options,
    pub recent: Vec<PathBuf>,
    pub export: Vec<String>,
    /// 0 follows the system, 1 light, 2 dark.
    pub theme: u8,
    pub grid: f64,
    pub guides: bool,
    pub knobs: bool,
    /// Columns in the toolbox, 1 or 2.
    pub tool_columns: u8,
    /// Only list boxes whose drill template fits one sheet of this paper.
    pub only_fitting: Option<stompforge::print::Paper>,
    /// The variant last picked from each tool.
    pub tools: std::collections::BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        let export = ["drill-template.pdf", "pcb-controls.svg", "pcb-keepouts.svg"];
        Settings { print: Default::default(), recent: vec![], export: export.map(String::from).to_vec(), theme: 0, grid: 1.0, guides: true, knobs: true, tool_columns: 1, only_fitting: None, tools: Default::default() }
    }
}

/// Something that would throw away the current project.
pub enum After {
    Quit,
    New,
    Open,
    Load(PathBuf),
}

#[derive(Serialize, Deserialize)]
pub struct Recovery {
    pub path: Option<PathBuf>,
    pub project: Project,
}

fn config_file(name: &str) -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("stompforge").join(name))
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())
}

pub fn load_config<T: serde::de::DeserializeOwned + Default>(name: &str) -> T {
    config_file(name).and_then(|p| read_json(&p).ok()).unwrap_or_default()
}

pub fn load_recovery() -> Option<Recovery> {
    read_json(&config_file("recovery.json")?).ok()
}

pub fn clear_recovery() {
    if let Some(p) = config_file("recovery.json") {
        // Nothing to do if there was no recovery copy.
        let _ = std::fs::remove_file(p);
    }
}

fn project_dialog(extensions: &[&str]) -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("StompForge project", extensions)
}

/// True for the current format, as opposed to an old `.json` project.
fn is_stomp(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
}

pub fn confirm(title: &str, text: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title(title)
        .set_description(text)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}

impl App {
    pub fn save_settings(&mut self) {
        if let Some(Err(e)) = config_file("settings.json").map(|p| write_json(&p, &self.settings)) {
            self.status = format!("Could not save settings: {e}");
        }
    }

    pub fn save_library(&mut self) {
        let lib: &Library = &self.library;
        if let Some(Err(e)) = config_file("library.json").map(|p| write_json(&p, lib)) {
            self.status = format!("Could not save your library: {e}");
        }
    }

    /// A copy of unsaved work, in case the program stops unexpectedly.
    pub fn autosave(&mut self, ctx: &egui::Context) {
        if self.quitting || self.recovery.is_some() || self.committed == self.autosaved {
            return;
        }
        let now = ctx.input(|i| i.time);
        if now - self.autosave_time < 3.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs(3));
            return;
        }
        self.autosave_time = now;
        self.autosaved = self.committed.clone();
        if self.committed == self.saved {
            clear_recovery();
        } else if let Some(p) = config_file("recovery.json") {
            let copy = Recovery { path: self.path.clone(), project: self.committed.clone() };
            if let Err(e) = write_json(&p, &copy) {
                self.status = format!("Could not write the recovery copy: {e}");
            }
        }
    }

    fn remember(&mut self, path: &Path) {
        self.settings.recent.retain(|p| p != path);
        self.settings.recent.insert(0, path.to_path_buf());
        self.settings.recent.truncate(8);
        self.save_settings();
    }

    pub fn set_project(&mut self, p: Project) {
        self.committed = p.clone();
        self.autosaved = p.clone();
        self.saved = p.clone();
        self.project = p;
        self.clear_selection();
        self.follow_enclosure();
        self.undo.clear();
        self.redo.clear();
    }

    /// Do `next` now, or first ask about saving if that would lose changes.
    pub fn unless_unsaved(&mut self, ctx: &egui::Context, next: After) {
        if self.project == self.saved {
            self.proceed(ctx, next);
        } else {
            self.pending = Some(next);
        }
    }

    fn proceed(&mut self, ctx: &egui::Context, next: After) {
        match next {
            After::Quit => {
                clear_recovery();
                self.quitting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            After::New => {
                let p = Project { enclosure: self.project.enclosure.clone(), ..Default::default() };
                self.set_project(p);
                self.path = None;
                clear_recovery();
            }
            After::Open => {
                if let Some(f) = project_dialog(&[EXTENSION, "json"]).pick_file() {
                    self.load(f);
                }
            }
            After::Load(path) => self.load(path),
        }
    }

    pub fn unsaved_window(&mut self, ctx: &egui::Context) {
        let Some(next) = &self.pending else { return };
        let name = match self.path.as_ref().and_then(|p| p.file_name()) {
            Some(n) => n.to_string_lossy().into_owned(),
            None => format!("{}.{EXTENSION}", self.project.title),
        };
        let when = match next {
            After::Quit => "before quitting",
            After::New => "before starting a new project",
            After::Open | After::Load(_) => "before opening another project",
        };
        #[derive(Clone, Copy)]
        enum Choice {
            Discard,
            Cancel,
            Save,
        }
        let mut choice = None;
        let shown = egui::Modal::new(egui::Id::unique("unsaved")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.add_space(4.0);
            ui.label(egui::RichText::new(format!("Do you want to save the changes to \"{name}\" {when}?")).size(15.0).strong());
            ui.add_space(6.0);
            ui.label("Your changes will be lost if you don't save them.");
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                let button = |ui: &mut egui::Ui, text: &str, main: bool| {
                    ui.add(egui::Button::new(text).selected(main).min_size(egui::vec2(96.0, 28.0))).clicked()
                };
                if button(ui, "Don't save", false) {
                    choice = Some(Choice::Discard);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if button(ui, "Save", true) {
                        choice = Some(Choice::Save);
                    }
                    if button(ui, "Cancel", false) {
                        choice = Some(Choice::Cancel);
                    }
                });
            });
        });
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
            choice = Some(Choice::Save);
        }
        if shown.should_close() && choice.is_none() {
            choice = Some(Choice::Cancel);
        }
        let Some(choice) = choice else { return };
        let Some(next) = self.pending.take() else { return };
        match choice {
            Choice::Discard => self.proceed(ctx, next),
            // Cancelling the file dialog, or a failed write, stays put.
            Choice::Save => {
                if self.save(false) {
                    self.proceed(ctx, next);
                }
            }
            Choice::Cancel => {}
        }
    }

    pub fn load(&mut self, path: PathBuf) {
        match project_file::read(&path) {
            Ok(p) => {
                self.set_project(p);
                clear_recovery();
                self.status = format!("Opened {}", path.display());
                self.remember(&path);
                self.path = Some(path);
            }
            Err(e) => self.status = format!("Could not open {}: {e}", path.display()),
        }
    }

    /// True if the project was written.
    pub fn save(&mut self, choose: bool) -> bool {
        let path = match (&self.path, choose) {
            (Some(p), false) if is_stomp(p) => Some(p.clone()),
            // A new project, or an old .json one: ask where the .stomp goes.
            _ => {
                let mut dialog = project_dialog(&[EXTENSION]).set_file_name(format!("{}.{EXTENSION}", self.project.title));
                if let Some(dir) = self.path.as_ref().and_then(|p| p.parent()) {
                    dialog = dialog.set_directory(dir);
                }
                dialog.save_file()
            }
        };
        let Some(path) = path else { return false };
        match project_file::write(&path, &self.project) {
            Ok(()) => {
                self.saved = self.project.clone();
                clear_recovery();
                self.status = format!("Saved {}", path.display());
                self.remember(&path);
                self.path = Some(path);
                true
            }
            Err(e) => {
                self.status = format!("Save failed: {e}");
                false
            }
        }
    }

    pub fn import_artwork_dialog(&mut self) {
        if let Some(f) = rfd::FileDialog::new().add_filter("SVG vector image", &["svg"]).pick_file() {
            self.import_artwork(&f);
        }
    }

    pub fn import_artwork(&mut self, path: &Path) {
        let loaded = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|svg| self.art.natural_size(&svg).map(|size| (svg, size)));
        match loaded {
            Ok((svg, (w, h))) if w > 0.0 && h > 0.0 => {
                let e = &self.project.enclosure;
                // Keep the drawing's own size unless it is bigger than the face.
                let fit = (e.width / w).min(e.length / h);
                let width = if fit < 0.97 { (w * fit * 10.0).round() / 10.0 } else { (w * 100.0).round() / 100.0 };
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.status = format!("Imported {name}: drag to move, corners to resize");
                self.project.artwork = Some(Artwork {
                    name,
                    svg,
                    x: 0.0,
                    y: 0.0,
                    width,
                    aspect: h / w,
                    opacity: 0.7,
                    locked: false,
                    hidden: false,
                    turns: 0,
                    crop: None,
                });
                self.clear_selection();
                self.art_selected = true;
            }
            Ok(_) => self.status = "That image has no size".into(),
            Err(e) => self.status = format!("Could not read the SVG: {e}"),
        }
    }

    pub fn export_window(&mut self, ctx: &egui::Context) {
        if !self.show_export {
            return;
        }
        let mut open = true;
        let mut go = false;
        egui::Window::new("Export")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                use ExportFile::*;
                let groups: [(&str, &[ExportFile]); 3] = [
                    ("Drill template", &[DrillPdf, DrillSvg]),
                    ("PCB guides", &[ControlsSvg, ControlsDxf, KeepoutsSvg, KeepoutsDxf]),
                    ("Parts list", &[PositionsCsv]),
                ];
                ui.spacing_mut().item_spacing = egui::vec2(10.0, 9.0);
                ui.set_width(460.0);
                ui.add_space(4.0);
                ui.label("Choose the files to make. Point at one to see what it is for.");
                for (heading, files) in groups {
                    ui.add_space(8.0);
                    ui.strong(heading);
                    egui::Grid::new(heading).num_columns(2).min_col_width(290.0).spacing([18.0, 9.0]).show(ui, |ui| {
                        for &f in files {
                            let name = f.file_name().to_string();
                            let mut on = self.settings.export.contains(&name);
                            let tick = ui.checkbox(&mut on, f.description()).on_hover_text(f.hint());
                            if tick.changed() {
                                self.settings.export.retain(|n| n != &name);
                                if on {
                                    self.settings.export.push(name.clone());
                                }
                            }
                            ui.weak(&name).on_hover_text(f.hint());
                            ui.end_row();
                        }
                    });
                }
                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Select all").clicked() {
                        self.settings.export = ExportFile::ALL.iter().map(|f| f.file_name().to_string()).collect();
                    }
                    if ui.button("Select none").clicked() {
                        self.settings.export.clear();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let any = !self.settings.export.is_empty();
                        go = ui.add_enabled(any, egui::Button::new("Choose folder and export…").selected(any)).clicked();
                    });
                });
            });
        self.show_export = open;
        if !go {
            return;
        }
        self.save_settings();
        let files: Vec<ExportFile> = ExportFile::ALL.into_iter().filter(|f| self.settings.export.iter().any(|n| n == f.file_name())).collect();
        let Some(dir) = rfd::FileDialog::new().pick_folder() else { return };
        let existing = files.iter().filter(|f| dir.join(f.file_name()).exists()).count();
        if existing > 0 && !confirm("Replace files?", &format!("{existing} of these files are already in that folder. Replace them?")) {
            return;
        }
        self.status = match export(&self.project, &dir, &files) {
            Ok(()) => format!("Exported {} file(s) to {}", files.len(), dir.display()),
            Err(e) => format!("Export failed: {e}"),
        };
        self.show_export = false;
    }
}
