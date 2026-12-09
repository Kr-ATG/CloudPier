use eframe::egui::{self, Align, Layout, RichText, Ui};

use crate::app::{CloudPierApp, TunnelAction};
use crate::cloudflare;
use crate::config;
use crate::theme::Palette;
use crate::ui::components::{self, BadgeTone, ButtonKind};

pub fn show(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    components::page_scroll(ui, pal, "tunnel_scroll", |ui| {
        header(ui, app, pal);
        ui.add_space(16.0);
        if !app.is_admin {
            components::banner(
                ui,
                pal,
                "当前为标准用户权限",
                "安装、启动、停止或卸载 Cloudflared 服务需要管理员权限。可点击右上角“以管理员运行”重启程序。",
                BadgeTone::Warning,
            );
            ui.add_space(12.0);
        }
        status_card(ui, app, pal);
        if let Some(operation) = &app.last_operation {
            ui.add_space(12.0);
            components::banner(
                ui,
                pal,
                &format!("{} · {}", operation.title, operation.time),
                &operation.message,
                if operation.ok {
                    BadgeTone::Success
                } else {
                    BadgeTone::Danger
                },
            );
        }
        if let Some(busy) = &app.service_busy {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    RichText::new(format!("正在执行：{busy}…"))
                        .size(11.5)
                        .color(pal.muted),
                );
            });
        }
        ui.add_space(14.0);
        ui.columns(2, |columns| {
            config_card(&mut columns[0], app, pal);
            service_card(&mut columns[1], app, pal);
        });
        ui.add_space(14.0);
        mapping_section(ui, app, pal);
    });
}

fn header(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("隧道").size(26.0).strong().color(pal.text));
            ui.add_space(3.0);
            ui.label(
                RichText::new("管理 Cloudflared Windows 服务，把流量安全地送到本地端口。")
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
            ui.label(RichText::new("协议固定 http2").size(10.0).color(pal.faint));
        });
    });
}

fn status_card(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    let status = app.service_status_label();
    let tone = components::badge_tone_for_state(&status);
    let state = app.service_info.state.clone();
    let start_type = app.service_info.start_type.clone();
    let protocol = app.service_info.protocol_http2;
    let version = app
        .cloudflared
        .version
        .clone()
        .unwrap_or_else(|| "未检测到 cloudflared".to_owned());

    components::card(ui, pal, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("CLOUDFLARE TUNNEL")
                        .size(9.5)
                        .color(pal.faint),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(state.label())
                            .size(30.0)
                            .strong()
                            .color(pal.text),
                    );
                    ui.add_space(4.0);
                    components::status_badge(ui, pal, &status, tone);
                });
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("Cloudflared Windows Service · {version}"))
                            .size(11.0)
                            .color(pal.muted),
                    )
                    .truncate(),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                components::badge(
                    ui,
                    pal,
                    if app.is_admin { "ADMIN" } else { "STANDARD" },
                    if app.is_admin {
                        BadgeTone::Success
                    } else {
                        BadgeTone::Warning
                    },
                );
            });
        });
        ui.add_space(18.0);
        components::divider(ui, pal);
        ui.add_space(13.0);
        ui.columns(3, |cols| {
            metric(&mut cols[0], pal, "启动类型", &start_type);
            metric(
                &mut cols[1],
                pal,
                "传输协议",
                if protocol {
                    "http2 · 已生效"
                } else {
                    "http2 · 未启用"
                },
            );
            metric(
                &mut cols[2],
                pal,
                "服务名称",
                if app.service_info.installed {
                    "Cloudflared"
                } else {
                    "未安装"
                },
            );
        });
        if let Some(error) = &app.status_error {
            ui.add_space(13.0);
            components::banner(ui, pal, "状态读取异常", error, BadgeTone::Danger);
        }
    });
}

fn metric(ui: &mut Ui, pal: &Palette, label: &str, value: &str) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(10.0).color(pal.faint));
        ui.add_space(5.0);
        ui.add(egui::Label::new(RichText::new(value).size(12.5).color(pal.text)).truncate());
    });
}

