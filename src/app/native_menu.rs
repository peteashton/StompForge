//! The Mac menu bar at the top of the screen. The same commands as the menus in
//! the window (which Windows and Linux use), built with the system's own menus.

use super::files::{After, confirm};
use super::menus::ALIGNMENTS;
use super::App;
use eframe::egui;
use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use std::sync::Mutex;
use stompforge::arrange::*;
use stompforge::model::Face;

/// Menu choices waiting for the app to deal with them.
static CHOSEN: Mutex<Vec<String>> = Mutex::new(Vec::new());

type When = fn(&App) -> bool;

pub struct NativeMenu {
    items: Vec<(MenuItem, When)>,
    checks: Vec<(CheckMenuItem, fn(&App) -> bool)>,
    recent: Submenu,
    shown_recent: Vec<std::path::PathBuf>,
    _menu: Menu,
}

fn cmd(code: Code) -> Option<Accelerator> {
    Some(Accelerator::new(Some(Modifiers::SUPER), code))
}

fn cmd_shift(code: Code) -> Option<Accelerator> {
    Some(Accelerator::new(Some(Modifiers::SUPER | Modifiers::SHIFT), code))
}

fn always(_: &App) -> bool {
    true
}

fn some_selected(a: &App) -> bool {
    !a.selected.is_empty()
}

fn parts_or_text(a: &App) -> bool {
    !a.selected.is_empty() || a.sel_label.is_some()
}

fn level(a: &App) -> bool {
    !a.selected.is_empty() && same_face(&a.project, &a.selected)
}

fn level_or_text(a: &App) -> bool {
    level(a) || (a.selected.is_empty() && a.sel_label.is_some())
}

fn artwork_free(a: &App) -> bool {
    a.project.artwork.as_ref().is_some_and(|x| !x.locked)
}

