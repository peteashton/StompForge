//! The toolbox down the left side: one tool for each kind of part, with its
//! variants in a fly-out, plus the enclosure.

use super::{App, theme};
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Response, Sense, Shape as Paint, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use stompforge::model::*;

/// Size of a tool button.
const TOOL: f32 = 38.0;
/// How long the button is held before the variants appear (seconds).
const HOLD: f64 = 0.3;
const ORANGE: Color32 = Color32::from_rgb(240, 130, 40);
const TEAL: Color32 = Color32::from_rgb(0, 150, 160);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pot,
    Rotary,
    Toggle,
    Led,
    Footswitch,
    Jack,
    Power,
    Other,
}

impl Kind {
    const ALL: [Kind; 8] = [Self::Pot, Self::Rotary, Self::Toggle, Self::Led, Self::Footswitch, Self::Jack, Self::Power, Self::Other];

    /// Which tool a part belongs under, going by its label prefix.
    fn of(p: &Part) -> Kind {
        match p.prefix.to_ascii_uppercase().as_str() {
            "RV" | "VR" => Self::Pot,
            "SW" | "S" if p.name.to_lowercase().contains("rotary") => Self::Rotary,
            "SW" | "S" => Self::Toggle,
            "D" | "LED" => Self::Led,
            "FS" => Self::Footswitch,
            "J" => Self::Jack,
            "DC" => Self::Power,
            _ => Self::Other,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Pot => "Potentiometers",
            Self::Rotary => "Rotary switches",
            Self::Toggle => "Toggle switches",
            Self::Led => "LEDs",
            Self::Footswitch => "Footswitches",
            Self::Jack => "Jack sockets",
            Self::Power => "Power sockets",
            Self::Other => "Other parts",
        }
    }
}

#[derive(Clone, Copy)]
enum Icon {
    Select,
    Enclosure,
    Part(Kind),
    Add,
    Artwork,
    Text,
}

/// The fly-out, and whether the press that opened it is still going on.
pub struct Flyout {
    kind: Kind,
    at: Pos2,
    holding: bool,
    fresh: bool,
}

