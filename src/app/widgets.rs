//! A number field with up/down arrows.

use eframe::egui::{self, Color32, Sense, Shape, Stroke, Ui, vec2};
use std::ops::RangeInclusive;

/// The next multiple of `step` above or below `v`, so 59.3 steps to 60 or 59.
pub fn stepped(v: f64, step: f64, up: bool) -> f64 {
    let k = v / step;
    let k = if up { (k + 1e-6).floor() + 1.0 } else { (k - 1e-6).ceil() - 1.0 };
    (k * step * 1e4).round() / 1e4
}

/// Up to two decimals, and none for whole numbers.
fn trimmed(n: f64) -> String {
    let s = format!("{n:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

/// Returns true if the value changed. Dragging and the arrows move in whole
/// steps; typing accepts any value.
pub fn spin(ui: &mut Ui, v: &mut f64, step: f64, range: RangeInclusive<f64>, suffix: &str) -> bool {
    let before = *v;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 1.0;
        let drag = egui::DragValue::new(v).range(range.clone()).speed(step / 4.0).custom_formatter(|n, _| trimmed(n)).suffix(suffix);
        let r = ui.add_sized([68.0, ui.spacing().interact_size.y], drag);
        if r.dragged() {
            *v = ((*v / step).round() * step * 1e4).round() / 1e4;
        }
        let (rect, _) = ui.allocate_exact_size(vec2(16.0, ui.spacing().interact_size.y), Sense::hover());
        for up in [true, false] {
            let mut half = rect;
            if up {
                half.max.y = rect.center().y;
            } else {
                half.min.y = rect.center().y;
            }
            let id = r.id.with(("arrow", up));
            let b = ui.interact(half, id, Sense::click_and_drag());
            let w = ui.style().interact(&b);
            ui.painter().rect_filled(half.shrink(0.5), 2.0, w.weak_bg_fill);
            let c = half.center();
            let d = if up { -2.5 } else { 2.5 };
            let tri = vec![c + vec2(-3.5, -d * 0.6), c + vec2(3.5, -d * 0.6), c + vec2(0.0, d)];
            ui.painter().add(Shape::convex_polygon(tri, w.fg_stroke.color, Stroke::new(0.0, Color32::TRANSPARENT)));
            // One step on press, then repeat while held.
            if b.is_pointer_button_down_on() {
                let now = ui.input(|i| i.time);
                let next: Option<f64> = ui.data(|d| d.get_temp(id));
                if next.is_none_or(|t| now >= t) {
                    *v = stepped(*v, step, up).clamp(*range.start(), *range.end());
                    let wait = if next.is_none() { 0.4 } else { 0.07 };
                    ui.data_mut(|d| d.insert_temp(id, now + wait));
                }
                ui.ctx().request_repaint();
            } else {
                // A quick tap can press and release within one frame.
                let held = ui.data(|d| d.get_temp::<f64>(id)).is_some();
                if b.clicked() && !held {
                    *v = stepped(*v, step, up).clamp(*range.start(), *range.end());
                }
                ui.data_mut(|d| d.remove::<f64>(id));
            }
        }
    });
    *v != before
}
