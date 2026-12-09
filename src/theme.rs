use std::fs;
use std::path::Path;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Shadow, Stroke,
    TextStyle, Theme, ThemePreference, Visuals,
};

use crate::config::ThemeMode;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub sidebar: Color32,
    pub surface: Color32,
    pub card: Color32,
    pub input: Color32,
    pub border: Color32,
    pub border_soft: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub hover: Color32,
    pub hover_strong: Color32,
    pub danger: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub selection: Color32,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            dark: true,
            bg: Color32::from_rgb(0x1B, 0x1C, 0x20),
            sidebar: Color32::from_rgb(0x17, 0x18, 0x1C),
            surface: Color32::from_rgb(0x21, 0x22, 0x27),
            card: Color32::from_rgb(0x26, 0x27, 0x2D),
            input: Color32::from_rgb(0x22, 0x23, 0x28),
            border: Color32::from_rgb(0x36, 0x37, 0x3E),
            border_soft: Color32::from_rgb(0x2D, 0x2E, 0x34),
            text: Color32::from_rgb(0xED, 0xED, 0xF0),
            muted: Color32::from_rgb(0xA0, 0xA1, 0xA9),
            faint: Color32::from_rgb(0x73, 0x74, 0x7D),
            accent: Color32::from_rgb(0xED, 0xED, 0xEF),
            on_accent: Color32::from_rgb(0x17, 0x18, 0x1C),
            hover: Color32::from_rgb(0x2F, 0x30, 0x37),
            hover_strong: Color32::from_rgb(0x38, 0x39, 0x41),
            danger: Color32::from_rgb(0xE2, 0xA0, 0xA0),
            success: Color32::from_rgb(0x9D, 0xB8, 0xA8),
            warning: Color32::from_rgb(0xC9, 0xB4, 0x8B),
            selection: Color32::from_rgb(0x3A, 0x3B, 0x43),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            bg: Color32::from_rgb(0xF3, 0xF4, 0xF7),
            sidebar: Color32::from_rgb(0xEC, 0xED, 0xF1),
            surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            input: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            border: Color32::from_rgb(0xE1, 0xE2, 0xE7),
            border_soft: Color32::from_rgb(0xEA, 0xEB, 0xEF),
            text: Color32::from_rgb(0x1B, 0x1C, 0x21),
            muted: Color32::from_rgb(0x6E, 0x70, 0x78),
            faint: Color32::from_rgb(0x96, 0x98, 0xA0),
            accent: Color32::from_rgb(0x1B, 0x1C, 0x21),
            on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            hover: Color32::from_rgb(0xF2, 0xF3, 0xF6),
            hover_strong: Color32::from_rgb(0xE9, 0xEA, 0xEF),
            danger: Color32::from_rgb(0xB4, 0x48, 0x48),
            success: Color32::from_rgb(0x4F, 0x77, 0x63),
            warning: Color32::from_rgb(0x8A, 0x6D, 0x32),
            selection: Color32::from_rgb(0xE3, 0xE4, 0xE8),
        }
    }

    pub fn from_ctx(ctx: &egui::Context) -> Self {
        if ctx.theme() == Theme::Dark {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn alpha(&self, color: Color32, alpha: u8) -> Color32 {
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
    }
}

pub fn set_theme(ctx: &egui::Context, mode: ThemeMode) {
    ctx.set_theme(match mode {
        ThemeMode::Dark => ThemePreference::Dark,
        ThemeMode::Light => ThemePreference::Light,
        ThemeMode::System => ThemePreference::System,
    });
}

/// Load Segoe UI / Microsoft YaHei UI from Windows so Chinese never falls back to tofu.
pub fn install_fonts(ctx: &egui::Context) -> String {
    let mut fonts = FontDefinitions::default();
    let mut proportional: Vec<String> = Vec::new();
    let mut monospace: Vec<String> = Vec::new();
    let mut cjk_name: Option<String> = None;

    if let Some((name, data)) = load_font_file("segoe", "C:\\Windows\\Fonts\\segoeui.ttf") {
        fonts
            .font_data
            .insert(name.clone(), FontData::from_owned(data).into());
        proportional.push(name);
    }

    for candidate in [
        "C:\\Windows\\Fonts\\msyh.ttc",
        "C:\\Windows\\Fonts\\msyhbd.ttc",
        "C:\\Windows\\Fonts\\simhei.ttf",
    ] {
        if let Some((name, data)) = load_font_file("cjk", candidate) {
            fonts
                .font_data
                .insert(name.clone(), FontData::from_owned(data).into());
            cjk_name = Some(candidate.to_owned());
            proportional.push(name.clone());
            monospace.push(name);
            break;
        }
    }

    if let Some((name, data)) = load_font_file("consolas", "C:\\Windows\\Fonts\\consola.ttf") {
        fonts
            .font_data
            .insert(name.clone(), FontData::from_owned(data).into());
        monospace.insert(0, name);
    }

    let default_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let default_mono = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();
    proportional.extend(default_prop);
    monospace.extend(default_mono);
    fonts
        .families
        .insert(FontFamily::Proportional, proportional);
    fonts.families.insert(FontFamily::Monospace, monospace);
    ctx.set_fonts(fonts);

    cjk_name.unwrap_or_else(|| "内置字体".to_owned())
}

fn load_font_file(key: &str, path: &str) -> Option<(String, Vec<u8>)> {
    if !Path::new(path).is_file() {
        return None;
    }
    let data = fs::read(path).ok()?;
    let name = format!("{key}-{}", path.rsplit('\\').next().unwrap_or("font"));
    Some((name, data))
}

pub fn apply_style(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(28.0, FontFamily::Proportional),
        );
        style
            .text_styles
            .insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(13.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(11.5, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(12.0, FontFamily::Monospace),
        );
        style.spacing.item_spacing = egui::vec2(8.0, 10.0);
        style.spacing.button_padding = egui::vec2(14.0, 8.0);
        style.spacing.interact_size = egui::vec2(40.0, 34.0);
        style.spacing.text_edit_width = 320.0;
        style.visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
    });

    ctx.set_visuals_of(Theme::Dark, visuals_for(Palette::dark()));
    ctx.set_visuals_of(Theme::Light, visuals_for(Palette::light()));
}