fn config_card(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    components::card(ui, pal, |ui| {
        components::section_title(ui, pal, "连接配置", Some("Token 使用 Windows DPAPI 加密"));
        ui.add_space(16.0);

        ui.label(RichText::new("域名").size(11.5).color(pal.muted));
        ui.add_space(5.0);
        let domain_changed =
            components::text_input(ui, pal, &mut app.config.domain, "kratg.lol", false);
        if domain_changed.changed() {
            app.touch_config();
        }
        if domain_changed.lost_focus() {
            let normalized = config::normalize_domain(&app.config.domain);
            if normalized != app.config.domain {
                app.config.domain = normalized;
                app.touch_config();
            }
        }
        ui.add_space(5.0);
        ui.label(
            RichText::new(
                "仅用于公网地址展示；Cloudflare 侧需要在 Public Hostname 中绑定同一域名。",
            )
            .size(10.0)
            .color(pal.faint),
        );

        ui.add_space(15.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Tunnel Token").size(11.5).color(pal.muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if components::button(
                    ui,
                    pal,
                    if app.show_token { "隐藏" } else { "显示" },
                    ButtonKind::Ghost,
                    true,
                )
                .clicked()
                {
                    app.show_token = !app.show_token;
                }
            });
        });
        ui.add_space(5.0);
        let token_response = components::password_input(
            ui,
            pal,
            &mut app.config.token,
            "粘贴 Tunnel Token",
            app.show_token,
        );
        if token_response.changed() {
            app.touch_config();
        }
        ui.add_space(5.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("从 Cloudflare Zero Trust → Networks → Tunnels 复制。")
                    .size(10.0)
                    .color(pal.faint),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("已配置 {}", app.config.masked_token()))
                        .size(10.0)
                        .color(pal.faint),
                );
            });
        });

        ui.add_space(15.0);
        components::divider(ui, pal);
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("传输协议").size(11.5).color(pal.muted));
            components::badge(ui, pal, "http2（只读）", BadgeTone::Neutral);
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new("固定使用 http2：国内网络下 UDP/QUIC 容易被限速或阻断。")
                .size(10.0)
                .color(pal.faint),
        );

        ui.add_space(15.0);
        components::divider(ui, pal);
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("本地代理").size(11.5).color(pal.muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if components::toggle(ui, pal, &mut app.config.proxy_enabled).changed() {
                    app.touch_config();
                }
            });
        });
        if app.config.proxy_enabled {
            ui.add_space(7.0);
            let proxy_response = components::text_input(
                ui,
                pal,
                &mut app.config.proxy_url,
                "http://127.0.0.1:7890",
                false,
            );
            if proxy_response.changed() {
                app.touch_config();
            }
            ui.add_space(5.0);
            ui.label(
                RichText::new(
                    "安装/更新服务时写入服务注册表 Environment 的 HTTP_PROXY 与 HTTPS_PROXY。",
                )
                .size(10.0)
                .color(pal.faint),
            );
        } else {
            ui.add_space(5.0);
            ui.label(
                RichText::new("关闭时使用直连；开启后可让 cloudflared 走本机代理。")
                    .size(10.0)
                    .color(pal.faint),
            );
        }
    });
}

