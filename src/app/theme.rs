//! Fonts and a look that follows each operating system's defaults.

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Theme};
use std::sync::Arc;

struct Look {
    accent: Color32,
    radius: u8,
    /// (panel, window, control, control hover, border) for light and dark.
    light: [u8; 5],
    dark: [u8; 5],
}

fn look() -> Look {
    if cfg!(target_os = "macos") {
        Look { accent: Color32::from_rgb(10, 122, 255), radius: 6, light: [236, 246, 255, 242, 206], dark: [40, 46, 74, 88, 70] }
    } else if cfg!(target_os = "windows") {
        Look { accent: Color32::from_rgb(0, 103, 192), radius: 4, light: [243, 249, 253, 238, 209], dark: [32, 44, 55, 64, 66] }
    } else {
        Look { accent: Color32::from_rgb(53, 132, 228), radius: 8, light: [250, 255, 232, 223, 210], dark: [36, 48, 58, 69, 66] }
    }
}

pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let inter: [(&str, &'static [u8]); 2] = [
        ("Inter", include_bytes!("../../assets/fonts/Inter-Regular.otf")),
        ("Inter SemiBold", include_bytes!("../../assets/fonts/Inter-SemiBold.otf")),
    ];
    for (name, data) in inter {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(data)));
    }
    // egui's own fonts stay behind Inter to supply any missing symbols.
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    let mut bold = proportional.clone();
    proportional.insert(0, "Inter".into());
    bold.insert(0, "Inter SemiBold".into());
    fonts.families.insert(semibold(), bold);
    ctx.set_fonts(fonts);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);

    let look = look();
    ctx.all_styles_mut(|s| {
        s.text_styles.insert(TextStyle::Body, FontId::proportional(13.5));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(13.5));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(11.0));
        s.text_styles.insert(TextStyle::Heading, FontId::new(14.5, semibold()));
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(9.0, 3.0);
        s.spacing.interact_size.y = 23.0;
        s.spacing.menu_margin = egui::Margin::same(6);
    });
    for theme in [Theme::Light, Theme::Dark] {
        let [panel, window, control, hover, border] = if theme == Theme::Light { look.light } else { look.dark };
        let g = Color32::from_gray;
        ctx.style_mut_of(theme, |s| {
            let v = &mut s.visuals;
            v.panel_fill = g(panel);
            v.window_fill = g(window);
            v.extreme_bg_color = g(if theme == Theme::Light { 255 } else { 24 });
            let text = g(if theme == Theme::Light { 30 } else { 228 });
            let r = CornerRadius::same(look.radius);
            v.window_corner_radius = CornerRadius::same(look.radius + 4);
            v.menu_corner_radius = CornerRadius::same(look.radius + 2);
            for (w, fill) in [
                (&mut v.widgets.noninteractive, panel),
                (&mut v.widgets.inactive, control),
                (&mut v.widgets.hovered, hover),
                (&mut v.widgets.active, hover),
                (&mut v.widgets.open, hover),
            ] {
                w.corner_radius = r;
                w.bg_fill = g(fill);
                w.weak_bg_fill = g(fill);
                w.bg_stroke = Stroke::new(1.0, g(border));
                w.fg_stroke = Stroke::new(1.0, text);
            }
            v.widgets.active.bg_stroke = Stroke::new(1.0, look.accent);
            v.selection.bg_fill = look.accent;
            v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
            v.hyperlink_color = look.accent;
        });
    }
}

pub fn accent() -> Color32 {
    look().accent
}