fn visuals_for(p: Palette) -> Visuals {
    let mut v = if p.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.dark_mode = p.dark;
    v.override_text_color = Some(p.text);
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(18);
    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow::NONE;
    v.menu_corner_radius = CornerRadius::same(12);
    v.faint_bg_color = p.hover;
    v.extreme_bg_color = p.input;
    v.text_edit_bg_color = Some(p.input);
    v.selection.bg_fill = p.selection;
    v.selection.stroke = Stroke::new(1.0, p.text);
    v.hyperlink_color = p.text;
    v.warn_fg_color = p.warning;
    v.error_fg_color = p.danger;
    v.slider_trailing_fill = true;

    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border_soft);
    v.widgets.noninteractive.bg_fill = p.surface;
    v.widgets.noninteractive.weak_bg_fill = p.surface;
    v.widgets.noninteractive.corner_radius = CornerRadius::same(10);

    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border_soft);
    v.widgets.inactive.bg_fill = p.input;
    v.widgets.inactive.weak_bg_fill = p.input;
    v.widgets.inactive.corner_radius = CornerRadius::same(10);

    v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.hovered.bg_fill = p.hover;
    v.widgets.hovered.weak_bg_fill = p.hover;
    v.widgets.hovered.corner_radius = CornerRadius::same(10);

    v.widgets.active.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.active.bg_fill = p.hover_strong;
    v.widgets.active.weak_bg_fill = p.hover_strong;
    v.widgets.active.corner_radius = CornerRadius::same(10);
    v
}