/// Draw an icon inside `r`, which is square.
fn paint(p: &Painter, r: Rect, icon: Icon, ink: Color32) {
    let k = r.width() / 24.0;
    let at = |x: f32, y: f32| r.min + vec2(x, y) * k;
    let pen = Stroke::new(1.5 * k.max(0.8), ink);
    let hot = Stroke::new(2.0 * k.max(0.8), ORANGE);
    let line = |a: (f32, f32), b: (f32, f32), s: Stroke| {
        p.line_segment([at(a.0, a.1), at(b.0, b.1)], s);
    };
    let circle = |x: f32, y: f32, d: f32, s: Stroke| {
        p.circle_stroke(at(x, y), d * k / 2.0, s);
    };
    let disc = |x: f32, y: f32, d: f32, c: Color32| {
        p.circle_filled(at(x, y), d * k / 2.0, c);
    };
    let block = |x: f32, y: f32, w: f32, h: f32, round: f32, s: Stroke| {
        p.rect_stroke(Rect::from_min_size(at(x, y), vec2(w, h) * k), round * k, s, StrokeKind::Middle);
    };
    let path = |points: &[(f32, f32)], closed: bool, s: Stroke| {
        let v: Vec<Pos2> = points.iter().map(|&(x, y)| at(x, y)).collect();
        p.add(if closed { Paint::closed_line(v, s) } else { Paint::line(v, s) });
    };
    let hexagon = |x: f32, y: f32, d: f32, s: Stroke| {
        let v: Vec<(f32, f32)> = (0..6)
            .map(|i| {
                let a = i as f32 * std::f32::consts::FRAC_PI_3;
                (x + d / 2.0 * a.cos(), y + d / 2.0 * a.sin())
            })
            .collect();
        path(&v, true, s);
    };
    match icon {
        Icon::Select => {
            let arrow = [(7.0, 3.0), (7.0, 19.0), (11.2, 15.2), (13.8, 21.0), (16.8, 19.6), (14.2, 14.0), (19.5, 14.0)];
            path(&arrow, true, pen);
        }
        Icon::Enclosure => {
            p.rect_filled(Rect::from_min_size(at(5.0, 2.0), vec2(14.0, 20.0) * k), 2.5 * k, TEAL);
            block(5.0, 2.0, 14.0, 20.0, 2.5, pen);
            disc(9.0, 7.0, 4.0, ORANGE);
            disc(15.0, 7.0, 4.0, ORANGE);
            disc(12.0, 17.0, 5.0, Color32::from_gray(225));
        }
        Icon::Part(Kind::Pot) => {
            circle(12.0, 10.0, 15.0, pen);
            line((12.0, 10.0), (7.8, 5.8), hot);
            for x in [8.0, 12.0, 16.0] {
                line((x, 18.0), (x, 22.0), pen);
            }
        }
        Icon::Part(Kind::Rotary) => {
            circle(12.0, 13.0, 11.0, pen);
            line((12.0, 13.0), (12.0, 8.0), hot);
            for i in -2..=2 {
                let a = i as f32 * 0.8;
                let (s, c) = a.sin_cos();
                line((12.0 + 8.0 * s, 13.0 - 8.0 * c), (12.0 + 10.5 * s, 13.0 - 10.5 * c), pen);
            }
        }
        Icon::Part(Kind::Toggle) => {
            // Side view: lever, nut, the panel, and the body behind it.
            line((12.0, 10.0), (17.0, 3.5), hot);
            disc(17.0, 3.5, 4.0, ORANGE);
            block(8.5, 10.0, 7.0, 3.0, 0.5, pen);
            block(2.5, 13.0, 19.0, 2.0, 0.5, pen);
            block(6.5, 15.0, 11.0, 6.0, 1.2, pen);
            line((9.0, 21.0), (9.0, 23.0), pen);
            line((15.0, 21.0), (15.0, 23.0), pen);
        }
        Icon::Part(Kind::Led) => {
            path(&[(7.0, 16.0), (7.0, 10.0), (8.5, 6.5), (12.0, 5.0), (15.5, 6.5), (17.0, 10.0), (17.0, 16.0)], false, pen);
            line((5.0, 16.0), (19.0, 16.0), pen);
            line((9.5, 16.0), (9.5, 22.0), pen);
            line((14.5, 16.0), (14.5, 22.0), pen);
            disc(12.0, 11.0, 5.0, ORANGE);
        }
        Icon::Part(Kind::Footswitch) => {
            // Side view: the cap, the bushing, the panel, and the body behind it.
            p.rect_filled(Rect::from_min_size(at(6.0, 1.5), vec2(12.0, 8.5) * k), 3.5 * k, ORANGE);
            block(6.0, 1.5, 12.0, 8.5, 3.5, pen);
            block(9.0, 10.0, 6.0, 3.0, 0.5, pen);
            block(2.5, 13.0, 19.0, 2.0, 0.5, pen);
            block(5.0, 15.0, 14.0, 6.0, 1.2, pen);
            for x in [8.0, 12.0, 16.0] {
                line((x, 21.0), (x, 23.0), pen);
            }
        }
        Icon::Part(Kind::Jack) => {
            hexagon(12.0, 12.0, 21.0, pen);
            circle(12.0, 12.0, 13.0, pen);
            disc(12.0, 12.0, 7.0, ink);
            line((12.0, 5.5), (12.0, 8.5), hot);
        }
        Icon::Part(Kind::Power) => {
            block(3.0, 4.0, 18.0, 16.0, 3.0, pen);
            circle(12.0, 12.0, 10.0, pen);
            disc(12.0, 12.0, 3.5, ORANGE);
        }
        Icon::Part(Kind::Other) => {
            block(4.0, 6.0, 16.0, 12.0, 2.0, pen);
            disc(12.0, 12.0, 5.0, ORANGE);
        }
        Icon::Text => {
            line((5.0, 5.0), (19.0, 5.0), pen);
            line((12.0, 5.0), (12.0, 19.0), pen);
            line((9.0, 19.0), (15.0, 19.0), pen);
            line((4.0, 22.0), (20.0, 22.0), hot);
        }
        Icon::Artwork => {
            block(3.5, 5.0, 17.0, 14.0, 2.0, pen);
            path(&[(4.5, 17.0), (9.0, 11.5), (12.5, 15.0), (15.0, 12.5), (19.5, 17.0)], false, pen);
            disc(16.0, 8.8, 3.0, ORANGE);
        }
        Icon::Add => {
            line((12.0, 5.0), (12.0, 19.0), pen);
            line((5.0, 12.0), (19.0, 12.0), pen);
        }
    }
}

