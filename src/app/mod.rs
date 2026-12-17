//! The egui front end.

mod art;
mod canvas;
mod files;
mod menus;
#[cfg(target_os = "macos")]
mod native_menu;
mod panels;
mod platform;
mod print;
mod theme;
mod toolbox;
mod widgets;

use eframe::egui;
use files::{After, Recovery, Settings};
use std::path::PathBuf;
use stompforge::arrange::*;
use stompforge::check::{Issue, Severity, check};
use stompforge::library::Library;
use stompforge::model::*;

pub struct App {
    project: Project,
    path: Option<PathBuf>,
    library: Library,
    /// Name of the library size being edited, which "Save" replaces.
    entry: String,
    settings: Settings,
    /// Selected parts, the most recently picked last.
    selected: Vec<usize>,
    pcb_selected: bool,
    art_selected: bool,
    armed: Option<Part>,
    /// The text tool is waiting for a click on the box.
    armed_text: bool,
    /// The label picked on the layout, by position in the project's list.
    sel_label: Option<usize>,
    /// Put the cursor in the text box of the new label.
    /// The text being edited on the canvas, and whether to select it all first.
    editing_text: Option<usize>,
    edit_fresh: bool,
    pending_edit: Option<(usize, String, bool)>,
    flyout: Option<toolbox::Flyout>,
    show_enclosure: bool,
    /// Where the enclosure tool is, so its pop-up can hang off it and a click on it is not "outside".
    enclosure_button: egui::Rect,
    show_settings: bool,
    clipboard: Clip,
    view: canvas::View,
    art: art::ArtCache,
    status: String,
    new_part: Option<Part>,
    show_export: bool,
    print: Option<print::PrintDialog>,
    /// What to do once the user has dealt with unsaved changes.
    pending: Option<After>,
    /// Set once quitting is agreed, so the window is allowed to close.
    quitting: bool,
    show_help: bool,
    show_about: bool,
    #[cfg(target_os = "macos")]
    native_menu: Option<native_menu::NativeMenu>,
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    settings_note: Option<String>,
    about_icon: Option<egui::TextureHandle>,
    recovery: Option<Recovery>,
    undo: Vec<Project>,
    redo: Vec<Project>,
    committed: Project,
    saved: Project,
    autosaved: Project,
    autosave_time: f64,
    title: String,
}

/// What Copy and Cut hold: parts and text, as JSON on the system clipboard too.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct Clip {
    #[serde(default)]
    items: Vec<Item>,
    #[serde(default)]
    labels: Vec<Label>,
}

impl Clip {
    fn is_empty(&self) -> bool {
        self.items.is_empty() && self.labels.is_empty()
    }

    /// From the system clipboard: the current form, or the older bare list of parts.
    fn parse(text: &str) -> Option<Clip> {
        serde_json::from_str::<Clip>(text).ok().filter(|c| !c.is_empty()).or_else(|| serde_json::from_str::<Vec<Item>>(text).ok().map(|items| Clip { items, labels: vec![] }))
    }
}

