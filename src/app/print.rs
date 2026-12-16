//! The Print dialog: what to print, a preview, and sending it on its way.

use super::App;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use std::path::{Path, PathBuf};
use std::process::Command;
use stompforge::draw::{Ink, Prim};
use stompforge::model::Project;
use stompforge::print::{Options, Page, Paper, Sheet, pages, to_pdf};

/// Systems that have the `lp` command for sending a file straight to a printer.
const DIRECT: bool = cfg!(not(target_os = "windows"));

#[derive(Default)]
pub struct PrintDialog {
    printers: Vec<String>,
    printer: String,
    copies: u32,
    current: usize,
    /// The pages, and what they were made from.
    built: Option<(Project, Options, Vec<Page>)>,
    picture: Option<(usize, egui::TextureHandle)>,
    message: String,
}

fn lpstat(arg: &str) -> String {
    let out = Command::new("lpstat").arg(arg).env("LC_ALL", "C").output();
    out.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// The installed printers, and the one used by default.
fn printers() -> (Vec<String>, String) {
    if !DIRECT {
        return (vec![], String::new());
    }
    let list: Vec<String> = lpstat("-e").lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
    let preferred = lpstat("-d").split_once(':').map(|(_, n)| n.trim().to_string());
    let chosen = preferred.filter(|p| list.contains(p)).or_else(|| list.first().cloned()).unwrap_or_default();
    (list, chosen)
}

fn send(file: &Path, printer: &str, copies: u32, paper: Paper) -> Result<(), String> {
    let out = Command::new("lp")
        .args(["-d", printer, "-n", &copies.to_string()])
        .args(["-o", &format!("media={}", paper.name()), "-o", "sides=one-sided", "-o", "print-scaling=none"])
        .args(["-t", "StompForge"])
        .arg(file)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

/// Show a file in whatever normally opens it.
fn open_file(file: &Path) -> Result<(), String> {
    let program = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(program).arg(file).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Where the file to be printed or viewed is written.
fn spool_file(title: &str, pdf: &[u8]) -> Result<PathBuf, String> {
    let dir = dirs::cache_dir().ok_or("no folder for temporary files")?.join("stompforge");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name: String = title.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
    let path = dir.join(format!("{name} print.pdf"));
    std::fs::write(&path, pdf).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Draw a page into `area`, keeping its shape.
fn preview(ui: &egui::Ui, painter: &egui::Painter, area: Rect, page: &Page, picture: Option<egui::TextureId>) {
    let (pw, ph) = (page.paper.0 as f32, page.paper.1 as f32);
    let k = (area.width() / pw).min(area.height() / ph);
    let paper = Rect::from_center_size(area.center(), Vec2::new(pw, ph) * k);
    painter.rect(paper, 0.0, Color32::WHITE, ui.visuals().widgets.noninteractive.bg_stroke, egui::StrokeKind::Outside);
    let d = &page.drawing;
    let corner = paper.center() - Vec2::new(d.size.0 as f32, d.size.1 as f32) * k / 2.0;
    let at = |p: (f64, f64)| corner + Vec2::new((p.0 - d.origin.0) as f32, (p.1 - d.origin.1) as f32) * k;
    let painter = painter.with_clip_rect(paper);
    if let (Some(i), Some(id)) = (&d.image, picture) {
        let to = (i.at.0 + i.size.0, i.at.1 + i.size.1);
        let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        painter.image(id, Rect::from_two_pos(at(i.at), at(to)), whole, Color32::WHITE);
    }
    for p in &d.prims {
        let ink = match *p {
            Prim::Line(_, _, i) | Prim::Circle(_, _, i) => i,
        };
        let (colour, mm) = match ink {
            Ink::Cut => (Color32::BLACK, 0.2),
            Ink::Guide => (Color32::from_rgb(48, 112, 192), 0.12),
            Ink::Text => (Color32::BLACK, 0.15),
        };
        let stroke = Stroke::new((mm * k).max(0.8), colour);
        match *p {
            Prim::Line(a, b, _) => {
                painter.line_segment([at(a), at(b)], stroke);
            }
            Prim::Circle(c, r, _) => {
                painter.circle_stroke(at(c), r as f32 * k, stroke);
            }
        }
    }
}

impl App {
    pub fn open_print(&mut self) {
        let (printers, printer) = printers();
        self.armed = None;
        self.armed_text = false;
        self.print = Some(PrintDialog { printers, printer, copies: 1, ..Default::default() });
    }

    pub fn print_window(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.print.take() else { return };
        let before = self.settings.print.clone();
        let has_art = self.project.artwork.is_some();
        let tall = (ctx.content_rect().height() - 170.0).clamp(380.0, 620.0);

        // Rebuild the pages only when something they come from has changed.
        let stale = dialog.built.as_ref().is_none_or(|(p, o, _)| *p != self.project || *o != self.settings.print);
        if stale {
            let built = pages(&self.project, &self.settings.print, &mut self.art.renderer);
            dialog.built = Some((self.project.clone(), self.settings.print.clone(), built));
            dialog.picture = None;
        }
        let count = dialog.built.as_ref().map_or(0, |b| b.2.len());
        dialog.current = dialog.current.min(count.saturating_sub(1));

        let mut open = true;
        let mut action = None;
        #[derive(Clone, Copy)]
        enum Action {
            Print,
            View,
            Save,
        }
        egui::Window::new("Print")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.allocate_ui_with_layout(Vec2::new(720.0, tall), egui::Layout::left_to_right(egui::Align::Min), |ui| {
                    // Without a fixed height the divider would stretch the window.
                    ui.set_height(tall);
                    ui.allocate_ui_with_layout(Vec2::new(250.0, tall), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(250.0);
                        ui.spacing_mut().item_spacing.y = 8.0;
                        let options = &mut self.settings.print;
                        ui.strong("Pages");
                        for sheet in Sheet::ALL {
                            let mut on = options.sheets.contains(&sheet);
                            if ui.checkbox(&mut on, sheet.name()).on_hover_text(sheet.hint()).changed() {
                                options.sheets.retain(|s| *s != sheet);
                                if on {
                                    options.sheets.push(sheet);
                                }
                            }
                        }
                        ui.add_space(6.0);
                        ui.add_enabled(has_art, egui::Checkbox::new(&mut options.artwork, "Include artwork"))
                            .on_hover_text("On the drill template and face layout")
                            .on_disabled_hover_text("This project has no artwork");
                        ui.add_space(6.0);
                        egui::Grid::new("print setup").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                            ui.label("Paper");
                            egui::ComboBox::from_id_salt("paper").selected_text(options.paper.name()).show_ui(ui, |ui| {
                                for p in Paper::ALL {
                                    ui.selectable_value(&mut options.paper, p, p.name());
                                }
                            });
                            ui.end_row();
                            if !dialog.printers.is_empty() {
                                ui.label("Printer");
                                egui::ComboBox::from_id_salt("printer").width(170.0).truncate().selected_text(&dialog.printer).show_ui(ui, |ui| {
                                    for p in &dialog.printers {
                                        ui.selectable_value(&mut dialog.printer, p.clone(), p);
                                    }
                                });
                                ui.end_row();
                                ui.label("Copies");
                                ui.add(egui::DragValue::new(&mut dialog.copies).range(1..=20));
                                ui.end_row();
                            }
                        });
                        ui.add_space(6.0);
                        ui.label("Pages print at full size. Measure the 50 mm bar before you drill.");
                        if DIRECT && dialog.printers.is_empty() {
                            ui.weak("No printer found. You can still view or save a PDF.");
                        } else if !DIRECT {
                            ui.weak("To print, open the PDF and choose \"Actual size\" in the viewer's print settings.");
                        }
                        if !dialog.message.is_empty() {
                            ui.colored_label(ui.visuals().error_fg_color, &dialog.message);
                        }
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.set_width(440.0);
                        let (area, _) = ui.allocate_exact_size(Vec2::new(440.0, tall - 56.0), Sense::hover());
                        let page = dialog.built.as_ref().and_then(|b| b.2.get(dialog.current));
                        let Some(page) = page else {
                            let text = "Tick at least one page";
                            ui.painter().text(area.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(14.0), ui.visuals().weak_text_color());
                            return;
                        };
                        if let Some(i) = &page.drawing.image {
                            if dialog.picture.as_ref().is_none_or(|p| p.0 != dialog.current) {
                                let size = [i.pixels.0 as usize, i.pixels.1 as usize];
                                let image = egui::ColorImage::from_rgb(size, &i.rgb);
                                let texture = ui.ctx().load_texture("print preview", image, egui::TextureOptions::LINEAR);
                                dialog.picture = Some((dialog.current, texture));
                            }
                        }
                        let picture = dialog.picture.as_ref().filter(|p| p.0 == dialog.current).map(|p| p.1.id());
                        preview(ui, ui.painter(), area, page, picture);
                        ui.horizontal(|ui| {
                            if ui.add_enabled(dialog.current > 0, egui::Button::new("⏴ Previous")).clicked() {
                                dialog.current -= 1;
                            }
                            ui.label(format!("Page {} of {count}: {}", dialog.current + 1, page.name));
                            if ui.add_enabled(dialog.current + 1 < count, egui::Button::new("Next ⏵")).clicked() {
                                dialog.current += 1;
                            }
                        });
                        if page.name.contains(" of ") && page.name.ends_with(')') {
                            ui.weak("Too big for one sheet, so it is split. Trim the margins, overlap the pieces and match the crosses.");
                        }
                    });
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Save as PDF…").clicked() {
                        action = Some(Action::Save);
                    }
                    if ui.button("Open in PDF viewer").clicked() {
                        action = Some(Action::View);
                    }
                    if DIRECT {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let ready = !dialog.printer.is_empty() && count > 0;
                            let button = egui::Button::new("Print").selected(ready).min_size(Vec2::new(96.0, 26.0));
                            if ui.add_enabled(ready, button).clicked() {
                                action = Some(Action::Print);
                            }
                        });
                    }
                });
            });

        if before != self.settings.print {
            self.save_settings();
            // Show the new pages straight away.
            ctx.request_repaint();
        }
        if let (Some(action), Some((_, options, built))) = (action, &dialog.built) {
            if built.is_empty() {
                dialog.message = "Tick at least one page first.".into();
            } else {
                let pdf = to_pdf(built);
                let title = &self.project.title;
                let done = match action {
                    Action::Print => spool_file(title, &pdf)
                        .and_then(|f| send(&f, &dialog.printer, dialog.copies, options.paper))
                        .map(|_| Some(format!("Sent {} page(s) to {}", built.len(), dialog.printer))),
                    Action::View => spool_file(title, &pdf).and_then(|f| open_file(&f)).map(|_| Some("Opened the PDF".into())),
                    Action::Save => {
                        let chosen = rfd::FileDialog::new().add_filter("PDF", &["pdf"]).set_file_name(format!("{title}.pdf")).save_file();
                        match chosen {
                            Some(f) => std::fs::write(&f, &pdf).map(|_| Some(format!("Saved {}", f.display()))).map_err(|e| e.to_string()),
                            None => Ok(None),
                        }
                    }
                };
                match done {
                    Ok(Some(status)) => {
                        self.status = status;
                        open = false;
                    }
                    Ok(None) => {}
                    Err(e) => dialog.message = e,
                }
            }
        }
        if open {
            self.print = Some(dialog);
        }
    }
}