fn service_card(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    let found = app.cloudflared.found();
    let busy = app.service_busy.is_some();
    let installed = app.service_info.installed;
    let image_path = app.service_info.image_path.clone();
    let path_label = app.cloudflared.path_label();
    let version_label = app.cloudflared.version_label();

    components::card(ui, pal, |ui| {
        components::section_title(ui, pal, "服务操作", Some("cloudflared service"));
        ui.add_space(14.0);

        if found {
            ui.horizontal(|ui| {
                components::status_badge(ui, pal, "已检测到", BadgeTone::Success);
                ui.add(
                    egui::Label::new(
                        RichText::new(path_label.clone())
                            .size(10.0)
                            .monospace()
                            .color(pal.muted),
                    )
                    .truncate(),
                )
                .on_hover_text(path_label.clone());
            });
            ui.add_space(4.0);
            ui.add(
                egui::Label::new(RichText::new(version_label).size(10.0).color(pal.faint))
                    .truncate(),
            );
        } else {
            ui.add_space(3.0);
            components::banner(
                ui,
                pal,
                "未检测到 cloudflared",
                "请将 cloudflared.exe 放到 C:\\Program Files\\cloudflared\\cloudflared.exe，或加入 PATH 后重启应用。",
                BadgeTone::Warning,
            );
            ui.add_space(8.0);
            if components::button(
                ui,
                pal,
                "打开 cloudflared 下载页",
                ButtonKind::Secondary,
                true,
            )
            .clicked()
            {
                app.open_download_page();
            }
        }

        if installed && !app.service_info.protocol_http2 {
            ui.add_space(10.0);
            components::banner(
                ui,
                pal,
                "http2 尚未写入服务命令",
                "点击“安装/更新服务”会将 --protocol http2 注入 ImagePath。",
                BadgeTone::Warning,
            );
        }
        if let Some(path) = &image_path {
            ui.add_space(8.0);
            ui.add(
                egui::Label::new(
                    RichText::new(format!("ImagePath: {path}"))
                        .size(9.5)
                        .monospace()
                        .color(pal.faint),
                )
                .truncate(),
            )
            .on_hover_text(path);
        }

        ui.add_space(15.0);
        if components::button_full(ui, pal, "安装/更新服务", ButtonKind::Primary, !busy).clicked()
        {
            app.run_tunnel_action(ui.ctx(), TunnelAction::Install);
        }
        ui.add_space(7.0);
        ui.horizontal(|ui| {
            if components::button(ui, pal, "启动", ButtonKind::Secondary, !busy).clicked() {
                app.run_tunnel_action(ui.ctx(), TunnelAction::Start);
            }
            if components::button(ui, pal, "停止", ButtonKind::Secondary, !busy).clicked() {
                app.run_tunnel_action(ui.ctx(), TunnelAction::Stop);
            }
            if components::button(ui, pal, "重启", ButtonKind::Secondary, !busy).clicked() {
                app.run_tunnel_action(ui.ctx(), TunnelAction::Restart);
            }
        });
        ui.add_space(10.0);
        if app.confirm_uninstall {
            components::banner(
                ui,
                pal,
                "确认卸载 Cloudflared 服务？",
                "服务将从 Windows 中删除，之后可重新安装。",
                BadgeTone::Danger,
            );
            ui.add_space(7.0);
            ui.horizontal(|ui| {
                if components::button(ui, pal, "确认卸载", ButtonKind::Danger, !busy).clicked()
                {
                    app.confirm_uninstall = false;
                    app.run_tunnel_action(ui.ctx(), TunnelAction::Uninstall);
                }
                if components::button(ui, pal, "取消", ButtonKind::Ghost, true).clicked() {
                    app.confirm_uninstall = false;
                }
            });
        } else if components::button(ui, pal, "卸载服务", ButtonKind::Danger, !busy).clicked() {
            app.confirm_uninstall = true;
        }

        ui.add_space(14.0);
        components::divider(ui, pal);
        ui.add_space(9.0);
        ui.label(
            RichText::new("操作结果会显示在页面上方，并记录到应用日志。")
                .size(10.0)
                .color(pal.faint),
        );
    });
}