fn tool(ui: &mut Ui, icon: Icon, on: bool, more: bool) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(TOOL), Sense::click_and_drag());
    let v = ui.visuals();
    let fill = if on {
        theme::accent().gamma_multiply(0.45)
    } else if r.hovered() {
        v.widgets.hovered.weak_bg_fill
    } else {
        Color32::TRANSPARENT
    };
    let edge = if on { Stroke::new(1.0, theme::accent()) } else { Stroke::NONE };
    ui.painter().rect(rect, 6.0, fill, edge, StrokeKind::Inside);
    paint(ui.painter(), rect.shrink(6.0), icon, v.text_color());
    if more {
        // The mark that says there are variants underneath.
        let c = rect.right_bottom() - vec2(3.0, 3.0);
        let tri = vec![c, c - vec2(6.0, 0.0), c - vec2(0.0, 6.0)];
        ui.painter().add(Paint::convex_polygon(tri, v.weak_text_color(), Stroke::NONE));
    }
    r
}

impl App {
    /// Every part on offer, and whether it is one of the user's own.
    fn catalogue(&self) -> Vec<(Part, bool)> {
        let built_in = parts().into_iter().map(|p| (p, false));
        built_in.chain(self.library.parts.iter().cloned().map(|p| (p, true))).collect()
    }

