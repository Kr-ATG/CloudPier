use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, InnerResponse, Layout, Margin, Response, RichText,
    Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::theme::Palette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeTone {
    Neutral,
    Success,
    Warning,
    Danger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Danger,
    Ghost,
}

pub fn card<R>(ui: &mut Ui, pal: &Palette, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    egui::Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
}

pub fn page_scroll<R>(ui: &mut Ui, pal: &Palette, id: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let width = ui.available_width();
    egui::Frame::new()
        .fill(pal.bg)
        .inner_margin(Margin {
            left: 28,
            right: 28,
            top: 0,
            bottom: 20,
        })
        .show(ui, |ui| {
            ui.set_width((width - 56.0).max(300.0));
            egui::ScrollArea::vertical()
                .id_salt(id)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_space(22.0);
                    let result = add(ui);
                    ui.add_space(26.0);
                    result
                })
                .inner
        })
        .inner
}

pub fn section_title(ui: &mut Ui, pal: &Palette, title: &str, hint: Option<&str>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(14.5).strong().color(pal.text));
        if let Some(hint) = hint {
            ui.label(RichText::new(hint).size(11.5).color(pal.faint));
        }
    });
}

pub fn muted(ui: &mut Ui, pal: &Palette, text: impl Into<String>) -> Response {
    ui.label(RichText::new(text.into()).size(12.0).color(pal.muted))
}

pub fn divider(ui: &mut Ui, pal: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, pal.border_soft),
    );
}

pub fn badge(ui: &mut Ui, pal: &Palette, text: &str, tone: BadgeTone) -> Response {
    let (fg, bg_alpha, border_alpha) = match tone {
        BadgeTone::Neutral => (pal.muted, 20.0, 45.0),
        BadgeTone::Success => (pal.success, 20.0, 55.0),
        BadgeTone::Warning => (pal.warning, 20.0, 55.0),
        BadgeTone::Danger => (pal.danger, 20.0, 55.0),
    };
    badge_raw(
        ui,
        pal,
        text,
        fg,
        pal.alpha(fg, bg_alpha as u8),
        pal.alpha(fg, border_alpha as u8),
        None,
    )
}

pub fn status_badge(ui: &mut Ui, pal: &Palette, text: &str, tone: BadgeTone) -> Response {
    let (fg, bg_alpha, border_alpha) = match tone {
        BadgeTone::Neutral => (pal.muted, 16.0, 40.0),
        BadgeTone::Success => (pal.success, 18.0, 50.0),
        BadgeTone::Warning => (pal.warning, 18.0, 50.0),
        BadgeTone::Danger => (pal.danger, 18.0, 50.0),
    };
    badge_raw(
        ui,
        pal,
        text,
        fg,
        pal.alpha(fg, bg_alpha as u8),
        pal.alpha(fg, border_alpha as u8),
        Some(fg),
    )
}

fn badge_raw(
    ui: &mut Ui,
    pal: &Palette,
    text: &str,
    fg: Color32,
    bg: Color32,
    border: Color32,
    dot: Option<Color32>,
) -> Response {
    let font = FontId::proportional(11.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), fg);
    let dot_width = if dot.is_some() { 13.0 } else { 0.0 };
    let size = Vec2::new(galley.size().x + dot_width + 20.0, 24.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        bg,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    let mut x = rect.left() + 10.0;
    if let Some(color) = dot {
        ui.painter()
            .circle_filled(egui::pos2(x + 3.0, rect.center().y), 3.0, color);
        x += 11.0;
    }
    let text_y = rect.center().y - galley.size().y / 2.0;
    ui.painter().galley(egui::pos2(x, text_y), galley, fg);
    let _ = pal;
    response
}

pub fn button(
    ui: &mut Ui,
    pal: &Palette,
    label: &str,
    kind: ButtonKind,
    enabled: bool,
) -> Response {
    paint_button(ui, pal, label, kind, enabled, None)
}

pub fn button_full(
    ui: &mut Ui,
    pal: &Palette,
    label: &str,
    kind: ButtonKind,
    enabled: bool,
) -> Response {
    let width = ui.available_width();
    paint_button(ui, pal, label, kind, enabled, Some(width))
}