fn mapping_section(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    let busy = app.mapping_is_busy();
    let token_missing = app.config.api_token.trim().is_empty();
    let entries = app.mapping_entries.clone();
    let domain = app.config.domain();
    let preview = cloudflare::build_hostname(&app.mapping_prefix, &domain)
        .map(|hostname| format!("https://{hostname}"))
        .unwrap_or_else(|e| e.message);
    let masked_api_token = app.config.masked_api_token();
    let success_url = app.mapping_success_url.clone();
    let mapping_error = app.mapping_error.clone();
    let mapping_notice = app.mapping_notice.clone();
    let last_loaded = app.mapping_last_loaded.clone();
    let confirm_delete = app.mapping_confirm_delete.clone();
    let mapping_busy = app.mapping_busy.clone();

    components::card(ui, pal, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("子域名映射")
                        .size(15.0)
                        .strong()
                        .color(pal.text),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new("通过 Cloudflare API 自动维护 Tunnel ingress 与 DNS CNAME。")
                        .size(10.5)
                        .color(pal.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                components::badge(ui, pal, "Cloudflare API v4", BadgeTone::Neutral);
            });
        });

        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Cloudflare API Token")
                    .size(11.5)
                    .color(pal.muted),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if components::button(
                    ui,
                    pal,
                    if app.show_api_token {
                        "隐藏"
                    } else {
                        "显示"
                    },
                    ButtonKind::Ghost,
                    true,
                )
                .clicked()
                {
                    app.show_api_token = !app.show_api_token;
                }
                if !masked_api_token.is_empty() && masked_api_token != "未设置" {
                    ui.label(
                        RichText::new(format!("已配置 {masked_api_token}"))
                            .size(9.5)
                            .color(pal.faint),
                    );
                }
            });
        });
        ui.add_space(5.0);
        let token_response = components::password_input(
            ui,
            pal,
            &mut app.config.api_token,
            "粘贴 Cloudflare API Token",
            app.show_api_token,
        );
        if token_response.changed() {
            app.on_api_token_changed();
        }
        ui.add_space(5.0);
        ui.label(
            RichText::new(
                "Cloudflare API Token，用于自动创建 DNS 与 Tunnel 路由。使用 Windows DPAPI 加密保存，不写入日志，不放入 URL。",
            )
            .size(10.0)
            .color(pal.faint),
        );

        ui.add_space(16.0);
        components::divider(ui, pal);
        ui.add_space(12.0);
        let count_hint = if (!app.mapping_loaded || mapping_error.is_some()) && entries.is_empty() {
            "未读取".to_owned()
        } else {
            format!("{} 条", entries.len())
        };
        ui.horizontal(|ui| {
            components::section_title(ui, pal, "当前映射", Some(count_hint.as_str()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if components::button(ui, pal, "刷新映射", ButtonKind::Secondary, !busy).clicked()
                {
                    app.save_config_now();
                    app.refresh_mappings_async(ui.ctx());
                }
                if let Some(at) = &last_loaded {
                    ui.label(
                        RichText::new(format!("最近读取 {at}"))
                            .size(9.5)
                            .color(pal.faint),
                    );
                }
            });
        });
        ui.add_space(8.0);

        if token_missing {
            components::banner(
                ui,
                pal,
                "尚未配置 API Token",
                "填写 Token 并保存后，点击“刷新映射”即可读取当前 Tunnel 路由。",
                BadgeTone::Neutral,
            );
        } else if app.mapping_loading {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    RichText::new("正在读取 Tunnel configuration…")
                        .size(11.0)
                        .color(pal.muted),
                );
            });
        } else if !app.mapping_loaded {
            ui.label(
                RichText::new("点击“刷新映射”读取 Cloudflare 上的当前映射。")
                    .size(11.0)
                    .color(pal.faint),
            );
        }

        if let Some(error) = &mapping_error {
            ui.add_space(8.0);
            components::banner(ui, pal, "映射操作失败", error, BadgeTone::Danger);
        }
        if let Some(busy) = &mapping_busy {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    RichText::new(format!("正在执行：{busy}…"))
                        .size(11.0)
                        .color(pal.muted),
                );
            });
        }

        if app.mapping_loaded
            && !app.mapping_loading
            && mapping_error.is_none()
            && entries.is_empty()
        {
            ui.add_space(8.0);
            ui.label(
                RichText::new("当前没有带 hostname 的 ingress 规则。")
                    .size(11.0)
                    .color(pal.faint),
            );
        }

        if !entries.is_empty() {
            ui.add_space(8.0);
            for mapping in &entries {
                mapping_row(
                    ui,
                    app,
                    pal,
                    mapping,
                    busy,
                    confirm_delete.as_deref() == Some(mapping.hostname.as_str()),
                );
                ui.add_space(6.0);
            }
        }

        ui.add_space(16.0);
        components::divider(ui, pal);
        ui.add_space(13.0);
        ui.horizontal(|ui| {
            components::section_title(ui, pal, "新建映射", Some("固定使用 HTTP 服务"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("根域名映射可留空子域名")
                        .size(9.5)
                        .color(pal.faint),
                );
            });
        });
        ui.add_space(10.0);
        ui.columns(4, |columns| {
            columns[0].vertical(|ui| {
                ui.label(RichText::new("子域名前缀").size(10.5).color(pal.muted));
                ui.add_space(4.0);
                let response = components::text_input_width(
                    ui,
                    pal,
                    &mut app.mapping_prefix,
                    "app（可留空）",
                    false,
                    150.0,
                );
                if response.changed() {
                    app.mapping_error = None;
                    app.mapping_notice = None;
                    app.mapping_success_url = None;
                }
            });
            columns[1].vertical(|ui| {
                ui.label(RichText::new("本地端口").size(10.5).color(pal.muted));
                ui.add_space(4.0);
                let response = components::text_input_width(
                    ui,
                    pal,
                    &mut app.mapping_port,
                    "8787",
                    false,
                    90.0,
                );
                if response.changed() {
                    app.mapping_error = None;
                    app.mapping_notice = None;
                    app.mapping_success_url = None;
                }
            });
            columns[2].vertical(|ui| {
                ui.label(RichText::new("域名").size(10.5).color(pal.muted));
                ui.add_space(4.0);
                egui::Frame::new()
                    .fill(pal.input)
                    .stroke(egui::Stroke::new(1.0, pal.border_soft))
                    .corner_radius(egui::CornerRadius::same(11))
                    .inner_margin(egui::Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.label(RichText::new(&domain).size(12.5).color(pal.text));
                    });
            });
            columns[3].vertical(|ui| {
                ui.label(RichText::new("服务类型").size(10.5).color(pal.muted));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    components::badge(ui, pal, "HTTP", BadgeTone::Neutral);
                    ui.label(RichText::new("http://127.0.0.1").size(9.5).color(pal.faint));
                });
            });
        });
        ui.add_space(10.0);
        ui.label(
            RichText::new(if preview.starts_with("https://") {
                format!("将创建：{preview}")
            } else {
                format!("配置有误：{preview}")
            })
            .size(10.5)
            .monospace()
            .color(if preview.starts_with("https://") {
                pal.muted
            } else {
                pal.danger
            }),
        );
        ui.add_space(8.0);
        if components::button_full(
            ui,
            pal,
            "一键创建映射",
            ButtonKind::Primary,
            !busy && !token_missing,
        )
        .clicked()
        {
            app.create_mapping_async(ui.ctx());
        }

        if let Some(notice) = &mapping_notice {
            ui.add_space(10.0);
            components::banner(
                ui,
                pal,
                &format!("{} · {}", notice.title, notice.time),
                &notice.message,
                if notice.ok {
                    BadgeTone::Success
                } else {
                    BadgeTone::Danger
                },
            );
        }
        if let Some(url) = &success_url {
            ui.add_space(8.0);
            egui::Frame::new()
                .fill(pal.alpha(pal.success, 12))
                .stroke(egui::Stroke::new(1.0, pal.alpha(pal.success, 65)))
                .corner_radius(egui::CornerRadius::same(11))
                .inner_margin(egui::Margin::symmetric(13, 9))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("公网地址").size(10.0).color(pal.success));
                        ui.label(RichText::new(url).size(12.0).monospace().color(pal.text));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if components::button(ui, pal, "复制地址", ButtonKind::Ghost, true)
                                .clicked()
                            {
                                ui.ctx().copy_text(url.clone());
                                app.notify("公网地址已复制", true);
                            }
                        });
                    });
                });
        }
    });
}