impl NativeMenu {
    pub fn new(ctx: &egui::Context) -> NativeMenu {
        let ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
            if let Ok(mut v) = CHOSEN.lock() {
                v.push(e.id.0.clone());
            }
            ctx.request_repaint();
        }));
        let menu = Menu::new();
        let mut me = NativeMenu { items: vec![], checks: vec![], recent: Submenu::new("Open Recent", true), shown_recent: vec![], _menu: menu.clone() };

        // The application menu.
        let app = Submenu::new("StompForge", true);
        me.add(&app, "about", "About StompForge", None, always);
        let _ = app.append(&PredefinedMenuItem::separator());
        me.add(&app, "settings", "Settings…", cmd(Code::Comma), always);
        let _ = app.append(&PredefinedMenuItem::separator());
        let _ = app.append(&PredefinedMenuItem::services(None));
        let _ = app.append(&PredefinedMenuItem::separator());
        let _ = app.append(&PredefinedMenuItem::hide(None));
        let _ = app.append(&PredefinedMenuItem::hide_others(None));
        let _ = app.append(&PredefinedMenuItem::show_all(None));
        let _ = app.append(&PredefinedMenuItem::separator());
        // Closes the window, so that unsaved changes are asked about first.
        me.add(&app, "quit", "Quit StompForge", cmd(Code::KeyQ), always);

        let file = Submenu::new("File", true);
        me.add(&file, "new", "New", cmd(Code::KeyN), always);
        me.add(&file, "open", "Open…", cmd(Code::KeyO), always);
        let _ = file.append(&me.recent);
        let _ = file.append(&PredefinedMenuItem::separator());
        me.add(&file, "save", "Save", cmd(Code::KeyS), always);
        me.add(&file, "save_as", "Save As…", cmd_shift(Code::KeyS), always);
        me.add(&file, "revert", "Revert to Saved", None, |a| a.path.is_some() && a.project != a.saved);
        let _ = file.append(&PredefinedMenuItem::separator());
        me.add(&file, "import_art", "Import Artwork…", None, always);
        me.add(&file, "export", "Export…", cmd(Code::KeyE), always);
        me.add(&file, "print", "Print…", cmd(Code::KeyP), always);

        // No shortcuts shown here: Cut, Copy, Paste and the rest also have to
        // work in text boxes, so the window handles those keys itself.
        let edit = Submenu::new("Edit", true);
        me.add(&edit, "undo", "Undo", None, |a| !a.undo.is_empty());
        me.add(&edit, "redo", "Redo", None, |a| !a.redo.is_empty());
        let _ = edit.append(&PredefinedMenuItem::separator());
        me.add(&edit, "cut", "Cut", None, parts_or_text);
        me.add(&edit, "copy", "Copy", None, parts_or_text);
        me.add(&edit, "paste", "Paste", None, |a| !a.clipboard.is_empty());
        me.add(&edit, "duplicate", "Duplicate", None, parts_or_text);
        me.add(&edit, "rotate", "Rotate", None, parts_or_text);
        me.add(&edit, "delete", "Delete", None, |a| some_selected(a) || a.pcb_selected || a.art_selected || a.sel_label.is_some());
        me.add(&edit, "select_all", "Select All", None, |a| !a.project.items.is_empty());

        let arrange = Submenu::new("Arrange", true);
        let align = Submenu::new("Align", true);
        for (_, name) in ALIGNMENTS {
            me.add(&align, &format!("align:{name}"), name, None, |a| a.selected.len() > 1 && level(a));
        }
        let distribute = Submenu::new("Distribute", true);
        me.add(&distribute, "distribute:x", "Horizontally", None, |a| a.selected.len() > 2 && level(a));
        me.add(&distribute, "distribute:y", "Vertically", None, |a| a.selected.len() > 2 && level(a));
        let on_panel = Submenu::new("Centre on Panel", true);
        let on_pcb = Submenu::new("Centre on PCB", true);
        for (id, name) in [("xy", "Both"), ("x", "Horizontally"), ("y", "Vertically")] {
            me.add(&on_panel, &format!("panel:{id}"), name, None, level_or_text);
            me.add(&on_pcb, &format!("pcb:{id}"), name, None, |a| level(a) && a.project.items[a.selected[0]].face == Face::Front && a.project.pcb.is_some());
        }
        for sub in [&align, &distribute, &on_panel, &on_pcb] {
            let _ = arrange.append(sub);
        }
        let _ = arrange.append(&PredefinedMenuItem::separator());
        me.add(&arrange, "rotate_box", "Rotate Enclosure", None, always);
        me.add(&arrange, "rotate_all", "Rotate Enclosure and Controls", None, always);
        let _ = arrange.append(&PredefinedMenuItem::separator());
        let pcb = Submenu::new("PCB Outline", true);
        me.add(&pcb, "pcb_add", "Add PCB Outline", None, |a| a.project.pcb.is_none());
        for (id, name) in [("xy", "Centre Both"), ("x", "Centre Horizontally"), ("y", "Centre Vertically")] {
            me.add(&pcb, &format!("pcb_centre:{id}"), name, None, |a| a.project.pcb.is_some());
        }
        me.add(&pcb, "pcb_remove", "Remove PCB Outline", None, |a| a.project.pcb.is_some());
        let art = Submenu::new("Artwork", true);
        me.add(&art, "art_import", "Import SVG…", None, always);
        for (id, name) in [("xy", "Centre Both"), ("x", "Centre Horizontally"), ("y", "Centre Vertically")] {
            me.add(&art, &format!("art_centre:{id}"), name, None, artwork_free);
        }
        me.add(&art, "art_turn", "Turn a Quarter Clockwise", None, artwork_free);
        me.add(&art, "art_trim", "Trim to Content", None, artwork_free);
        me.add(&art, "art_untrim", "Untrim", None, |a| a.project.artwork.as_ref().is_some_and(|x| !x.locked && x.crop.is_some()));
        me.check(&art, "art_lock", "Lock Position", |a| a.project.artwork.as_ref().is_some_and(|x| x.locked));
        me.check(&art, "art_hide", "Hide", |a| a.project.artwork.as_ref().is_some_and(|x| x.hidden));
        me.add(&art, "art_remove", "Remove Artwork", None, |a| a.project.artwork.is_some());
        let _ = arrange.append(&pcb);
        let _ = arrange.append(&art);

        let view = Submenu::new("View", true);
        me.add(&view, "zoom_in", "Zoom In", cmd(Code::Equal), always);
        me.add(&view, "zoom_out", "Zoom Out", cmd(Code::Minus), always);
        me.add(&view, "fit", "Fit to Window", cmd(Code::Digit0), always);

        let window = Submenu::new("Window", true);
        let _ = window.append(&PredefinedMenuItem::minimize(None));
        let _ = window.append(&PredefinedMenuItem::maximize(None));

        let help = Submenu::new("Help", true);
        me.add(&help, "help", "Mouse and Keyboard", None, always);

        for s in [&app, &file, &edit, &arrange, &view, &window, &help] {
            let _ = menu.append(s);
        }
        menu.init_for_nsapp();
        window.set_as_windows_menu_for_nsapp();
        help.set_as_help_menu_for_nsapp();
        me
    }

    fn add(&mut self, into: &Submenu, id: &str, text: &str, accel: Option<Accelerator>, when: When) {
        let item = MenuItem::with_id(id, text, true, accel);
        let _ = into.append(&item);
        self.items.push((item, when));
    }

    fn check(&mut self, into: &Submenu, id: &str, text: &str, on: fn(&App) -> bool) {
        let item = CheckMenuItem::with_id(id, text, true, false, None);
        let _ = into.append(&item);
        self.checks.push((item, on));
    }
}

