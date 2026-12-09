use eframe::egui::{self, Align, Layout, RichText, Stroke, Ui};

use crate::app::CloudPierApp;
use crate::config::ThemeMode;
use crate::platform;
use crate::theme::Palette;
use crate::ui::components::{self, BadgeTone, ButtonKind};

pub fn show(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    components::page_scroll(ui, pal, "settings_scroll", |ui| {
        header(ui, app, pal);
        ui.add_space(18.0);
        ui.columns(2, |columns| {
            appearance_card(&mut columns[0], app, pal);
            startup_card(&mut columns[1], app, pal);
        });
        ui.add_space(14.0);
        ui.columns(2, |columns| {
            environment_card(&mut columns[0], app, pal);
            about_card(&mut columns[1], app, pal);
        });
    });
}

fn header(ui: &mut Ui, _app: &mut CloudPierApp, pal: &Palette) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("设置").size(26.0).strong().color(pal.text));
            ui.add_space(3.0);
            ui.label(
                RichText::new("外观、启动行为与运行环境。所有更改会自动保存。")
                    .size(12.5)
                    .color(pal.muted),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            components::badge(ui, pal, "AUTO SAVE", BadgeTone::Neutral);
        });
    });
}

fn appearance_card(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    components::card(ui, pal, |ui| {
        components::section_title(ui, pal, "外观", Some("深色 / 浅色 / 跟随系统"));
        ui.add_space(15.0);
        ui.label(RichText::new("主题").size(11.5).color(pal.muted));
        ui.add_space(7.0);
        ui.horizontal(|ui| {
            for mode in ThemeMode::all() {
                let selected = app.config.theme == mode;
                if components::choice_chip(ui, pal, mode.label(), selected).clicked() {
                    app.set_theme(ui.ctx(), mode);
                }
            }
        });
        ui.add_space(10.0);
        ui.label(
            RichText::new(format!(
                "当前实际显示：{}。跟随系统会随 Windows 的应用主题切换。",
                if pal.dark { "深色" } else { "浅色" }
            ))
            .size(10.5)
            .color(pal.faint),
        );

        ui.add_space(18.0);
        components::divider(ui, pal);
        ui.add_space(14.0);
        components::section_title(ui, pal, "字体", None);
        ui.add_space(8.0);
        components::label_value(ui, pal, "中文字体", app.font_name.clone(), true);
        ui.add_space(4.0);
        ui.label(
            RichText::new("启动时从 Windows 字体目录加载 Microsoft YaHei，避免中文方块。")
                .size(10.0)
                .color(pal.faint),
        );

        ui.add_space(18.0);
        components::divider(ui, pal);
        ui.add_space(14.0);
        components::section_title(ui, pal, "设计语言", None);
        ui.add_space(9.0);
        ui.horizontal(|ui| {
            swatch(ui, pal, pal.bg);
            swatch(ui, pal, pal.sidebar);
            swatch(ui, pal, pal.surface);
            swatch(ui, pal, pal.card);
            swatch(ui, pal, pal.border);
            swatch(ui, pal, pal.text);
            swatch(ui, pal, pal.muted);
        });
        ui.add_space(8.0);
        ui.label(
            RichText::new("单色极简、细边框、18px 卡片圆角。")
                .size(10.0)
                .color(pal.faint),
        );
    });
}

fn swatch(ui: &mut Ui, pal: &Palette, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
    ui.painter().rect(
        rect,
        egui::CornerRadius::same(6),
        color,
        Stroke::new(1.0, pal.border),
        egui::StrokeKind::Inside,
    );
}

fn startup_card(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    components::card(ui, pal, |ui| {
        components::section_title(ui, pal, "启动", Some("应用与本地服务"));
        ui.add_space(16.0);

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("应用开机自启").size(12.5).color(pal.text));
                ui.add_space(2.0);
                ui.label(
                    RichText::new("写入 HKCU\\...\\Run，启动参数 --autostart。")
                        .size(10.0)
                        .color(pal.faint),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(!app.autostart_busy, |ui| {
                    let mut enabled = app.app_autostart;
                    if components::toggle(ui, pal, &mut enabled).changed() {
                        app.set_autostart(ui.ctx(), enabled);
                    }
                });
            });
        });

        ui.add_space(16.0);
        components::divider(ui, pal);
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("关闭窗口时最小化到托盘")
                        .size(12.5)
                        .color(pal.text),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new("默认开启。点关闭按钮或 Alt+F4 只隐藏窗口，本地服务继续运行。")
                        .size(10.0)
                        .color(pal.faint),
                );
                if !app.tray_available() {
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new("当前托盘不可用，关闭窗口将直接退出应用。")
                            .size(9.5)
                            .color(pal.warning),
                    );
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(app.tray_available(), |ui| {
                    if components::toggle(ui, pal, &mut app.config.minimize_to_tray).changed() {
                        app.touch_config();
                    }
                });
            });
        });

        ui.add_space(16.0);
        components::divider(ui, pal);
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("启动时打开本地服务")
                        .size(12.5)
                        .color(pal.text),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new("默认开启。应用启动后自动监听上次使用的端口。")
                        .size(10.0)
                        .color(pal.faint),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if components::toggle(ui, pal, &mut app.config.start_local_on_launch).changed() {
                    app.touch_config();
                }
            });
        });

        ui.add_space(16.0);
        components::divider(ui, pal);
        ui.add_space(14.0);
        components::section_title(ui, pal, "数据目录", None);
        ui.add_space(8.0);
        ui.add(
            egui::Label::new(
                RichText::new(platform::appdata_dir().display().to_string())
                    .size(10.0)
                    .monospace()
                    .color(pal.muted),
            )
            .truncate(),
        )
        .on_hover_text(platform::appdata_dir().display().to_string());
        ui.add_space(9.0);
        if components::button(ui, pal, "打开数据目录", ButtonKind::Secondary, true).clicked()
        {
            app.open_data_dir();
        }
    });
}