fn mapping_row(
    ui: &mut Ui,
    app: &mut CloudPierApp,
    pal: &Palette,
    mapping: &cloudflare::IngressMapping,
    busy: bool,
    confirming: bool,
) {
    egui::Frame::new()
        .fill(pal.input)
        .stroke(egui::Stroke::new(1.0, pal.border_soft))
        .corner_radius(egui::CornerRadius::same(11))
        .inner_margin(egui::Margin::symmetric(13, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&mapping.hostname)
                                .size(12.5)
                                .monospace()
                                .color(pal.text),
                        );
                        if mapping.is_root {
                            components::badge(ui, pal, "根域名", BadgeTone::Neutral);
                        } else {
                            components::badge(ui, pal, "子域名", BadgeTone::Neutral);
                        }
                    });
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(format!("→ {}", mapping.service))
                            .size(10.0)
                            .monospace()
                            .color(pal.faint),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if confirming {
                        if components::button(ui, pal, "确认删除", ButtonKind::Danger, !busy)
                            .clicked()
                        {
                            app.delete_mapping_async(ui.ctx(), &mapping.hostname);
                        }
                        if components::button(ui, pal, "取消", ButtonKind::Ghost, true).clicked()
                        {
                            app.mapping_confirm_delete = None;
                        }
                    } else if mapping.is_root {
                        let response =
                            components::button(ui, pal, "删除", ButtonKind::Danger, false);
                        response.on_hover_text("根域名 kratg.lol 为默认映射，不允许删除。");
                    } else if components::button(ui, pal, "删除", ButtonKind::Ghost, !busy)
                        .clicked()
                    {
                        app.mapping_confirm_delete = Some(mapping.hostname.clone());
                        app.mapping_notice = None;
                    }
                });
            });
        });
}