impl App {
    /// Keep the menu in step with the app, and carry out what was chosen.
    pub fn native_menu_frame(&mut self, ctx: &egui::Context) {
        if let Some(native) = self.native_menu.take() {
            let mut native = native;
            for (item, when) in &native.items {
                let ok = when(self);
                if item.is_enabled() != ok {
                    item.set_enabled(ok);
                }
            }
            for (item, on) in &native.checks {
                let ok = self.project.artwork.is_some();
                if item.is_enabled() != ok {
                    item.set_enabled(ok);
                }
                if item.is_checked() != on(self) {
                    item.set_checked(on(self));
                }
            }
            // The recent files, when they change.
            if native.shown_recent != self.settings.recent {
                for _ in 0..native.recent.items().len() {
                    let _ = native.recent.remove_at(0);
                }
                for (i, path) in self.settings.recent.iter().enumerate() {
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let _ = native.recent.append(&MenuItem::with_id(format!("recent:{i}"), name, true, None));
                }
                if !self.settings.recent.is_empty() {
                    let _ = native.recent.append(&PredefinedMenuItem::separator());
                    let _ = native.recent.append(&MenuItem::with_id("clear_recent", "Clear Menu", true, None));
                }
                native.shown_recent = self.settings.recent.clone();
            }
            self.native_menu = Some(native);
        }
        let chosen = CHOSEN.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default();
        for id in chosen {
            self.native_command(ctx, &id);
        }
    }

    fn native_command(&mut self, ctx: &egui::Context, id: &str) {
        let (a, b) = id.split_once(':').unwrap_or((id, ""));
        let (x, y) = (b.contains('x'), b.contains('y'));
        match a {
            "about" => self.show_about = true,
            "settings" => self.show_settings = true,
            "quit" => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            "new" => self.unless_unsaved(ctx, After::New),
            "open" => self.unless_unsaved(ctx, After::Open),
            "recent" => {
                if let Some(path) = b.parse::<usize>().ok().and_then(|i| self.settings.recent.get(i)).cloned() {
                    self.unless_unsaved(ctx, After::Load(path));
                }
            }
            "clear_recent" => {
                self.settings.recent.clear();
                self.save_settings();
            }
            "save" => {
                self.save(false);
            }
            "save_as" => {
                self.save(true);
            }
            "revert" => {
                if confirm("Revert to saved?", "This throws away the changes you have made since the last save.") {
                    if let Some(p) = self.path.clone() {
                        self.load(p);
                    }
                }
            }
            "import_art" | "art_import" => self.import_artwork_dialog(),
            "export" => self.show_export = true,
            "print" => self.open_print(),
            "undo" => self.step(true),
            "redo" => self.step(false),
            "cut" => {
                self.copy(ctx);
                self.delete_selected();
            }
            "copy" => self.copy(ctx),
            "paste" => self.paste(self.clipboard.clone()),
            "duplicate" => self.duplicate(),
            "rotate" => self.rotate_selected(),
            "delete" => self.delete_selected(),
            "select_all" => self.select_all(),
            "align" => {
                if let Some((how, _)) = ALIGNMENTS.iter().find(|(_, n)| *n == b) {
                    align(&mut self.project, &self.selected, *how);
                }
            }
            "distribute" => distribute(&mut self.project, &self.selected, if x { Axis::X } else { Axis::Y }),
            "panel" => {
                if self.selected.is_empty() {
                    self.centre_label(x, y);
                } else {
                    self.centre_selected(false, x, y);
                }
            }
            "pcb" => self.centre_selected(true, x, y),
            "rotate_box" => self.rotate_enclosure(),
            "rotate_all" => self.rotate_with_contents(),
            "pcb_add" => self.add_pcb(),
            "pcb_centre" => self.centre_pcb(x, y),
            "pcb_remove" => {
                self.project.pcb = None;
                self.pcb_selected = false;
            }
            "art_centre" => self.centre_artwork(x, y),
            "art_turn" => {
                if let Some(art) = &mut self.project.artwork {
                    art.quarter();
                }
            }
            "art_trim" => self.trim_artwork(true),
            "art_untrim" => self.trim_artwork(false),
            "art_lock" => {
                if let Some(art) = &mut self.project.artwork {
                    art.locked = !art.locked;
                    if art.locked {
                        self.art_selected = false;
                    }
                }
            }
            "art_hide" => {
                if let Some(art) = &mut self.project.artwork {
                    art.hidden = !art.hidden;
                    if art.hidden {
                        self.art_selected = false;
                    }
                }
            }
            "art_remove" => {
                self.project.artwork = None;
                self.art_selected = false;
            }
            "zoom_in" => self.view.zoom_by(1.25),
            "zoom_out" => self.view.zoom_by(0.8),
            "fit" => self.view.fit(),
            "help" => self.show_help = true,
            _ => {}
        }
    }
}
