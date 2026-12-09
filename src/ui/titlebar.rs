use eframe::egui::{
    self, Align, CursorIcon, Id, Layout, Rect, Response, RichText, Sense, Stroke, Ui, UiBuilder,
    Vec2,
};

use crate::app::CloudPierApp;
use crate::theme::Palette;
use crate::ui::components;

pub fn show(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 48.0), Sense::hover());

    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(18.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );

    child.label(
        RichText::new("CloudPier")
            .size(12.0)
            .strong()
            .color(pal.muted),
    );
    child.label(RichText::new("/").size(11.0).color(pal.faint));
    child.label(
        RichText::new(format!("{}  ·  {}", app.view.label(), app.view.caption()))
            .size(11.5)
            .color(pal.faint),
    );

    child.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if window_button(ui, pal, WindowGlyph::Close, false).clicked() {
            app.request_close(ui.ctx());
        }
        if window_button(ui, pal, WindowGlyph::Maximize, is_maximized(ui)).clicked() {
            let next = !is_maximized(ui);
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Maximized(next));
        }
        if window_button(ui, pal, WindowGlyph::Minimize, false).clicked() {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }

        ui.add_space(8.0);
        if app.is_admin {
            components::badge(ui, pal, "管理员", components::BadgeTone::Neutral);
        } else if components::choice_chip(ui, pal, "以管理员运行", false).clicked() {
            app.request_elevation(ui.ctx());
        }
    });

    let drag_rect = Rect::from_min_max(rect.min, egui::pos2(rect.right() - 235.0, rect.bottom()));
    let drag = ui.interact(
        drag_rect,
        Id::unique("titlebar_drag"),
        Sense::click_and_drag(),
    );
    if drag.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if drag.double_clicked() {
        let next = !is_maximized(ui);
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Maximized(next));
    }

    ui.painter().line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        Stroke::new(1.0, pal.border_soft),
    );
}

fn is_maximized(ui: &Ui) -> bool {
    ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false))
}

#[derive(Clone, Copy)]
enum WindowGlyph {
    Minimize,
    Maximize,
    Close,
}

fn window_button(ui: &mut Ui, pal: &Palette, glyph: WindowGlyph, maximized: bool) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(40.0, 30.0), Sense::click());
    let hovered = response.hovered();
    let is_close = matches!(glyph, WindowGlyph::Close);
    let bg = if hovered {
        if is_close {
            pal.alpha(pal.danger, 34)
        } else {
            pal.hover
        }
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(8), bg);

    let color = if hovered && is_close {
        pal.danger
    } else {
        pal.muted
    };
    let stroke = Stroke::new(1.2, color);
    let c = rect.center();
    match glyph {
        WindowGlyph::Minimize => {
            ui.painter().line_segment(
                [
                    egui::pos2(c.x - 5.0, c.y + 0.5),
                    egui::pos2(c.x + 5.0, c.y + 0.5),
                ],
                stroke,
            );
        }
        WindowGlyph::Maximize => {
            if maximized {
                let a = Rect::from_center_size(egui::pos2(c.x - 2.0, c.y - 2.0), Vec2::splat(7.0));
                let b = Rect::from_center_size(egui::pos2(c.x + 2.0, c.y + 2.0), Vec2::splat(7.0));
                ui.painter()
                    .rect_stroke(a, 1.0, stroke, egui::StrokeKind::Middle);
                ui.painter()
                    .rect_stroke(b, 1.0, stroke, egui::StrokeKind::Middle);
            } else {
                let r = Rect::from_center_size(c, Vec2::splat(9.0));
                ui.painter()
                    .rect_stroke(r, 1.0, stroke, egui::StrokeKind::Middle);
            }
        }
        WindowGlyph::Close => {
            ui.painter().line_segment(
                [
                    egui::pos2(c.x - 4.5, c.y - 4.5),
                    egui::pos2(c.x + 4.5, c.y + 4.5),
                ],
                stroke,
            );
            ui.painter().line_segment(
                [
                    egui::pos2(c.x + 4.5, c.y - 4.5),
                    egui::pos2(c.x - 4.5, c.y + 4.5),
                ],
                stroke,
            );
        }
    }

    if maximized {
        response = response.on_hover_cursor(CursorIcon::PointingHand);
    } else {
        response = response.on_hover_cursor(CursorIcon::PointingHand);
    }
    response
}
