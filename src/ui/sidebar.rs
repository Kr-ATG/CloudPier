use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke,
    StrokeKind, Ui, UiBuilder, Vec2,
};

use crate::app::{CloudPierApp, View};
use crate::theme::Palette;
use crate::ui::components;

pub fn show(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    let panel_rect = ui.max_rect();

    ui.add_space(20.0);
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        components::brand_mark(ui, pal, 34.0);
        ui.add_space(2.0);
        ui.vertical(|ui| {
            ui.add_space(1.0);
            ui.label(
                RichText::new("CloudPier 云渡")
                    .size(14.5)
                    .strong()
                    .color(pal.text),
            );
            ui.label(
                RichText::new("NATIVE TUNNEL CONSOLE")
                    .size(8.5)
                    .color(pal.faint),
            );
        });
    });

    ui.add_space(28.0);
    ui.horizontal(|ui| {
        ui.add_space(18.0);
        ui.label(RichText::new("工作台").size(10.0).color(pal.faint));
    });
    ui.add_space(7.0);

    for view in View::all() {
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            if nav_item(ui, pal, view, app.view == view).clicked() {
                app.view = view;
            }
        });
    }

    let footer_rect = Rect::from_min_max(
        egui::pos2(panel_rect.left() + 14.0, panel_rect.bottom() - 112.0),
        egui::pos2(panel_rect.right() - 14.0, panel_rect.bottom() - 16.0),
    );
    let mut footer = ui.new_child(
        UiBuilder::new()
            .max_rect(footer_rect)
            .layout(Layout::top_down(Align::Min)),
    );

    let state_text = app.service_status_label();
    let tone = components::badge_tone_for_state(&state_text);
    egui::Frame::new()
        .fill(pal.surface)
        .stroke(Stroke::new(1.0, pal.border_soft))
        .corner_radius(CornerRadius::same(13))
        .inner_margin(egui::Margin::symmetric(13, 11))
        .show(&mut footer, |ui| {
            ui.set_width(footer_rect.width() - 26.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Cloudflare")
                        .size(11.5)
                        .strong()
                        .color(pal.text),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    components::status_badge(ui, pal, &state_text, tone);
                });
            });
            ui.add_space(7.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                        .size(10.0)
                        .color(pal.faint),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new("单文件 · 原生").size(9.5).color(pal.faint));
                });
            });
        });
}

fn nav_item(ui: &mut Ui, pal: &Palette, view: View, selected: bool) -> egui::Response {
    let width = ui.available_width().max(120.0);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 40.0), Sense::click());
    let hovered = response.hovered();
    let bg = if selected {
        pal.alpha(pal.accent, 12)
    } else if hovered {
        pal.hover
    } else {
        Color32::TRANSPARENT
    };
    let border = if selected {
        pal.alpha(pal.accent, 30)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(11),
        bg,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );

    let fg = if selected {
        pal.text
    } else if hovered {
        pal.text
    } else {
        pal.muted
    };
    if selected {
        ui.painter().line_segment(
            [
                egui::pos2(rect.left() + 4.0, rect.center().y - 7.0),
                egui::pos2(rect.left() + 4.0, rect.center().y + 7.0),
            ],
            Stroke::new(2.0, pal.accent),
        );
    }

    let icon_rect = Rect::from_center_size(
        egui::pos2(rect.left() + 24.0, rect.center().y),
        Vec2::splat(18.0),
    );
    draw_nav_icon(ui.painter(), icon_rect, view, fg);

    ui.painter().text(
        egui::pos2(rect.left() + 44.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        view.label(),
        FontId::proportional(13.0),
        fg,
    );

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn draw_nav_icon(painter: &egui::Painter, rect: Rect, view: View, color: Color32) {
    let stroke = Stroke::new(1.25, color);
    let c = rect.center();
    match view {
        View::Overview => {
            let s = 6.0;
            let gap = 3.0;
            let positions = [
                egui::pos2(c.x - s / 2.0 - gap / 2.0, c.y - s / 2.0 - gap / 2.0),
                egui::pos2(c.x + s / 2.0 + gap / 2.0, c.y - s / 2.0 - gap / 2.0),
                egui::pos2(c.x - s / 2.0 - gap / 2.0, c.y + s / 2.0 + gap / 2.0),
                egui::pos2(c.x + s / 2.0 + gap / 2.0, c.y + s / 2.0 + gap / 2.0),
            ];
            for p in positions {
                painter.rect_stroke(
                    Rect::from_center_size(p, Vec2::splat(s)),
                    CornerRadius::same(2),
                    stroke,
                    StrokeKind::Middle,
                );
            }
        }
        View::Local => {
            let r = Rect::from_center_size(c, Vec2::new(16.0, 14.0));
            painter.rect_stroke(r, CornerRadius::same(3), stroke, StrokeKind::Middle);
            painter.line_segment(
                [
                    egui::pos2(r.left() + 3.0, r.top() + 4.0),
                    egui::pos2(r.right() - 3.0, r.top() + 4.0),
                ],
                Stroke::new(1.0, color),
            );
            painter.circle_filled(egui::pos2(r.left() + 4.0, r.top() + 7.5), 1.1, color);
            painter.circle_filled(egui::pos2(r.left() + 7.6, r.top() + 7.5), 1.1, color);
        }
        View::Tunnel => {
            let left = egui::pos2(c.x - 7.0, c.y + 3.0);
            let right = egui::pos2(c.x + 7.0, c.y + 3.0);
            painter.circle_stroke(egui::pos2(c.x - 4.2, c.y), 4.1, stroke);
            painter.circle_stroke(egui::pos2(c.x + 2.2, c.y - 1.2), 5.2, stroke);
            painter.line_segment([left, right], stroke);
            painter.line_segment(
                [
                    egui::pos2(c.x - 5.0, c.y + 6.5),
                    egui::pos2(c.x + 5.0, c.y + 6.5),
                ],
                Stroke::new(1.0, pal_line_color(color)),
            );
        }
        View::Logs => {
            for (idx, width) in [13.0, 10.0, 13.0].iter().enumerate() {
                let y = c.y - 5.0 + idx as f32 * 5.0;
                painter.circle_filled(egui::pos2(c.x - 7.0, y), 1.1, color);
                painter.line_segment(
                    [egui::pos2(c.x - 3.0, y), egui::pos2(c.x - 3.0 + width, y)],
                    Stroke::new(1.15, color),
                );
            }
        }
        View::Settings => {
            painter.circle_stroke(c, 5.0, stroke);
            painter.circle_stroke(c, 1.6, stroke);
            for i in 0..8 {
                let angle = i as f32 * std::f32::consts::TAU / 8.0;
                let dir = Vec2::angled(angle);
                painter.line_segment([c + dir * 6.5, c + dir * 8.2], stroke);
            }
        }
    }
}

fn pal_line_color(color: Color32) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 140)
}

#[allow(dead_code)]
fn line_at(painter: &egui::Painter, a: Pos2, b: Pos2, color: Color32) {
    painter.line_segment([a, b], Stroke::new(1.0, color));
}
