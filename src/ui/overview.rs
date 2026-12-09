use eframe::egui::{
    self, Align, Color32, CornerRadius, FontId, Layout, Margin, RichText, Stroke, Ui,
};

use crate::app::CloudPierApp;
use crate::config;
use crate::logs::LogLevel;
use crate::platform;
use crate::theme::Palette;
use crate::ui::components::{self, BadgeTone, ButtonKind};

pub fn show(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    components::page_scroll(ui, pal, "overview_scroll", |ui| {
        header(ui, app, pal);
        ui.add_space(18.0);
        hero(ui, app, pal);
        ui.add_space(14.0);
        status_cards(ui, app, pal);
        ui.add_space(14.0);
        recent_logs(ui, app, pal);
    });
}

fn header(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("概览").size(26.0).strong().color(pal.text));
            ui.add_space(3.0);
            ui.label(
                RichText::new("把本机服务送上你自己的域名，状态一目了然。")
                    .size(12.5)
                    .color(pal.muted),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if components::button(
                ui,
                pal,
                "刷新状态",
                ButtonKind::Ghost,
                !app.status_refreshing,
            )
            .clicked()
            {
                app.refresh_status_async(ui.ctx());
            }
            ui.label(
                RichText::new(chrono::Local::now().format("%Y-%m-%d").to_string())
                    .size(10.5)
                    .color(pal.faint),
            );
        });
    });
}

fn hero(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    let snapshot = app.snapshot();
    let connected = app.service_info.state.is_running();
    let busy = app.service_busy.clone();

    egui::Frame::new()
        .fill(if pal.dark {
            Color32::from_rgb(0x21, 0x22, 0x27)
        } else {
            pal.card
        })
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::same(24))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let bg_rect = ui.max_rect();
            let ring = pal.alpha(pal.text, 13);
            ui.painter().circle_stroke(
                egui::pos2(bg_rect.right() - 56.0, bg_rect.top() + 30.0),
                104.0,
                Stroke::new(1.0, ring),
            );
            ui.painter().circle_stroke(
                egui::pos2(bg_rect.right() + 18.0, bg_rect.top() - 24.0),
                150.0,
                Stroke::new(1.0, pal.alpha(pal.text, 8)),
            );

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("PUBLIC ENDPOINT")
                            .size(9.5)
                            .color(pal.faint),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("https://").size(24.0).color(pal.muted));
                        let edit = egui::TextEdit::singleline(&mut app.config.domain)
                            .font(FontId::proportional(24.0))
                            .text_color(pal.text)
                            .frame(
                                egui::Frame::new()
                                    .fill(pal.alpha(pal.input, 150))
                                    .stroke(Stroke::new(1.0, pal.border_soft))
                                    .corner_radius(CornerRadius::same(9))
                                    .inner_margin(Margin::symmetric(9, 4)),
                            )
                            .desired_width(250.0)
                            .hint_text("your-domain.com");
                        let response = ui.add(edit);
                        if response.changed() {
                            app.touch_config();
                        }
                        if response.lost_focus() {
                            let normalized = config::normalize_domain(&app.config.domain);
                            if normalized != app.config.domain {
                                app.config.domain = normalized;
                                app.touch_config();
                            }
                        }
                        if components::button(
                            ui,
                            pal,
                            "复制",
                            ButtonKind::Secondary,
                            true,
                        )
                        .clicked()
                        {
                            let url = app.config.public_url();
                            ui.ctx().copy_text(url);
                            app.notify("公网地址已复制", true);
                        }
                    });
                    ui.add_space(7.0);
                    ui.label(
                        RichText::new("域名用于展示与复制；请在 Cloudflare Tunnel 的 Public Hostname 中绑定同一域名。")
                            .size(11.0)
                            .color(pal.muted),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    components::status_badge(
                        ui,
                        pal,
                        if connected { "隧道已连接" } else { "隧道未连接" },
                        if connected {
                            BadgeTone::Success
                        } else {
                            BadgeTone::Danger
                        },
                    );
                });
            });

            ui.add_space(20.0);
            components::divider(ui, pal);
            ui.add_space(13.0);

            ui.horizontal(|ui| {
                if let Some(uptime) = snapshot.uptime {
                    ui.label(
                        RichText::new(format!("已运行 {}", platform::format_duration(uptime)))
                            .size(11.5)
                            .color(pal.muted),
                    );
                } else {
                    ui.label(RichText::new("本地服务尚未启动").size(11.5).color(pal.muted));
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if components::button(
                        ui,
                        pal,
                        "停止全部",
                        ButtonKind::Secondary,
                        busy.is_none(),
                    )
                    .clicked()
                    {
                        app.stop_all(ui.ctx());
                    }
                    if components::button(
                        ui,
                        pal,
                        "启动全部",
                        ButtonKind::Primary,
                        busy.is_none(),
                    )
                    .clicked()
                    {
                        app.start_all(ui.ctx());
                    }
                });
            });
        });
}

fn status_cards(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    let snapshot = app.snapshot();
    ui.columns(2, |columns| {
        local_card(&mut columns[0], app, pal, &snapshot);
        tunnel_card(&mut columns[1], app, pal);
    });
}