pub fn run(file: Option<PathBuf>) -> eframe::Result {
    // Catch the "open this file" request from Finder as early as possible.
    #[cfg(target_os = "macos")]
    platform::opened::listen();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("StompForge")
        .with_app_id("stompforge")
        .with_inner_size([1320.0, 860.0])
        .with_min_inner_size([900.0, 600.0]);
    if let Some(icon) = icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "StompForge",
        options,
        Box::new(move |cc| {
            theme::install(&cc.egui_ctx);
            platform::quit_through_window();
            #[cfg(target_os = "macos")]
            {
                platform::opened::wake_with(&cc.egui_ctx);
                platform::opened::listen();
            }
            #[allow(unused_mut)]
            let mut app = App::new(file);
            #[cfg(target_os = "macos")]
            {
                app.native_menu = Some(native_menu::NativeMenu::new(&cc.egui_ctx));
            }
            app.apply_theme(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}

use panels::title_bar;

fn icon() -> Option<egui::IconData> {
    const PX: u32 = 256;
    let rgba = stompforge::raster::square_rgba(include_str!("../../assets/icon/stompforge.svg"), PX)?;
    Some(egui::IconData { rgba, width: PX, height: PX })
}

pub fn colour(s: Severity) -> egui::Color32 {
    match s {
        Severity::Error => egui::Color32::from_rgb(214, 60, 60),
        Severity::Warning => egui::Color32::from_rgb(200, 135, 20),
    }
}

impl App {
    fn new(file: Option<PathBuf>) -> Self {
        let project = Project::example();
        let mut app = App {
            committed: project.clone(),
            saved: project.clone(),
            autosaved: project.clone(),
            entry: project.enclosure.name.clone(),
            project,
            path: None,
            library: files::load_config("library.json"),
            settings: files::load_config("settings.json"),
            selected: vec![],
            pcb_selected: false,
            art_selected: false,
            armed: None,
            armed_text: false,
            sel_label: None,
            editing_text: None,
            edit_fresh: false,
            pending_edit: None,
            flyout: None,
            show_enclosure: false,
            enclosure_button: egui::Rect::NOTHING,
            show_settings: false,
            clipboard: Clip::default(),
            view: Default::default(),
            art: Default::default(),
            status: "Pick a tool on the left, then click on the box. Right-click for more.".into(),
            new_part: None,
            show_export: false,
            print: None,
            pending: None,
            quitting: false,
            show_help: false,
            show_about: false,
            #[cfg(target_os = "macos")]
            native_menu: None,
            settings_note: None,
            about_icon: None,
            recovery: files::load_recovery(),
            undo: vec![],
            redo: vec![],
            autosave_time: 0.0,
            title: String::new(),
        };
        if let Some(f) = file {
            app.load(f);
        }
        app
    }

    fn apply_theme(&self, ctx: &egui::Context) {
        use egui::ThemePreference as T;
        ctx.set_theme(match self.settings.theme {
            1 => T::Light,
            2 => T::Dark,
            // Many Linux desktops do not tell the window; ask them directly.
            _ => match platform::desktop_theme().filter(|_| ctx.system_theme().is_none()) {
                Some(dark) => if dark { T::Dark } else { T::Light },
                None => T::System,
            },
        });
    }

    /// Point "Save" at the library size matching the current enclosure.
    fn follow_enclosure(&mut self) {
        if self.library.contains(&self.project.enclosure.name) {
            self.entry = self.project.enclosure.name.clone();
        }
    }

    fn rotate_enclosure(&mut self) {
        rotate_enclosure(&mut self.project, self.settings.grid);
        self.view.fit();
    }

    /// Turn the box a quarter clockwise with everything on it.
    fn rotate_with_contents(&mut self) {
        stompforge::arrange::rotate_with_contents(&mut self.project);
        self.clear_selection();
        self.view.fit();
    }

    fn save_size(&mut self, replace: bool) {
        let e = self.project.enclosure.clone();
        let replacing = (replace && self.library.contains(&self.entry)).then(|| self.entry.clone());
        match self.library.save(replacing.as_deref(), &e) {
            Ok(()) => {
                self.entry = e.name.trim().to_string();
                self.project.enclosure.name = self.entry.clone();
                self.status = format!("Saved {} to your library", self.entry);
                self.save_library();
            }
            Err(message) => self.status = message,
        }
    }

    /// Remove the entry from the library. The project keeps its dimensions.
    fn delete_size(&mut self) {
        let name = self.entry.clone();
        if files::confirm("Delete enclosure size?", &format!("Delete {name} from your library?")) {
            self.library.delete(&name);
            self.status = format!("Deleted {name} from your library");
            self.save_library();
        }
    }

    fn clear_selection(&mut self) {
        self.selected.clear();
        self.pcb_selected = false;
        self.art_selected = false;
        self.sel_label = None;
        self.editing_text = None;
    }

    fn select_label(&mut self, i: usize) {
        self.clear_selection();
        self.sel_label = Some(i);
    }

    fn select_part(&mut self, i: usize) {
        self.clear_selection();
        self.selected.push(i);
    }

    fn toggle_part(&mut self, i: usize) {
        self.pcb_selected = false;
        self.art_selected = false;
        self.sel_label = None;
        match self.selected.iter().position(|&s| s == i) {
            Some(at) => {
                self.selected.remove(at);
            }
            None => self.selected.push(i),
        }
    }

    fn select_all(&mut self) {
        self.clear_selection();
        self.selected = (0..self.project.items.len()).collect();
    }

    /// Record an undo step once an edit (including a whole drag) has finished.
    fn history(&mut self, busy: bool) {
        if !busy && self.project != self.committed {
            self.undo.push(std::mem::replace(&mut self.committed, self.project.clone()));
            if self.undo.len() > 200 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }

    fn step(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some(p) = from.pop() {
            to.push(std::mem::replace(&mut self.project, p));
            self.committed = self.project.clone();
            self.clear_selection();
            self.follow_enclosure();
        }
    }

    fn delete_selected(&mut self) {
        let mut doomed = std::mem::take(&mut self.selected);
        doomed.sort_unstable();
        for i in doomed.into_iter().rev() {
            if i < self.project.items.len() {
                self.project.items.remove(i);
            }
        }
        if self.pcb_selected {
            self.project.pcb = None;
        }
        if self.art_selected {
            self.project.artwork = None;
        }
        if let Some(i) = self.sel_label.filter(|&i| i < self.project.labels.len()) {
            self.project.labels.remove(i);
        }
        self.clear_selection();
    }

    fn duplicate_label(&mut self) {
        let Some(t) = self.sel_label.and_then(|i| self.project.labels.get(i)).cloned() else { return };
        let mut copy = t;
        copy.u += 5.0;
        copy.v += 5.0;
        self.project.labels.push(copy);
        self.select_label(self.project.labels.len() - 1);
    }

    fn arm_text(&mut self) {
        self.armed = None;
        self.armed_text = !self.armed_text;
        if self.armed_text {
            self.status = "Text: click on the box to place it. Shift-click places several; Esc stops.".into();
        }
    }

    fn copy(&mut self, ctx: &egui::Context) {
        let label = self.sel_label.and_then(|i| self.project.labels.get(i)).cloned();
        if self.selected.is_empty() && label.is_none() {
            return;
        }
        self.clipboard = Clip { items: self.selected.iter().map(|&i| self.project.items[i].clone()).collect(), labels: label.into_iter().collect() };
        if let Ok(text) = serde_json::to_string(&self.clipboard) {
            ctx.copy_text(text);
        }
        let (p, t) = (self.clipboard.items.len(), self.clipboard.labels.len());
        self.status = match (p, t) {
            (_, 0) => format!("Copied {p} part(s)"),
            (0, _) => "Copied the text".into(),
            _ => format!("Copied {p} part(s) and {t} text"),
        };
    }

    /// Add copies with fresh labels, stepped aside if something is there.
    fn insert(&mut self, items: Vec<Item>) {
        if items.is_empty() {
            return;
        }
        self.clear_selection();
        let taken = |p: &Project, it: &Item| p.items.iter().any(|o| o.face == it.face && o.u == it.u && o.v == it.v);
        let shift = if items.iter().any(|it| taken(&self.project, it)) { 5.0 } else { 0.0 };
        for mut it in items {
            it.u += shift;
            it.label = self.project.next_label(&it.part.prefix);
            self.project.items.push(it);
            self.selected.push(self.project.items.len() - 1);
        }
    }

    /// Paste parts and text; anything that lands on its original is stepped aside.
    fn paste(&mut self, clip: Clip) {
        let Clip { items, labels } = clip;
        let any_items = !items.is_empty();
        self.insert(items);
        let mut last = None;
        for mut t in labels {
            while self.project.labels.iter().any(|o| o.face == t.face && (o.u - t.u).abs() < 0.01 && (o.v - t.v).abs() < 0.01) {
                t.u += 5.0;
                t.v += 5.0;
            }
            self.project.labels.push(t);
            last = Some(self.project.labels.len() - 1);
        }
        if let (false, Some(i)) = (any_items, last) {
            self.select_label(i);
        }
    }

    fn duplicate(&mut self) {
        if self.selected.is_empty() {
            self.duplicate_label();
            return;
        }
        let copies = self.selected.iter().map(|&i| self.project.items[i].clone()).collect();
        self.insert(copies);
    }

    fn rotate_selected(&mut self) {
        // Text turns a quarter at a time, as the +90° button does.
        if self.selected.is_empty() {
            if let Some(t) = self.sel_label.and_then(|i| self.project.labels.get_mut(i)) {
                t.rotation = (t.rotation + 90.0).rem_euclid(360.0);
            }
            return;
        }
        for &i in &self.selected {
            let it = &mut self.project.items[i];
            it.turns = (it.turns + 1) % 4;
        }
    }

    fn add_pcb(&mut self) {
        let e = &self.project.enclosure;
        let (most_w, most_l) = e.pcb_max.unwrap_or((f64::MAX, f64::MAX));
        self.project.pcb = Some(Pcb {
            width: (2.0 * e.inner_half().0 - 4.0).min(most_w).floor(),
            length: (e.length * 0.6).min(most_l).round(),
            x: 0.0,
            y: -(e.length * 0.12).round(),
        });
        self.clear_selection();
        self.pcb_selected = true;
    }

    fn centre_pcb(&mut self, x: bool, y: bool) {
        if let Some(b) = &mut self.project.pcb {
            if x {
                b.x = 0.0;
            }
            if y {
                b.y = 0.0;
            }
        }
    }

    /// Trim the artwork's box to what is drawn in it, or put the whole drawing back.
    fn trim_artwork(&mut self, to_content: bool) {
        let Some(svg) = self.project.artwork.as_ref().map(|a| a.svg.clone()) else { return };
        let r = &mut self.art.renderer;
        let Some(whole) = r.whole_size(&svg) else { return };
        let target = if to_content { r.content_box(&svg) } else { Some((0.0, 0.0, whole.0, whole.1)) };
        match (target, &mut self.project.artwork) {
            (Some(t), Some(a)) => a.show_part(whole, t),
            _ => self.status = "There is nothing drawn in this artwork to trim to".into(),
        }
    }

    fn centre_artwork(&mut self, x: bool, y: bool) {
        if let Some(a) = &mut self.project.artwork {
            if x {
                a.x = 0.0;
            }
            if y {
                a.y = 0.0;
            }
        }
    }

    /// Centre the selected parts on their panel, or on the PCB.
    /// Centre the selected text on its panel, across and/or down.
    fn centre_label(&mut self, x: bool, y: bool) {
        let Some(i) = self.sel_label.filter(|&i| i < self.project.labels.len()) else { return };
        let e = self.project.enclosure.clone();
        let t = &mut self.project.labels[i];
        let mid = stompforge::export::to_sheet(&e, t.face, 0.0, if t.face == Face::Front { 0.0 } else { e.depth / 2.0 });
        let (mut sx, mut sy) = stompforge::export::to_sheet(&e, t.face, t.u, t.v);
        if x {
            sx = mid.0;
        }
        if y {
            sy = mid.1;
        }
        (t.u, t.v) = stompforge::export::from_sheet(&e, t.face, sx, sy);
    }

    fn centre_selected(&mut self, on_pcb: bool, x: bool, y: bool) {
        let Some(&first) = self.selected.first() else { return };
        let e = &self.project.enclosure;
        let centre = match (on_pcb, self.project.pcb, self.project.items[first].face) {
            (true, Some(b), Face::Front) => (b.x, b.y),
            (true, ..) => return,
            (false, _, Face::Front) => (0.0, 0.0),
            (false, _, face) => stompforge::export::to_sheet(e, face, 0.0, e.depth / 2.0),
        };
        centre_group(&mut self.project, &self.selected, centre, x, y);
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

    fn define_part(&mut self) {
        let mut p = parts()[1].clone();
        p.name = "My part".into();
        p.prefix = "X".into();
        self.new_part = Some(p);
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let name = self.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
        let dirty = if self.project != self.saved { " •" } else { "" };
        let title = format!("{}{dirty} - StompForge", name.unwrap_or_else(|| self.project.title.clone()));
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    fn dropped_files(&mut self, ctx: &egui::Context) {
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            let path = f.path().to_path_buf();
            let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase());
            match ext.as_deref() {
                Some("svg") => self.import_artwork(&path),
                Some("stomp" | "json") => self.unless_unsaved(&ctx, After::Load(path)),
                _ => self.status = "Drop a .stomp project or a .svg artwork file".into(),
            }
        }
    }

    fn recovery_window(&mut self, ctx: &egui::Context) {
        let Some(r) = &self.recovery else { return };
        let title = r.project.title.clone();
        let mut choice = None;
        egui::Window::new("Restore unsaved work?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(format!("\"{title}\" had changes that were not saved."));
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new("Restore").selected(true)).clicked() {
                        choice = Some(true);
                    }
                    if ui.button("Discard").clicked() {
                        choice = Some(false);
                    }
                });
            });
        match choice {
            Some(true) => {
                if let Some(r) = self.recovery.take() {
                    self.path = r.path;
                    self.project = r.project;
                    self.committed = self.project.clone();
                    self.clear_selection();
                    self.follow_enclosure();
                }
            }
            Some(false) => {
                self.recovery = None;
                files::clear_recovery();
            }
            None => {}
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // With the recovery question still open, keep that copy for next time.
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting && self.recovery.is_none() {
            if self.project == self.saved {
                files::clear_recovery();
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.pending = Some(After::Quit);
                self.show_export = false;
                self.print = None;
                self.new_part = None;
            }
        }
        // Before the shortcuts below use up the key. Escape shuts an open list
        // first, then the enclosure window.
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && self.flyout.is_none() && !egui::Popup::is_any_open(&ctx) {
            self.show_enclosure = false;
            self.show_settings = false;
        }
        let modal = self.recovery.is_some() || self.pending.is_some() || self.show_export || self.print.is_some() || self.new_part.is_some();
        if !modal {
            self.dropped_files(&ctx);
            self.keys(&ctx);
        } else if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.show_export = false;
            self.print = None;
            self.new_part = None;
        }
        // On a Mac the menus are at the top of the screen instead.
        #[cfg(target_os = "macos")]
        self.native_menu_frame(ui.ctx());
        #[cfg(target_os = "macos")]
        for path in platform::opened::take() {
            let ctx = ui.ctx().clone();
            self.unless_unsaved(&ctx, files::After::Load(path));
        }
        #[cfg(not(target_os = "macos"))]
        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        egui::Panel::left("tools").resizable(false).exact_size(self.toolbox_width()).show(ui, |ui| {
            let bar = egui::scroll_area::ScrollBarVisibility::AlwaysHidden;
            egui::ScrollArea::vertical().scroll_bar_visibility(bar).show(ui, |ui| self.toolbox(ui));
        });
        let issues: Vec<Issue> = check(&self.project);
        egui::Panel::right("right").default_size(290.0).show(ui, |ui| {
            // The checks sit under a divider that can be dragged.
            egui::Panel::bottom("fit_checks").resizable(true).default_size(190.0).size_range(70.0..=600.0).show(ui, |ui| {
                self.fit_checks(ui, &issues);
            });
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
                title_bar(ui, "Properties");
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.right_panel(ui));
            });
        });
        // The panels above may have added or removed items.
        let issues = check(&self.project);
        egui::CentralPanel::default().show(ui, |ui| self.canvas(ui, &issues));
        self.enclosure_window(&ctx);
        self.settings_window(&ctx);
        self.part_window(&ctx);
        self.export_window(&ctx);
        self.print_window(&ctx);
        self.help_windows(&ctx);
        self.recovery_window(&ctx);
        self.unsaved_window(&ctx);
        let busy = ctx.input(|i| i.pointer.any_down()) || ctx.egui_wants_keyboard_input();
        self.history(busy);
        self.autosave(&ctx);
        self.update_title(&ctx);
    }
}