fn environment_card(ui: &mut Ui, app: &mut CloudPierApp, pal: &Palette) {
    components::card(ui, pal, |ui| {
        ui.horizontal(|ui| {
            components::section_title(ui, pal, "运行环境", Some("cloudflared 检测"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if components::button(
                    ui,
                    pal,
                    "重新检测",
                    ButtonKind::Ghost,
                    !app.detecting_cloudflared,
                )
                .clicked()
                {
                    app.detect_cloudflared_async(ui.ctx());
                }
            });
        });
        ui.add_space(14.0);
        components::label_value(
            ui,
            pal,
            "检测状态",
            if app.cloudflared.found() {
                "已检测到"
            } else {
                "未检测到"
            },
            false,
        );
        components::label_value(ui, pal, "版本", app.cloudflared.version_label(), true);
        ui.add_space(8.0);
        ui.label(RichText::new("可执行文件路径").size(10.0).color(pal.faint));
        ui.add_space(4.0);
        ui.add(
            egui::Label::new(
                RichText::new(app.cloudflared.path_label())
                    .size(10.0)
                    .monospace()
                    .color(pal.muted),
            )
            .wrap(),
        );
        if !app.cloudflared.found() {
            ui.add_space(10.0);
            components::banner(
                ui,
                pal,
                "cloudflared 未安装",
                "请下载 cloudflared-windows-amd64.exe，重命名为 cloudflared.exe 并放入 C:\\Program Files\\cloudflared。",
                BadgeTone::Warning,
            );
            ui.add_space(8.0);
            if components::button(ui, pal, "打开下载页", ButtonKind::Secondary, true).clicked()
            {
                app.open_download_page();
            }
        }
        ui.add_space(12.0);
        components::divider(ui, pal);
        ui.add_space(10.0);
        components::label_value(
            ui,
            pal,
            "应用权限",
            if app.is_admin {
                "管理员"
            } else {
                "标准用户"
            },
            false,
        );
        if !app.is_admin {
            ui.add_space(8.0);
            if components::button(ui, pal, "以管理员身份重启", ButtonKind::Secondary, true)
                .clicked()
            {
                app.request_elevation(ui.ctx());
            }
        }
    });
}

fn about_card(ui: &mut Ui, _app: &mut CloudPierApp, pal: &Palette) {
    components::card(ui, pal, |ui| {
        components::section_title(ui, pal, "关于", None);
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            components::brand_mark(ui, pal, 48.0);
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("CloudPier 云渡")
                        .size(17.0)
                        .strong()
                        .color(pal.text),
                );
                ui.label(
                    RichText::new(format!("版本 {}", env!("CARGO_PKG_VERSION")))
                        .size(10.5)
                        .color(pal.muted),
                );
            });
        });
        ui.add_space(15.0);
        components::divider(ui, pal);
        ui.add_space(12.0);
        components::label_value(ui, pal, "架构", "纯 Rust · egui / eframe", false);
        components::label_value(ui, pal, "渲染", "原生 OpenGL / Win32 窗口", false);
        components::label_value(ui, pal, "运行时", "无 WebView / 无 Chromium", false);
        components::label_value(ui, pal, "配置", "DPAPI 加密 · 本机存储", false);
        ui.add_space(14.0);
        ui.label(
            RichText::new(
                "CloudPier 只管理本机服务与 Cloudflare Tunnel，不接触你的 Cloudflare 账户凭据。",
            )
            .size(10.0)
            .color(pal.faint),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new("Copyright © 2026 Kr-ATG · MIT License")
                .size(9.5)
                .color(pal.faint),
        );
    });
}