    /// The variant a tool stands for: the one last picked from it.
    fn current_of<'a>(&self, kind: Kind, list: &'a [(Part, bool)]) -> Option<&'a (Part, bool)> {
        let remembered = self.settings.tools.get(kind.name());
        let mine = || list.iter().filter(|(p, _)| Kind::of(p) == kind);
        mine().find(|(p, _)| Some(&p.name) == remembered).or_else(|| mine().next())
    }

    fn arm(&mut self, part: Part) {
        let name = Kind::of(&part).name().to_string();
        if self.settings.tools.get(&name) != Some(&part.name) {
            self.settings.tools.insert(name, part.name.clone());
            self.save_settings();
        }
        self.status = format!("{}: click on the box to place it. Shift-click places several; Esc stops.", part.name);
        self.armed = Some(part);
        self.armed_text = false;
    }

    /// Width the toolbox panel needs for the chosen number of columns.
    pub fn toolbox_width(&self) -> f32 {
        let columns = self.settings.tool_columns.clamp(1, 2) as f32;
        columns * TOOL + (columns - 1.0) * 2.0 + 12.0
    }

    pub fn toolbox(&mut self, ui: &mut Ui) {
        let columns = self.settings.tool_columns.clamp(1, 2) as usize;
        let width = columns as f32 * TOOL + (columns as f32 - 1.0) * 2.0;
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        ui.set_width(width);
        ui.vertical_centered(|ui| {
            let (arrows, tip) = if columns == 1 { ("»", "Two columns of tools") } else { ("«", "One column of tools") };
            if ui.add(egui::Button::new(arrows).frame(false)).on_hover_text(tip).clicked() {
                self.settings.tool_columns = if columns == 1 { 2 } else { 1 };
                self.save_settings();
            }
        });
        let list = self.catalogue();
        // The tools flow into the columns; a gap separates the two sets.
        let grid = |ui: &mut Ui, id: &str, count: usize, button: &mut dyn FnMut(&mut Ui, usize)| {
            egui::Grid::new(id).spacing([2.0, 2.0]).min_col_width(TOOL).show(ui, |ui| {
                for i in 0..count {
                    button(ui, i);
                    if i % columns == columns - 1 {
                        ui.end_row();
                    }
                }
            });
        };
        grid(ui, "general", 2, &mut |ui, i| {
            if i == 0 {
                if tool(ui, Icon::Select, self.armed.is_none() && !self.armed_text, false).on_hover_text("Select and move (Esc)").clicked() {
                    self.armed = None;
                    self.armed_text = false;
                }
            } else {
                let name = format!("Enclosure: {}", self.project.enclosure.name);
                let r = tool(ui, Icon::Enclosure, self.show_enclosure, false);
                self.enclosure_button = r.rect;
                if r.on_hover_text(name).clicked() {
                    self.show_enclosure = !self.show_enclosure;
                }
            }
        });
        ui.separator();
        let kinds: Vec<Kind> = Kind::ALL.into_iter().filter(|&k| list.iter().any(|(p, _)| Kind::of(p) == k)).collect();
        // The part tools, then the one that defines a new part.
        grid(ui, "parts", kinds.len() + 1, &mut |ui, i| {
            if i < kinds.len() {
                self.part_tool(ui, kinds[i], &list);
            } else if tool(ui, Icon::Add, false, false).on_hover_text("Define a new part…").clicked() {
                self.define_part();
            }
        });
        ui.separator();
        grid(ui, "extras", 2, &mut |ui, i| {
            if i == 0 {
                if tool(ui, Icon::Artwork, false, false).on_hover_text("Import artwork (SVG)…").clicked() {
                    self.import_artwork_dialog();
                }
            } else if tool(ui, Icon::Text, self.armed_text, false).on_hover_text("Add a line of text").clicked() {
                self.arm_text();
            }
        });
        self.flyout_window(ui.ctx(), &list);
    }

    fn part_tool(&mut self, ui: &mut Ui, kind: Kind, list: &[(Part, bool)]) {
        let Some((part, _)) = self.current_of(kind, list).cloned() else { return };
        let count = list.iter().filter(|(p, _)| Kind::of(p) == kind).count();
        let on = self.armed.as_ref().is_some_and(|a| Kind::of(a) == kind);
        let open = self.flyout.as_ref().is_some_and(|f| f.kind == kind);
        let mut r = tool(ui, Icon::Part(kind), on, count > 1);
        if !open {
            let more = if count > 1 { "\nHold or right-click for other kinds" } else { "\nRight-click for more" };
            r = r.on_hover_text(format!("{}\n{}{more}", kind.name(), part.name));
        }
        // Holding, right-clicking or clicking the corner mark opens the list.
        let held_since = ui.input(|i| i.pointer.press_start_time().filter(|_| r.is_pointer_button_down_on()).map(|t| i.time - t));
        if held_since.is_some() && !open {
            ui.ctx().request_repaint();
        }
        let corner = r.clicked() && count > 1 && r.interact_pointer_pos().is_some_and(|p| {
            let d = r.rect.right_bottom() - p;
            d.x < 12.0 && d.y < 12.0
        });
        let long = held_since.is_some_and(|t| t >= HOLD);
        if !open && (long || corner || r.secondary_clicked()) {
            self.flyout = Some(Flyout { kind, at: r.rect.right_top() + vec2(6.0, 0.0), holding: long, fresh: true });
        } else if r.clicked() && !open {
            if self.armed.as_ref() == Some(&part) {
                self.armed = None;
            } else {
                self.arm(part);
            }
        }
    }

    fn flyout_window(&mut self, ctx: &egui::Context, list: &[(Part, bool)]) {
        let Some(mut fly) = self.flyout.take() else { return };
        let current = self.current_of(fly.kind, list).cloned();
        let (released, pressed, pointer) = ctx.input(|i| (i.pointer.any_released(), i.pointer.any_pressed(), i.pointer.interact_pos()));
        let mut chosen = None;
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let shown = egui::Area::new(egui::Id::unique("tool variants"))
            .order(egui::Order::Foreground)
            .fixed_pos(fly.at)
            .constrain(true)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.strong(fly.kind.name());
                    for (part, _) in list.iter().filter(|(p, _)| Kind::of(p) == fly.kind) {
                        let (row, r) = ui.allocate_exact_size(vec2(230.0, 28.0), Sense::click());
                        let on = current.as_ref().is_some_and(|c| c.0 == *part);
                        // A press that began on the tool never "hovers" here.
                        let under = pointer.is_some_and(|p| row.contains(p));
                        if under || on {
                            let fill = if under { theme::accent().gamma_multiply(0.45) } else { ui.visuals().widgets.hovered.weak_bg_fill };
                            ui.painter().rect_filled(row, 4.0, fill);
                        }
                        let icon = Rect::from_min_size(row.min + vec2(4.0, 3.0), Vec2::splat(22.0));
                        paint(ui.painter(), icon, Icon::Part(fly.kind), ui.visuals().text_color());
                        let text = pos2(row.left() + 34.0, row.center().y);
                        let font = egui::TextStyle::Body.resolve(ui.style());
                        ui.painter().text(text, egui::Align2::LEFT_CENTER, &part.name, font, ui.visuals().text_color());
                        if r.clicked() || (fly.holding && released && under) {
                            chosen = Some(part.clone());
                        }
                    }
                    let Some((part, mine)) = current.clone() else { return };
                    ui.separator();
                    ui.weak(&part.name);
                    if ui.button("Add to the middle of the face").clicked() {
                        let at = self.project.add(part.clone(), Face::Front, 0.0, 0.0);
                        self.select_part(at);
                        close = true;
                    }
                    if ui.button("New part based on this…").clicked() {
                        let mut copy = part.clone();
                        copy.name = format!("{} (mine)", part.name);
                        self.new_part = Some(copy);
                        close = true;
                    }
                    if mine && ui.button("Remove from my library").clicked() {
                        self.library.parts.retain(|p| p.name != part.name);
                        self.save_library();
                        close = true;
                    }
                });
            });
        // A press anywhere else dismisses the list.
        let outside = pointer.is_some_and(|p| !shown.response.rect.contains(p));
        if released {
            fly.holding = false;
        }
        close |= pressed && outside && !fly.fresh;
        fly.fresh = false;
        if let Some(part) = chosen {
            self.arm(part);
        } else if !close {
            self.flyout = Some(fly);
        }
    }

    /// The enclosure pop-up, hung off its tool like the fly-outs. A click
    /// anywhere else puts it away.
    pub fn enclosure_window(&mut self, ctx: &egui::Context) {
        if !self.show_enclosure {
            return;
        }
        let (pressed, pointer) = ctx.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos()));
        let height = (ctx.content_rect().height() - 70.0).max(200.0);
        let shown = egui::Area::new(egui::Id::NULL.with("enclosure pop-up"))
            .order(egui::Order::Foreground)
            .fixed_pos(self.enclosure_button.right_top() + vec2(6.0, 0.0))
            .constrain(true)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(270.0);
                    ui.strong("Enclosure");
                    ui.add_space(2.0);
                    egui::ScrollArea::vertical().max_height(height).show(ui, |ui| self.enclosure_panel(ui));
                });
            });
        // The size list opens a pop-up of its own; clicks in it do not count.
        let outside = pointer.is_some_and(|p| !shown.response.rect.contains(p) && !self.enclosure_button.contains(p));
        if pressed && outside && !egui::Popup::is_any_open(ctx) {
            self.show_enclosure = false;
        }
    }
}