fn paint_button(
    ui: &mut Ui,
    pal: &Palette,
    label: &str,
    kind: ButtonKind,
    enabled: bool,
    width: Option<f32>,
) -> Response {
    let text_color = match kind {
        ButtonKind::Primary => pal.on_accent,
        ButtonKind::Secondary | ButtonKind::Ghost => pal.text,
        ButtonKind::Danger => pal.danger,
    };
    let font = FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), text_color);
    let desired_width = width.unwrap_or((galley.size().x + 36.0).max(88.0));
    let (rect, mut response) = ui.allocate_exact_size(
        Vec2::new(desired_width, 36.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );

    if ui.is_rect_visible(rect) {
        let hovered = enabled && response.hovered();
        let (bg, border, fg) = if !enabled {
            (
                pal.alpha(pal.hover, 170),
                pal.alpha(pal.border, 180),
                pal.muted,
            )
        } else {
            match kind {
                ButtonKind::Primary => (
                    if hovered {
                        if pal.dark {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(0x2B, 0x2C, 0x33)
                        }
                    } else {
                        pal.accent
                    },
                    Color32::TRANSPARENT,
                    pal.on_accent,
                ),
                ButtonKind::Secondary => (
                    if hovered { pal.hover } else { pal.input },
                    if hovered { pal.border } else { pal.border_soft },
                    pal.text,
                ),
                ButtonKind::Danger => (
                    if hovered {
                        pal.alpha(pal.danger, 28)
                    } else {
                        Color32::TRANSPARENT
                    },
                    pal.alpha(pal.danger, 90),
                    pal.danger,
                ),
                ButtonKind::Ghost => (
                    if hovered {
                        pal.hover
                    } else {
                        Color32::TRANSPARENT
                    },
                    Color32::TRANSPARENT,
                    pal.muted,
                ),
            }
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(11),
            bg,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        let text_pos = egui::pos2(
            rect.center().x - galley.size().x / 2.0,
            rect.center().y - galley.size().y / 2.0,
        );
        ui.painter().galley(text_pos, galley, fg);
    }

    if enabled {
        response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    response
}

pub fn choice_chip(ui: &mut Ui, pal: &Palette, label: &str, selected: bool) -> Response {
    let font = FontId::proportional(12.0);
    let fg = if selected { pal.on_accent } else { pal.muted };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
    let (rect, mut response) =
        ui.allocate_exact_size(Vec2::new(galley.size().x + 28.0, 31.0), Sense::click());
    let hovered = response.hovered();
    let bg = if selected {
        pal.accent
    } else if hovered {
        pal.hover
    } else {
        pal.input
    };
    let border = if selected {
        pal.accent
    } else if hovered {
        pal.border
    } else {
        pal.border_soft
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(9),
        bg,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    ui.painter().galley(
        egui::pos2(
            rect.center().x - galley.size().x / 2.0,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        fg,
    );
    response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    response
}

pub fn toggle(ui: &mut Ui, pal: &Palette, value: &mut bool) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(42.0, 24.0), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    let t = ui
        .ctx()
        .animate_bool_responsive(response.id.with("anim"), *value);
    let bg = if *value {
        pal.accent
    } else {
        pal.alpha(pal.muted, 38)
    };
    ui.painter().rect_filled(rect, CornerRadius::same(12), bg);
    let radius = 8.0;
    let travel = rect.width() - radius * 2.0 - 8.0;
    let center_x = rect.left() + 4.0 + radius + travel * t;
    let knob = if *value { pal.on_accent } else { pal.muted };
    ui.painter()
        .circle_filled(egui::pos2(center_x, rect.center().y), radius, knob);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn text_input(
    ui: &mut Ui,
    pal: &Palette,
    text: &mut String,
    hint: &str,
    is_error: bool,
) -> Response {
    text_input_width(ui, pal, text, hint, is_error, f32::INFINITY)
}

pub fn text_input_width(
    ui: &mut Ui,
    pal: &Palette,
    text: &mut String,
    hint: &str,
    is_error: bool,
    width: f32,
) -> Response {
    let border = if is_error { pal.danger } else { pal.border };
    let frame = egui::Frame::new()
        .fill(pal.input)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::symmetric(12, 9));
    ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(RichText::new(hint).size(12.5).color(pal.faint))
            .frame(frame)
            .font(FontId::proportional(13.0))
            .text_color(pal.text)
            .desired_width(width),
    )
}

pub fn password_input(
    ui: &mut Ui,
    pal: &Palette,
    text: &mut String,
    hint: &str,
    visible: bool,
) -> Response {
    let frame = egui::Frame::new()
        .fill(pal.input)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::symmetric(12, 9));
    ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(RichText::new(hint).size(12.5).color(pal.faint))
            .password(!visible)
            .frame(frame)
            .font(FontId::monospace(12.5))
            .text_color(pal.text)
            .desired_width(f32::INFINITY),
    )
}

