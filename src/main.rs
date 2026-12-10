#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod cloudflare;
mod config;
mod logs;
mod platform;
mod server;
mod theme;
mod tray;
mod tunnel;
mod ui;

use eframe::egui;

/// `--set-api-token-file <path>`：从文件读取 Cloudflare API Token，用 DPAPI 加密写入配置后退出。
/// 用于自动化首次配置，避免在命令行参数或日志中出现明文 Token。
fn set_api_token_from_file(path: &str) -> Result<(), String> {
    let token = std::fs::read_to_string(path)
        .map_err(|e| format!("读取 Token 文件失败：{e}"))?
        .trim()
        .to_owned();
    if token.is_empty() {
        return Err("Token 文件为空。".to_owned());
    }
    let (mut config, _warning) = config::Config::load();
    config.api_token = token;
    config.save()
}

fn arg_value(flag: &str) -> Option<String> {
    let mut args = std::env::args();
    while let Some(arg) = args.next() {
        if arg == flag {
            return args.next();
        }
    }
    None
}

fn main() -> eframe::Result {
    if let Some(path) = arg_value("--set-api-token-file") {
        let result = set_api_token_from_file(&path);
        let log = match &result {
            Ok(()) => "ok".to_owned(),
            Err(e) => format!("error: {e}"),
        };
        let _ = std::fs::write(std::env::temp_dir().join("cloudpier-token-import.log"), log);
        match result {
            Ok(()) => return Ok(()),
            Err(e) => {
                eprintln!("CloudPier token import failed: {e}");
                std::process::exit(1);
            }
        }
    }

    let start_hidden = std::env::args().any(|arg| arg == "--autostart");
    if start_hidden {
        // 调试版是控制台子系统，由开机自启拉起时 Windows 会先分配一个黑色控制台窗口，立即释放。
        platform::detach_console();
    }
    let viewport = egui::ViewportBuilder::default()
        .with_title("CloudPier 云渡")
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([1040.0, 680.0])
        .with_decorations(false)
        .with_resizable(true)
        .with_visible(!start_hidden)
        .with_active(!start_hidden);

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        multisampling: 0,
        ..Default::default()
    };

    eframe::run_native(
        "CloudPier",
        options,
        Box::new(move |cc| Ok(Box::new(app::CloudPierApp::new(cc, start_hidden)))),
    )
}
