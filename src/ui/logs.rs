use eframe::egui::{self, Align, Layout, RichText, ScrollArea, Stroke, Ui};

use crate::app::CloudPierApp;
use crate::logs::LogLevel;
use crate::theme::Palette;
use crate::ui::components::{self, BadgeTone, ButtonKind};

pub fn show(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    let width = ui.available_width();
    egui::Frame::new()
        .fill(pal.bg)
        .inner_margin(egui::Margin {
            left: 28,
            right: 28,
            top: 0,
            bottom: 18,
        })
        .show(ui, |ui| {
            ui.set_width((width - 56.0).max(300.0));
            ui.add_space(22.0);
            header(ui, app, pal);
            ui.add_space(14.0);
            toolbar(ui, app, pal);
            ui.add_space(12.0);
            logs_card(ui, app, pal);
        });
}

fn header(ui: &mut Ui, _app: &mut CloudPierApp, pal: &Palette) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("日志").size(26.0).strong().color(pal.text));
            ui.add_space(3.0);
            ui.label(
                RichText::new("应用操作记录与 Windows Application 日志中的 Cloudflared 事件。")
                    .size(12.5)
                    .color(pal.muted),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            components::badge(ui, pal, "wevtutil · Application", BadgeTone::Neutral);
        });
    });
}

fn toolbar(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    egui::Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(egui::CornerRadius::same(14))
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let mut auto = app.logs_auto_refresh;
                if components::toggle(ui, pal, &mut auto).changed() {
                    app.logs_auto_refresh = auto;
                }
                ui.label(RichText::new("自动刷新").size(11.5).color(pal.text));
                ui.label(RichText::new("每 2 秒").size(10.0).color(pal.faint));

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if components::button(
                        ui,
                        pal,
                        "刷新",
                        ButtonKind::Secondary,
                        !app.events_loading,
                    )
                    .clicked()
                    {
                        app.refresh_events_async(ui.ctx());
                    }
                    if components::button(ui, pal, "复制全部", ButtonKind::Ghost, true).clicked()
                    {
                        let text = app.combined_logs_text();
                        ui.ctx().copy_text(text);
                        app.notify("全部日志已复制", true);
                    }
                    if components::button(ui, pal, "清空", ButtonKind::Ghost, true).clicked() {
                        app.logger.clear();
                        app.notify("应用内日志已清空（不影响 Windows 事件日志）", true);
                    }
                    if app.events_loading {
                        ui.spinner();
                    }
                    if let Some(at) = &app.events.fetched_at {
                        ui.label(
                            RichText::new(format!("事件日志更新于 {at}"))
                                .size(9.5)
                                .color(pal.faint),
                        );
                    }
                });
            });
        });
}

fn logs_card(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    let height = (ui.available_height() - 4.0).max(300.0);
    let app_entries = app.logger.all();
    egui::Frame::new()
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(egui::CornerRadius::same(18))
        .inner_margin(egui::Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(height - 36.0);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("应用日志")
                        .size(12.0)
                        .strong()
                        .color(pal.text),
                );
                components::badge(
                    ui,
                    pal,
                    &format!("{} 条", app_entries.len()),
                    BadgeTone::Neutral,
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new("仅本次运行").size(9.5).color(pal.faint));
                });
            });
            ui.add_space(7.0);

            let inner_height = (height - 120.0).max(220.0);
            egui::Frame::new()
                .fill(pal.input)
                .stroke(Stroke::new(1.0, pal.border_soft))
                .corner_radius(egui::CornerRadius::same(12))
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ScrollArea::vertical()
                        .id_salt("app_logs_scroll")
                        .max_height(inner_height * 0.46)
                        .auto_shrink([false, false])
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if app_entries.is_empty() {
                                ui.label(
                                    RichText::new("暂无应用日志。")
                                        .monospace()
                                        .size(10.5)
                                        .color(pal.faint),
                                );
                            } else {
                                for entry in &app_entries {
                                    let color = match entry.level {
                                        LogLevel::Error => pal.danger,
                                        LogLevel::Warn => pal.warning,
                                        LogLevel::Success => pal.success,
                                        LogLevel::Info => pal.text,
                                    };
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(entry.line())
                                                .monospace()
                                                .size(10.5)
                                                .color(color),
                                        )
                                        .wrap(),
                                    );
                                }
                            }
                        });
                });

            ui.add_space(13.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Cloudflared 事件日志")
                        .size(12.0)
                        .strong()
                        .color(pal.text),
                );
                components::badge(ui, pal, "Windows Event Log", BadgeTone::Neutral);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if app.events_loading {
                        ui.spinner();
                    }
                });
            });
            ui.add_space(7.0);

            let events_height = (height - 130.0 - inner_height * 0.46).max(120.0);
            egui::Frame::new()
                .fill(pal.input)
                .stroke(Stroke::new(1.0, pal.border_soft))
                .corner_radius(egui::CornerRadius::same(12))
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Some(error) = &app.events.error {
                        ui.label(RichText::new(error).size(10.5).color(pal.danger));
                    } else {
                        ScrollArea::vertical()
                            .id_salt("cloudflared_events_scroll")
                            .max_height(events_height)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                if app.events.text.trim().is_empty() {
                                    ui.label(
                                        RichText::new("暂无 Cloudflared 事件日志。")
                                            .monospace()
                                            .size(10.5)
                                            .color(pal.faint),
                                    );
                                } else {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&app.events.text)
                                                .monospace()
                                                .size(10.5)
                                                .color(pal.muted),
                                        )
                                        .wrap(),
                                    );
                                }
                            });
                    }
                });
        });
}