fn local_card(
    ui: &mut Ui,
    app: &mut CloudPierApp,
    pal: &Palette,
    snapshot: &crate::server::ServerSnapshot,
) {
    let running = snapshot.running;
    components::card(ui, pal, |ui| {
        ui.horizontal(|ui| {
            components::section_title(ui, pal, "本地服务", None);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                components::status_badge(
                    ui,
                    pal,
                    if running { "运行中" } else { "已停止" },
                    if running {
                        BadgeTone::Success
                    } else {
                        BadgeTone::Danger
                    },
                );
            });
        });
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(snapshot.port.to_string())
                    .size(34.0)
                    .strong()
                    .color(pal.text),
            );
            ui.add_space(3.0);
            ui.vertical(|ui| {
                ui.add_space(5.0);
                ui.label(RichText::new("PORT").size(9.5).color(pal.faint));
                ui.label(
                    RichText::new(format!("http://127.0.0.1:{}", snapshot.port))
                        .size(10.5)
                        .color(pal.muted),
                );
            });
        });
        ui.add_space(14.0);
        components::divider(ui, pal);
        ui.add_space(10.0);
        components::label_value(ui, pal, "请求计数", snapshot.requests.to_string(), true);
        let last = snapshot
            .last_request
            .as_ref()
            .map(|r| format!("{} {} · {}", r.method, r.path, r.time))
            .unwrap_or_else(|| "暂无请求".to_owned());
        components::label_value(ui, pal, "最近请求", last, false);
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if components::button(ui, pal, "打开页面", ButtonKind::Secondary, running).clicked()
            {
                let url = format!("http://127.0.0.1:{}", snapshot.port);
                if let Err(e) = platform::open_url(&url) {
                    app.notify(e, false);
                }
            }
            if components::button(ui, pal, "管理本地服务", ButtonKind::Ghost, true).clicked()
            {
                app.view = crate::app::View::Local;
            }
        });
    });
}

fn tunnel_card(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    let status = app.service_status_label();
    let tone = components::badge_tone_for_state(&status);
    let start_type = app.service_info.start_type.clone();
    let protocol = app.service_info.protocol_http2;
    let version = app
        .cloudflared
        .version
        .as_deref()
        .map(short_version)
        .unwrap_or_else(|| "未检测到".to_owned());

    components::card(ui, pal, |ui| {
        ui.horizontal(|ui| {
            components::section_title(ui, pal, "Cloudflare Tunnel", None);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                components::status_badge(ui, pal, &status, tone);
            });
        });
        ui.add_space(18.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(if app.service_info.state.is_running() {
                    "已连接"
                } else {
                    "待连接"
                })
                .size(30.0)
                .strong()
                .color(pal.text),
            );
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.add_space(4.0);
                ui.label(RichText::new("TUNNEL").size(9.5).color(pal.faint));
                ui.label(
                    RichText::new(if protocol {
                        "http2 已生效"
                    } else {
                        "http2 未启用"
                    })
                    .size(10.5)
                    .color(if protocol { pal.success } else { pal.warning }),
                );
            });
        });
        ui.add_space(14.0);
        components::divider(ui, pal);
        ui.add_space(10.0);
        components::label_value(ui, pal, "启动类型", start_type, false);
        components::label_value(ui, pal, "协议", "http2（只读）".to_owned(), false);
        components::label_value(ui, pal, "cloudflared", version, true);
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if components::button(ui, pal, "管理隧道", ButtonKind::Secondary, true).clicked() {
                app.view = crate::app::View::Tunnel;
            }
            if let Some(busy) = &app.service_busy {
                ui.label(RichText::new(busy).size(10.5).color(pal.faint));
            }
        });
    });
}

fn recent_logs(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    components::card(ui, pal, |ui| {
        ui.horizontal(|ui| {
            components::section_title(ui, pal, "最近日志", Some("最近 5 条"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if components::button(ui, pal, "查看全部", ButtonKind::Ghost, true).clicked() {
                    app.view = crate::app::View::Logs;
                }
            });
        });
        ui.add_space(9.0);
        let entries = app.logger.recent(5);
        if entries.is_empty() {
            components::muted(ui, pal, "暂无日志。");
            return;
        }
        for entry in entries {
            let color = match entry.level {
                LogLevel::Error => pal.danger,
                LogLevel::Warn => pal.warning,
                LogLevel::Success => pal.success,
                LogLevel::Info => pal.muted,
            };
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(&entry.time)
                        .monospace()
                        .size(10.0)
                        .color(pal.faint),
                );
                ui.label(
                    RichText::new(entry.level.tag())
                        .monospace()
                        .size(9.5)
                        .color(color),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("[{}] {}", entry.scope, entry.message))
                            .size(11.0)
                            .color(pal.muted),
                    )
                    .truncate(),
                );
            });
            ui.add_space(2.0);
        }
    });
}

fn short_version(version: &str) -> String {
    let mut parts = version.split_whitespace();
    let first = parts.next().unwrap_or(version);
    let second = parts.next().unwrap_or("");
    let third = parts.next().unwrap_or("");
    if first.eq_ignore_ascii_case("cloudflared") && second.eq_ignore_ascii_case("version") {
        format!("v{third}")
    } else {
        format!("{first} {second}").trim().to_owned()
    }
}
