use eframe::egui::{self, Align, Layout, RichText, Ui};

use crate::app::CloudPierApp;
use crate::platform;
use crate::server;
use crate::theme::Palette;
use crate::ui::components::{self, BadgeTone, ButtonKind};

pub fn show(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    components::page_scroll(ui, pal, "local_scroll", |ui| {
        header(ui, app, pal);
        ui.add_space(18.0);
        let snapshot = app.snapshot();
        ui.columns(2, |columns| {
            settings_card(&mut columns[0], app, pal, &snapshot);
            stats_card(&mut columns[1], pal, &snapshot);
        });
        ui.add_space(14.0);
        endpoints_card(ui, app, pal);
    });
}

fn header(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new("本地服务")
                    .size(26.0)
                    .strong()
                    .color(pal.text),
            );
            ui.add_space(3.0);
            ui.label(
                RichText::new("在回环地址上运行一个轻量、零依赖的 HTTP 服务。")
                    .size(12.5)
                    .color(pal.muted),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let running = app.server.is_running();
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
}

fn settings_card(
    ui: &mut Ui,
    app: &mut CloudPierApp,
    pal: &Palette,
    snapshot: &server::ServerSnapshot,
) {
    let running = snapshot.running;
    components::card(ui, pal, |ui| {
        components::section_title(ui, pal, "服务设置", Some("仅绑定 127.0.0.1"));
        ui.add_space(16.0);

        ui.label(RichText::new("监听端口").size(11.5).color(pal.muted));
        ui.add_space(6.0);
        let port_valid = server::validate_port_str(&app.port_input).is_ok();
        let show_error = !port_valid && !app.port_input.trim().is_empty();
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!running, |ui| {
                let response = components::text_input_width(
                    ui,
                    pal,
                    &mut app.port_input,
                    "8787",
                    show_error || app.local_error.is_some(),
                    160.0,
                );
                if response.changed() {
                    app.local_error = None;
                    if let Ok(port) = server::validate_port_str(&app.port_input) {
                        app.config.port = port;
                        app.touch_config();
                    }
                }
                if response.lost_focus() && !running {
                    if let Ok(port) = server::validate_port_str(&app.port_input) {
                        if !server::port_available(port) {
                            app.local_error =
                                Some(format!("端口 {port} 已被占用，请更换端口后重试。"));
                        } else {
                            app.local_error = None;
                        }
                    }
                }
            });
            components::badge(ui, pal, "1–65535", BadgeTone::Neutral);
        });
        ui.add_space(5.0);
        if let Some(error) = &app.local_error {
            ui.label(RichText::new(error).size(10.5).color(pal.danger));
        } else if running {
            ui.label(
                RichText::new("服务运行中，端口已锁定；停止后可修改。")
                    .size(10.5)
                    .color(pal.faint),
            );
        } else {
            ui.label(
                RichText::new("默认 8787。启动时会自动检测端口占用。")
                    .size(10.5)
                    .color(pal.faint),
            );
        }

        ui.add_space(14.0);
        components::divider(ui, pal);
        ui.add_space(12.0);
        ui.label(RichText::new("访问地址").size(11.5).color(pal.muted));
        ui.add_space(5.0);
        ui.horizontal(|ui| {
            egui::Frame::new()
                .fill(pal.input)
                .stroke(egui::Stroke::new(1.0, pal.border_soft))
                .corner_radius(egui::CornerRadius::same(10))
                .inner_margin(egui::Margin::symmetric(11, 8))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("http://127.0.0.1:{}", snapshot.port))
                            .size(11.5)
                            .color(pal.text)
                            .monospace(),
                    );
                });
            if components::button(ui, pal, "复制", ButtonKind::Ghost, running).clicked() {
                ui.ctx()
                    .copy_text(format!("http://127.0.0.1:{}", snapshot.port));
                app.notify("本地地址已复制", true);
            }
        });
        if let Some(error) = &snapshot.last_error {
            ui.add_space(8.0);
            components::banner(ui, pal, "监听异常", error, BadgeTone::Danger);
        }

        ui.add_space(18.0);
        ui.horizontal(|ui| {
            let can_start = !running && port_valid;
            if components::button(ui, pal, "启动服务", ButtonKind::Primary, can_start).clicked()
            {
                if let Err(e) = app.start_local() {
                    app.logger.error("本地服务", e.clone());
                    app.notify(e, false);
                }
            }
            if components::button(ui, pal, "停止服务", ButtonKind::Secondary, running).clicked()
            {
                if let Err(e) = app.stop_local() {
                    app.logger.error("本地服务", e.clone());
                    app.notify(e, false);
                }
            }
            if components::button(ui, pal, "打开页面", ButtonKind::Ghost, running).clicked() {
                let url = format!("http://127.0.0.1:{}", snapshot.port);
                if let Err(e) = platform::open_url(&url) {
                    app.notify(e, false);
                }
            }
        });
    });
}