pub fn brand_mark(ui: &mut Ui, pal: &Palette, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let radius = CornerRadius::same((size * 0.27).round() as u8);
    ui.painter().rect_filled(rect, radius, pal.accent);
    let ink = pal.on_accent;
    let c = rect.center();
    let w = size * 0.56;
    let h = size * 0.42;
    let cloud =
        egui::Rect::from_center_size(egui::pos2(c.x, c.y - size * 0.06), Vec2::new(w, h * 0.62));
    ui.painter()
        .rect_filled(cloud, CornerRadius::same((size * 0.09) as u8), ink);
    ui.painter().circle_filled(
        egui::pos2(cloud.left() + w * 0.26, cloud.top() + h * 0.05),
        size * 0.15,
        ink,
    );
    ui.painter().circle_filled(
        egui::pos2(cloud.left() + w * 0.56, cloud.top() - size * 0.03),
        size * 0.20,
        ink,
    );
    ui.painter().circle_filled(
        egui::pos2(cloud.right() - w * 0.16, cloud.top() + h * 0.15),
        size * 0.14,
        ink,
    );
    let line_color = pal.accent;
    ui.painter().line_segment(
        [
            egui::pos2(c.x - size * 0.18, c.y + size * 0.20),
            egui::pos2(c.x + size * 0.18, c.y + size * 0.20),
        ],
        Stroke::new(size * 0.055, line_color),
    );
    ui.painter().line_segment(
        [
            egui::pos2(c.x - size * 0.11, c.y + size * 0.28),
            egui::pos2(c.x - size * 0.11, c.y + size * 0.34),
        ],
        Stroke::new(size * 0.045, line_color),
    );
    ui.painter().line_segment(
        [
            egui::pos2(c.x + size * 0.11, c.y + size * 0.28),
            egui::pos2(c.x + size * 0.11, c.y + size * 0.34),
        ],
        Stroke::new(size * 0.045, line_color),
    );
}

pub fn badge_tone_for_state(state: &str) -> BadgeTone {
    match state {
        "运行中" | "已连接" | "已上线" => BadgeTone::Success,
        "未安装" | "未连接" | "已停止" => BadgeTone::Danger,
        "正在启动" | "正在停止" | "检测中" => BadgeTone::Warning,
        _ => BadgeTone::Neutral,
    }
}

pub fn label_value(ui: &mut Ui, pal: &Palette, label: &str, value: impl Into<String>, mono: bool) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.5).color(pal.muted));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let rich = if mono {
                RichText::new(value.into())
                    .size(11.5)
                    .monospace()
                    .color(pal.text)
            } else {
                RichText::new(value.into()).size(12.0).color(pal.text)
            };
            ui.label(rich);
        });
    });
}

pub fn banner(ui: &mut Ui, pal: &Palette, title: &str, body: &str, tone: BadgeTone) {
    let color = match tone {
        BadgeTone::Success => pal.success,
        BadgeTone::Warning => pal.warning,
        BadgeTone::Danger => pal.danger,
        BadgeTone::Neutral => pal.muted,
    };
    egui::Frame::new()
        .fill(pal.alpha(color, 14))
        .stroke(Stroke::new(1.0, pal.alpha(color, 65)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(14, 11))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.label(RichText::new("●").size(10.0).color(color));
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(12.0).strong().color(color));
                    if !body.is_empty() {
                        ui.add_space(2.0);
                        ui.label(RichText::new(body).size(11.0).color(pal.muted));
                    }
                });
            });
        });
}