fn stats_card(ui: &mut Ui, pal: &Palette, snapshot: &server::ServerSnapshot) {
    components::card(ui, pal, |ui| {
        ui.horizontal(|ui| {
            components::section_title(ui, pal, "实时状态", None);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                components::badge(
                    ui,
                    pal,
                    if snapshot.running { "LIVE" } else { "IDLE" },
                    if snapshot.running {
                        BadgeTone::Success
                    } else {
                        BadgeTone::Neutral
                    },
                );
            });
        });
        ui.add_space(16.0);
        let uptime_text = snapshot
            .uptime
            .map(platform::format_duration)
            .unwrap_or_else(|| "—".to_owned());
        ui.columns(2, |cols| {
            cols[0].vertical(|ui| {
                ui.label(
                    RichText::new(snapshot.requests.to_string())
                        .size(44.0)
                        .strong()
                        .color(pal.text),
                );
                ui.label(RichText::new("累计请求").size(10.5).color(pal.faint));
            });
            cols[1].with_layout(Layout::right_to_left(Align::Min), |ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(uptime_text)
                            .size(13.0)
                            .monospace()
                            .color(pal.muted),
                    );
                    ui.label(RichText::new("运行时长").size(9.5).color(pal.faint));
                });
            });
        });
        ui.add_space(16.0);
        components::divider(ui, pal);
        ui.add_space(11.0);

        let has_request = snapshot.last_request.is_some();
        let (method, path, time) = if let Some(last) = &snapshot.last_request {
            (last.method.clone(), last.path.clone(), last.time.clone())
        } else {
            ("—".to_owned(), "等待第一个请求".to_owned(), "—".to_owned())
        };
        ui.horizontal(|ui| {
            components::badge(
                ui,
                pal,
                &method,
                if has_request {
                    BadgeTone::Success
                } else {
                    BadgeTone::Neutral
                },
            );
            ui.label(RichText::new(path).size(11.5).monospace().color(pal.text));
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("最近请求").size(10.5).color(pal.faint));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(time).size(10.5).color(pal.muted).monospace());
            });
        });
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("监听地址").size(10.5).color(pal.faint));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("127.0.0.1")
                        .size(10.5)
                        .color(pal.muted)
                        .monospace(),
                );
            });
        });
        ui.label(
            RichText::new("客户端 IP 会在内嵌页面与 /api/status 中返回。")
                .size(10.0)
                .color(pal.faint),
        );
    });
}

fn endpoints_card(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    components::card(ui, pal, |ui| {
        ui.horizontal(|ui| {
            components::section_title(ui, pal, "服务端点", Some("内置页面，无外部资源"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if components::button(
                    ui,
                    pal,
                    "打开 API",
                    ButtonKind::Ghost,
                    app.server.is_running(),
                )
                .clicked()
                {
                    let url = format!("http://127.0.0.1:{}/api/status", app.config.port);
                    if let Err(e) = platform::open_url(&url) {
                        app.notify(e, false);
                    }
                }
            });
        });
        ui.add_space(12.0);
        endpoint_row(
            ui,
            pal,
            "GET /",
            "返回 CloudPier 深色品牌页，包含当前时间、客户端 IP 与请求计数。",
        );
        endpoint_row(
            ui,
            pal,
            "GET /api/status",
            "返回 JSON 格式的服务状态，适合接入监控或命令行检查。",
        );
        ui.add_space(6.0);
        components::banner(
            ui,
            pal,
            "关于访问范围",
            "服务只监听 127.0.0.1，不对局域网或公网直接开放；Cloudflare Tunnel 从本机回环地址取流量。",
            BadgeTone::Neutral,
        );
    });
}

fn endpoint_row(ui: &mut Ui, pal: &Palette, method: &str, description: &str) {
    ui.horizontal(|ui| {
        components::badge(ui, pal, method, BadgeTone::Neutral);
        ui.add(egui::Label::new(RichText::new(description).size(11.5).color(pal.muted)).truncate());
    });
    ui.add_space(7.0);
}
