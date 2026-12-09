use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, CornerRadius, Id, Margin, Order, RichText, Stroke};
use eframe::{App, CreationContext, Frame};

use crate::cloudflare::{self, CloudflareClient, CreatedMapping, IngressMapping};
use crate::config::{self, Config, ThemeMode};
use crate::logs::{self, AppLogger, CloudflaredEvents};
use crate::platform;
use crate::server::{self, LocalServer, ServerSnapshot};
use crate::theme::{self, Palette};
use crate::tray::{TrayAction, TrayController};
use crate::tunnel::{self, CloudflaredInfo, ServiceInfo};
use crate::ui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Overview,
    Local,
    Tunnel,
    Logs,
    Settings,
}

impl View {
    pub fn all() -> [Self; 5] {
        [
            Self::Overview,
            Self::Local,
            Self::Tunnel,
            Self::Logs,
            Self::Settings,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Overview => "概览",
            Self::Local => "本地服务",
            Self::Tunnel => "隧道",
            Self::Logs => "日志",
            Self::Settings => "设置",
        }
    }

    pub fn caption(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Local => "Local Service",
            Self::Tunnel => "Cloudflare Tunnel",
            Self::Logs => "Event Logs",
            Self::Settings => "Settings",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum TunnelAction {
    Install,
    Start,
    Stop,
    Restart,
    Uninstall,
}

impl TunnelAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Install => "安装/更新服务",
            Self::Start => "启动服务",
            Self::Stop => "停止服务",
            Self::Restart => "重启服务",
            Self::Uninstall => "卸载服务",
        }
    }
}

#[derive(Debug, Clone)]
pub struct OperationInfo {
    pub title: String,
    pub ok: bool,
    pub message: String,
    pub time: String,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub message: String,
    pub ok: bool,
    pub at: Instant,
}

enum JobMsg {
    Snapshot(Result<ServiceInfo, String>),
    Cloudflared(CloudflaredInfo),
    Events(Result<String, String>),
    ServiceOp {
        label: String,
        result: Result<String, String>,
        snapshot: Option<Result<ServiceInfo, String>>,
    },
    Autostart {
        desired: bool,
        result: Result<(), String>,
    },
    Elevated(Result<(), String>),
    MappingsLoaded(Result<Vec<IngressMapping>, String>),
    MappingCreated(Result<CreatedMapping, String>),
    MappingDeleted {
        hostname: String,
        result: Result<String, String>,
    },
}

pub struct CloudPierApp {
    pub view: View,
    pub config: Config,
    pub logger: Arc<AppLogger>,
    pub server: LocalServer,
    pub service_info: ServiceInfo,
    pub status_loaded: bool,
    pub status_refreshing: bool,
    pub status_error: Option<String>,
    pub service_busy: Option<String>,
    pub last_operation: Option<OperationInfo>,
    pub cloudflared: CloudflaredInfo,
    pub detecting_cloudflared: bool,
    pub events: CloudflaredEvents,
    pub events_loading: bool,
    pub logs_auto_refresh: bool,
    pub port_input: String,
    pub local_error: Option<String>,
    pub show_token: bool,
    pub is_admin: bool,
    pub app_autostart: bool,
    pub autostart_busy: bool,
    pub toast: Option<Toast>,
    pub font_name: String,
    pub elevation_pending: bool,
    pub confirm_uninstall: bool,
    pub mapping_entries: Vec<IngressMapping>,
    pub mapping_loaded: bool,
    pub mapping_loading: bool,
    pub mapping_busy: Option<String>,
    pub mapping_error: Option<String>,
    pub mapping_notice: Option<OperationInfo>,
    pub mapping_success_url: Option<String>,
    pub mapping_prefix: String,
    pub mapping_port: String,
    pub show_api_token: bool,
    pub mapping_confirm_delete: Option<String>,
    pub mapping_last_loaded: Option<String>,
    pub tray: Option<TrayController>,
    pub window_visible: bool,
    quitting: bool,
    startup_hidden_guard: Option<Instant>,
    config_dirty_at: Option<Instant>,
    last_status_refresh: Instant,
    last_cloudflared_check: Option<Instant>,
    last_events_refresh: Option<Instant>,
    last_theme_mode: Option<ThemeMode>,
    job_tx: Sender<JobMsg>,
    job_rx: Receiver<JobMsg>,
}

impl CloudPierApp {
    pub fn new(cc: &CreationContext<'_>, start_hidden: bool) -> Self {
        let ctx = cc.egui_ctx.clone();
        let font_name = theme::install_fonts(&ctx);
        theme::apply_style(&ctx);

        let (config, warning) = Config::load();
        let logger = AppLogger::new();
        logger.info(
            "应用",
            format!("CloudPier 云渡 v{} 已启动", env!("CARGO_PKG_VERSION")),
        );
        logger.info("系统", format!("中文字体：{font_name}"));
        if !platform::is_elevated() {
            logger.warn(
                "系统",
                "当前为标准用户权限；管理 Cloudflared 服务时需以管理员身份重启。",
            );
        }
        if let Some(warning) = &warning {
            logger.warn("配置", warning.clone());
        }

        theme::set_theme(&ctx, config.theme);
        let is_admin = platform::is_elevated();
        let app_autostart = platform::is_autostart_enabled();
        let (job_tx, job_rx) = mpsc::channel();
        let now = Instant::now();
        let initial_port = config.port;
        let mut app = Self {
            view: View::Overview,
            port_input: initial_port.to_string(),
            config,
            logger,
            server: LocalServer::default(),
            service_info: ServiceInfo::default(),
            status_loaded: false,
            status_refreshing: false,
            status_error: None,
            service_busy: None,
            last_operation: None,
            cloudflared: CloudflaredInfo::default(),
            detecting_cloudflared: false,
            events: CloudflaredEvents::empty(),
            events_loading: false,
            logs_auto_refresh: true,
            local_error: None,
            show_token: false,
            is_admin,
            app_autostart,
            autostart_busy: false,
            toast: None,
            font_name,
            elevation_pending: false,
            confirm_uninstall: false,
            mapping_entries: Vec::new(),
            mapping_loaded: false,
            mapping_loading: false,
            mapping_busy: None,
            mapping_error: None,
            mapping_notice: None,
            mapping_success_url: None,
            mapping_prefix: String::new(),
            mapping_port: initial_port.to_string(),
            show_api_token: false,
            mapping_confirm_delete: None,
            mapping_last_loaded: None,
            tray: None,
            window_visible: !start_hidden,
            quitting: false,
            startup_hidden_guard: if start_hidden {
                Some(Instant::now() + Duration::from_secs(2))
            } else {
                None
            },
            config_dirty_at: None,
            last_status_refresh: now.checked_sub(Duration::from_secs(10)).unwrap_or(now),
            last_cloudflared_check: None,
            last_events_refresh: None,
            last_theme_mode: None,
            job_tx,
            job_rx,
        };

        if let Some(warning) = warning {
            app.notify(warning, false);
        }

        if app.config.start_local_on_launch {
            if let Err(e) = app.start_local() {
                app.logger.error("本地服务", e.clone());
                app.notify(e, false);
            }
        }
        if app.server.is_running() {
            app.mapping_port = app.server.snapshot().port.to_string();
        }

        match TrayController::new(&ctx, app.server.is_running()) {
            Ok(tray) => {
                app.tray = Some(tray);
                app.logger.info("系统", "系统托盘已就绪");
            }
            Err(e) => {
                app.logger.error("系统", e.clone());
                app.notify(format!("系统托盘不可用：{e}"), false);
                if start_hidden {
                    app.window_visible = true;
                    app.startup_hidden_guard = None;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
            }
        }

        app.refresh_status_async(&ctx);
        app.detect_cloudflared_async(&ctx);
        app.refresh_events_async(&ctx);
        if !app.config.api_token.trim().is_empty() {
            app.refresh_mappings_async(&ctx);
        }
        app
    }

    pub fn snapshot(&self) -> ServerSnapshot {
        self.server.snapshot()
    }

    pub fn service_status_label(&self) -> String {
        if !self.status_loaded {
            "检测中".to_owned()
        } else if let Some(error) = &self.status_error {
            let _ = error;
            "未知".to_owned()
        } else {
            self.service_info.state.label().to_owned()
        }
    }

    pub fn combined_logs_text(&self) -> String {
        let mut text = self.logger.export_text();
        if text.is_empty() {
            text.push_str("暂无应用日志。");
        }
        text.push_str("\r\n\r\n===== Cloudflared 事件日志 =====\r\n");
        if let Some(error) = &self.events.error {
            text.push_str(error);
        } else if self.events.text.trim().is_empty() {
            text.push_str("暂无 Cloudflared 事件日志。");
        } else {
            text.push_str(&self.events.text);
        }
        text
    }

    pub fn touch_config(&mut self) {
        self.config_dirty_at = Some(Instant::now());
    }

    pub fn save_config_now(&mut self) {
        match self.config.save() {
            Ok(()) => {
                self.config_dirty_at = None;
            }
            Err(e) => {
                self.config_dirty_at = None;
                self.logger.error("配置", e.clone());
                self.notify(format!("配置保存失败：{e}"), false);
            }
        }
    }

    pub fn notify(&mut self, message: impl Into<String>, ok: bool) {
        self.toast = Some(Toast {
            message: message.into(),
            ok,
            at: Instant::now(),
        });
    }

    pub fn set_theme(&mut self, ctx: &egui::Context, mode: ThemeMode) {
        if self.config.theme != mode {
            self.config.theme = mode;
            theme::set_theme(ctx, mode);
            self.touch_config();
            self.logger
                .info("设置", format!("主题切换为：{}", mode.label()));
        }
    }

    pub fn start_local(&mut self) -> Result<(), String> {
        let port = match server::validate_port_str(&self.port_input) {
            Ok(port) => port,
            Err(e) => {
                self.local_error = Some(e.clone());
                return Err(e);
            }
        };
        if self.server.is_running() {
            return Ok(());
        }
        match self.server.start(port) {
            Ok(()) => {
                let previous_port = self.config.port;
                self.config.port = port;
                self.port_input = port.to_string();
                if self.mapping_port.trim().is_empty()
                    || self.mapping_port == previous_port.to_string()
                {
                    self.mapping_port = port.to_string();
                }
                self.local_error = None;
                self.touch_config();
                self.logger.success(
                    "本地服务",
                    format!("已启动，访问地址 http://127.0.0.1:{port}"),
                );
                self.notify("本地服务已启动", true);
                Ok(())
            }
            Err(e) => {
                self.local_error = Some(e.clone());
                Err(e)
            }
        }
    }

    pub fn stop_local(&mut self) -> Result<(), String> {
        match self.server.stop() {
            Ok(()) => {
                self.logger.info("本地服务", "服务已停止");
                self.notify("本地服务已停止", true);
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    pub fn start_all(&mut self, ctx: &egui::Context) {
        if !self.server.is_running() {
            if let Err(e) = self.start_local() {
                self.logger.error("概览", format!("启动全部失败：{e}"));
                self.notify(format!("启动全部失败：{e}"), false);
                return;
            }
        }
        self.logger
            .info("概览", "本地服务已就绪，正在启动 Cloudflared 服务");
        self.run_tunnel_action(ctx, TunnelAction::Start);
    }

    pub fn stop_all(&mut self, ctx: &egui::Context) {
        if let Err(e) = self.stop_local() {
            self.logger.error("概览", e);
        }
        self.run_tunnel_action(ctx, TunnelAction::Stop);
    }

    pub fn run_tunnel_action(&mut self, ctx: &egui::Context, action: TunnelAction) {
        if self.service_busy.is_some() {
            self.notify("已有隧道操作正在进行，请稍候。", false);
            return;
        }

        if matches!(action, TunnelAction::Install) {
            self.save_config_now();
        }

        let label = action.label().to_owned();
        let token = self.config.token.clone();
        let proxy_enabled = self.config.proxy_enabled;
        let proxy_url = self.config.proxy_url.clone();
        let tx = self.job_tx.clone();
        let ctx_clone = ctx.clone();
        self.service_busy = Some(label.clone());
        self.last_operation = None;
        self.logger.info("隧道", format!("开始：{label}"));

        thread::spawn(move || {
            let result = match action {
                TunnelAction::Install => tunnel::install_service(&token, proxy_enabled, &proxy_url),
                TunnelAction::Start => tunnel::start_service(),
                TunnelAction::Stop => tunnel::stop_service(),
                TunnelAction::Restart => tunnel::restart_service(),
                TunnelAction::Uninstall => tunnel::uninstall_service(),
            }
            .map_err(|e| config::redact(&token, &e));
            let snapshot = tunnel::service_info();
            let _ = tx.send(JobMsg::ServiceOp {
                label,
                result,
                snapshot: Some(snapshot),
            });
            ctx_clone.request_repaint();
        });
    }

    pub fn refresh_status_async(&mut self, ctx: &egui::Context) {
        if self.status_refreshing {
            return;
        }
        self.status_refreshing = true;
        self.last_status_refresh = Instant::now();
        let tx = self.job_tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = tunnel::service_info();
            let _ = tx.send(JobMsg::Snapshot(result));
            ctx.request_repaint();
        });
    }

    pub fn detect_cloudflared_async(&mut self, ctx: &egui::Context) {
        if self.detecting_cloudflared {
            return;
        }
        self.detecting_cloudflared = true;
        self.last_cloudflared_check = Some(Instant::now());
        let tx = self.job_tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let info = tunnel::detect_cloudflared();
            let _ = tx.send(JobMsg::Cloudflared(info));
            ctx.request_repaint();
        });
    }

    pub fn refresh_events_async(&mut self, ctx: &egui::Context) {
        if self.events_loading {
            return;
        }
        self.events_loading = true;
        self.last_events_refresh = Some(Instant::now());
        let tx = self.job_tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = logs::fetch_cloudflared_events();
            let _ = tx.send(JobMsg::Events(result));
            ctx.request_repaint();
        });
    }

    pub fn set_autostart(&mut self, ctx: &egui::Context, enabled: bool) {
        if self.autostart_busy {
            return;
        }
        self.autostart_busy = true;
        let tx = self.job_tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = platform::set_autostart(enabled);
            let _ = tx.send(JobMsg::Autostart {
                desired: enabled,
                result,
            });
            ctx.request_repaint();
        });
    }

    pub fn request_elevation(&mut self, ctx: &egui::Context) {
        if self.elevation_pending {
            return;
        }
        self.elevation_pending = true;
        self.notify("正在请求管理员权限…", true);
        let tx = self.job_tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = platform::relaunch_elevated();
            let _ = tx.send(JobMsg::Elevated(result));
            ctx.request_repaint();
        });
    }

    pub fn open_data_dir(&mut self) {
        match platform::open_path(&platform::appdata_dir()) {
            Ok(()) => self.logger.info("设置", "已打开数据目录"),
            Err(e) => self.notify(e, false),
        }
    }

    pub fn open_download_page(&mut self) {
        if let Err(e) = platform::open_url(tunnel::DOWNLOAD_URL) {
            self.notify(e, false);
        }
    }

    pub fn mapping_is_busy(&self) -> bool {
        self.mapping_loading || self.mapping_busy.is_some()
    }

    pub fn on_api_token_changed(&mut self) {
        self.touch_config();
        self.mapping_loaded = false;
        self.mapping_entries.clear();
        self.mapping_error = None;
        self.mapping_notice = None;
        self.mapping_success_url = None;
        self.mapping_confirm_delete = None;
    }

    pub fn refresh_mappings_async(&mut self, ctx: &egui::Context) {
        if self.mapping_is_busy() {
            return;
        }
        let token = self.config.api_token.trim().to_owned();
        if token.is_empty() {
            self.mapping_error = Some("请先填写 Cloudflare API Token。".to_owned());
            self.mapping_loaded = true;
            return;
        }
        let domain = self.config.domain();
        let tx = self.job_tx.clone();
        let ctx = ctx.clone();
        self.mapping_loading = true;
        self.mapping_error = None;
        thread::spawn(move || {
            let result = CloudflareClient::new(&token)
                .fetch_mappings(&domain)
                .map_err(|e| config::redact(&token, &e.message));
            let _ = tx.send(JobMsg::MappingsLoaded(result));
            ctx.request_repaint();
        });
    }

    pub fn create_mapping_async(&mut self, ctx: &egui::Context) {
        if self.mapping_is_busy() {
            return;
        }
        let token = self.config.api_token.trim().to_owned();
        if token.is_empty() {
            self.mapping_notice = Some(OperationInfo {
                title: "创建映射".to_owned(),
                ok: false,
                message: "请先填写 Cloudflare API Token。".to_owned(),
                time: platform::now_full(),
            });
            return;
        }
        let domain = self.config.domain();
        let port = match server::validate_port_str(&self.mapping_port) {
            Ok(port) => port,
            Err(e) => {
                self.mapping_notice = Some(OperationInfo {
                    title: "创建映射".to_owned(),
                    ok: false,
                    message: e,
                    time: platform::now_full(),
                });
                return;
            }
        };
        let hostname = match cloudflare::build_hostname(&self.mapping_prefix, &domain) {
            Ok(hostname) => hostname,
            Err(e) => {
                self.mapping_notice = Some(OperationInfo {
                    title: "创建映射".to_owned(),
                    ok: false,
                    message: e.message,
                    time: platform::now_full(),
                });
                return;
            }
        };
        let prefix = self.mapping_prefix.trim().to_ascii_lowercase();
        self.save_config_now();
        self.mapping_busy = Some("创建映射".to_owned());
        self.mapping_error = None;
        self.mapping_notice = None;
        self.mapping_success_url = None;
        self.logger.info(
            "子域名",
            format!("正在创建映射：{hostname} → http://127.0.0.1:{port}"),
        );
        let tx = self.job_tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = CloudflareClient::new(&token)
                .create_mapping(&domain, &prefix, port)
                .map_err(|e| config::redact(&token, &e.message));
            let _ = tx.send(JobMsg::MappingCreated(result));
            ctx.request_repaint();
        });
    }

    pub fn delete_mapping_async(&mut self, ctx: &egui::Context, hostname: &str) {
        if self.mapping_is_busy() {
            return;
        }
        let domain = self.config.domain();
        if hostname.eq_ignore_ascii_case(&domain) {
            self.mapping_notice = Some(OperationInfo {
                title: "删除映射".to_owned(),
                ok: false,
                message: format!("根域名 {hostname} 为默认映射，不允许删除。"),
                time: platform::now_full(),
            });
            return;
        }
        let token = self.config.api_token.trim().to_owned();
        if token.is_empty() {
            self.mapping_error = Some("请先填写 Cloudflare API Token。".to_owned());
            return;
        }
        self.save_config_now();
        let hostname = hostname.to_owned();
        self.mapping_busy = Some("删除映射".to_owned());
        self.mapping_error = None;
        self.mapping_notice = None;
        self.logger
            .info("子域名", format!("正在删除映射：{hostname}"));
        let tx = self.job_tx.clone();
        let ctx = ctx.clone();
        thread::spawn(move || {
            let result = CloudflareClient::new(&token)
                .delete_mapping(&domain, &hostname)
                .map_err(|e| config::redact(&token, &e.message));
            let _ = tx.send(JobMsg::MappingDeleted { hostname, result });
            ctx.request_repaint();
        });
    }

    pub fn request_close(&mut self, ctx: &egui::Context) {
        if self.config.minimize_to_tray && self.tray.is_some() {
            self.hide_to_tray(ctx);
        } else {
            self.exit_application(ctx);
        }
    }

    pub fn hide_to_tray(&mut self, ctx: &egui::Context) {
        self.save_config_now();
        if self.tray.is_none() {
            self.exit_application(ctx);
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        self.window_visible = false;
        self.logger.info("窗口", "已隐藏到系统托盘");
    }

    pub fn show_main_window(&mut self, ctx: &egui::Context) {
        self.startup_hidden_guard = None;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        self.window_visible = true;
    }

    pub fn toggle_main_window(&mut self, ctx: &egui::Context) {
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if self.window_visible && !minimized {
            self.hide_to_tray(ctx);
        } else {
            self.show_main_window(ctx);
        }
    }

    pub fn exit_application(&mut self, ctx: &egui::Context) {
        if self.quitting {
            return;
        }
        self.quitting = true;
        self.save_config_now();
        let _ = self.server.stop();
        if let Some(tray) = self.tray.take() {
            tray.hide_icon();
            drop(tray);
        }
        self.logger.info("应用", "正在退出 CloudPier");
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    pub fn tray_available(&self) -> bool {
        self.tray.is_some()
    }

    fn sync_tray_state(&mut self) {
        if let Some(tray) = &mut self.tray {
            tray.set_local_running(self.server.is_running());
        }
    }

    fn handle_tray_events(&mut self, ctx: &egui::Context) {
        let Some(tray) = &self.tray else {
            return;
        };
        let actions = tray.poll();
        for action in actions {
            match action {
                TrayAction::ShowWindow => self.show_main_window(ctx),
                TrayAction::ToggleWindow => self.toggle_main_window(ctx),
                TrayAction::ToggleLocalService => {
                    let result = if self.server.is_running() {
                        self.stop_local()
                    } else {
                        self.start_local()
                    };
                    if let Err(e) = result {
                        self.logger.error("托盘", e.clone());
                        self.notify(format!("本地服务操作失败：{e}"), false);
                        self.show_main_window(ctx);
                    }
                }
                TrayAction::OpenPublicUrl => {
                    if let Err(e) = platform::open_url(&self.config.public_url()) {
                        self.logger.error("托盘", e.clone());
                        self.notify(e, false);
                        self.show_main_window(ctx);
                    }
                }
                TrayAction::Exit => {
                    self.exit_application(ctx);
                    return;
                }
            }
        }
        self.sync_tray_state();
    }

    fn process_close_request(&mut self, ctx: &egui::Context) {
        if self.quitting || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.config.minimize_to_tray && self.tray.is_some() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.hide_to_tray(ctx);
        } else {
            self.quitting = true;
            self.save_config_now();
            let _ = self.server.stop();
            if let Some(tray) = self.tray.take() {
                tray.hide_icon();
                drop(tray);
            }
        }
    }

    fn process_startup_hidden(&mut self, ctx: &egui::Context) {
        let Some(until) = self.startup_hidden_guard else {
            return;
        };
        if Instant::now() <= until {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            ctx.request_repaint_after(Duration::from_millis(60));
            self.window_visible = false;
        } else {
            self.startup_hidden_guard = None;
        }
    }

    fn poll_jobs(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.job_rx.try_recv() {
            match msg {
                JobMsg::Snapshot(result) => {
                    self.status_refreshing = false;
                    self.last_status_refresh = Instant::now();
                    match result {
                        Ok(info) => {
                            let was_error = self.status_error.take();
                            self.service_info = info;
                            self.status_loaded = true;
                            if was_error.is_some() {
                                self.logger.info("隧道", "服务状态检测已恢复");
                            }
                        }
                        Err(e) => {
                            self.status_loaded = true;
                            if self.status_error.as_deref() != Some(e.as_str()) {
                                self.logger.warn("隧道", format!("状态检测失败：{e}"));
                            }
                            self.status_error = Some(e);
                        }
                    }
                }
                JobMsg::Cloudflared(info) => {
                    self.detecting_cloudflared = false;
                    self.cloudflared = info;
                }
                JobMsg::Events(result) => {
                    self.events_loading = false;
                    self.last_events_refresh = Some(Instant::now());
                    match result {
                        Ok(text) => {
                            self.events.text = text;
                            self.events.error = None;
                        }
                        Err(e) => {
                            self.events.error = Some(e);
                        }
                    }
                    self.events.fetched_at = Some(platform::now_clock());
                }
                JobMsg::ServiceOp {
                    label,
                    result,
                    snapshot,
                } => {
                    self.service_busy = None;
                    self.last_status_refresh = Instant::now();
                    if let Some(result) = snapshot {
                        self.status_refreshing = false;
                        match result {
                            Ok(info) => {
                                self.service_info = info;
                                self.status_loaded = true;
                                self.status_error = None;
                            }
                            Err(e) => {
                                self.status_error = Some(e);
                            }
                        }
                    } else {
                        self.status_refreshing = false;
                    }

                    let (ok, message) = match &result {
                        Ok(message) => {
                            self.logger.success("隧道", message.clone());
                            (true, message.clone())
                        }
                        Err(error) => {
                            self.logger.error("隧道", format!("{label}失败：{error}"));
                            (false, error.clone())
                        }
                    };
                    self.last_operation = Some(OperationInfo {
                        title: label.clone(),
                        ok,
                        message: message.clone(),
                        time: platform::now_full(),
                    });
                    self.notify(
                        if ok {
                            format!("{label}：{message}")
                        } else {
                            format!("{label}失败：{message}")
                        },
                        ok,
                    );

                    if matches!(label.as_str(), "安装/更新服务" | "卸载服务") {
                        self.detect_cloudflared_async(ctx);
                    }
                    self.refresh_status_async(ctx);
                }
                JobMsg::Autostart { desired, result } => {
                    self.autostart_busy = false;
                    match result {
                        Ok(()) => {
                            self.app_autostart = desired;
                            if desired {
                                self.logger.success("设置", "已开启开机自启");
                            } else {
                                self.logger.success("设置", "已关闭开机自启");
                            }
                            self.notify(
                                if desired {
                                    "已开启开机自启"
                                } else {
                                    "已关闭开机自启"
                                },
                                true,
                            );
                        }
                        Err(e) => {
                            self.logger.error("设置", e.clone());
                            self.notify(e, false);
                        }
                    }
                }
                JobMsg::Elevated(result) => {
                    self.elevation_pending = false;
                    match result {
                        Ok(()) => {
                            self.logger
                                .info("系统", "已请求管理员权限，当前窗口即将关闭");
                            self.save_config_now();
                            let _ = self.server.stop();
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        Err(e) => {
                            self.logger.warn("系统", e.clone());
                            self.notify(e, false);
                        }
                    }
                }
                JobMsg::MappingsLoaded(result) => {
                    self.mapping_loading = false;
                    self.mapping_loaded = true;
                    match result {
                        Ok(entries) => {
                            self.mapping_entries = entries;
                            self.mapping_error = None;
                            self.mapping_last_loaded = Some(platform::now_full());
                        }
                        Err(e) => {
                            self.mapping_error = Some(e);
                        }
                    }
                }
                JobMsg::MappingCreated(result) => {
                    self.mapping_busy = None;
                    match result {
                        Ok(created) => {
                            let message = if created.replaced_existing {
                                format!("已更新映射 {} → {}", created.hostname, created.url)
                            } else {
                                format!(
                                    "已创建映射 {} → {}（DNS {}）",
                                    created.hostname,
                                    created.url,
                                    if created.dns_updated {
                                        "已更新"
                                    } else {
                                        "已创建"
                                    }
                                )
                            };
                            self.logger.success("子域名", message.clone());
                            self.mapping_notice = Some(OperationInfo {
                                title: "创建映射".to_owned(),
                                ok: true,
                                message: message.clone(),
                                time: platform::now_full(),
                            });
                            self.mapping_success_url = Some(created.url.clone());
                            self.mapping_prefix.clear();
                            self.notify(message, true);
                            self.refresh_mappings_async(ctx);
                        }
                        Err(e) => {
                            self.logger.error("子域名", format!("创建映射失败：{e}"));
                            self.mapping_notice = Some(OperationInfo {
                                title: "创建映射".to_owned(),
                                ok: false,
                                message: e.clone(),
                                time: platform::now_full(),
                            });
                            self.notify(format!("创建映射失败：{e}"), false);
                        }
                    }
                }
                JobMsg::MappingDeleted { hostname, result } => {
                    self.mapping_busy = None;
                    self.mapping_confirm_delete = None;
                    match result {
                        Ok(message) => {
                            self.logger.success("子域名", message.clone());
                            self.mapping_notice = Some(OperationInfo {
                                title: "删除映射".to_owned(),
                                ok: true,
                                message: message.clone(),
                                time: platform::now_full(),
                            });
                            self.mapping_success_url = None;
                            self.notify(message, true);
                            self.refresh_mappings_async(ctx);
                        }
                        Err(e) => {
                            self.logger
                                .error("子域名", format!("删除映射 {hostname} 失败：{e}"));
                            self.mapping_notice = Some(OperationInfo {
                                title: "删除映射".to_owned(),
                                ok: false,
                                message: e.clone(),
                                time: platform::now_full(),
                            });
                            self.notify(format!("删除映射失败：{e}"), false);
                        }
                    }
                }
            }
        }
    }

    fn tick(&mut self, ctx: &egui::Context) {
        let now = Instant::now();

        if now.duration_since(self.last_status_refresh) >= Duration::from_secs(4)
            && self.service_busy.is_none()
        {
            self.refresh_status_async(ctx);
        }

        if self
            .last_cloudflared_check
            .map(|t| now.duration_since(t) >= Duration::from_secs(30))
            .unwrap_or(true)
            && self.service_busy.is_none()
        {
            self.detect_cloudflared_async(ctx);
        }

        if self.view == View::Logs
            && self.logs_auto_refresh
            && self
                .last_events_refresh
                .map(|t| now.duration_since(t) >= Duration::from_secs(2))
                .unwrap_or(true)
        {
            self.refresh_events_async(ctx);
        }

        if let Some(dirty_at) = self.config_dirty_at {
            if now.duration_since(dirty_at) >= Duration::from_millis(450) {
                self.save_config_now();
            }
        }

        if let Some(toast) = &self.toast {
            if now.duration_since(toast.at) >= Duration::from_secs(5) {
                self.toast = None;
            }
        }

        ctx.request_repaint_after(Duration::from_millis(500));
    }

    fn show_toast(&self, ctx: &egui::Context, pal: &Palette) {
        let Some(toast) = &self.toast else {
            return;
        };
        let color = if toast.ok { pal.success } else { pal.danger };
        egui::Area::new(Id::unique("cloudpier_toast"))
            .anchor(Align2::RIGHT_BOTTOM, egui::vec2(-24.0, -22.0))
            .order(Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                egui::Frame::new()
                    .fill(pal.card)
                    .stroke(Stroke::new(1.0, pal.border))
                    .corner_radius(CornerRadius::same(13))
                    .inner_margin(Margin::symmetric(14, 11))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("●").size(10.0).color(color));
                            ui.label(RichText::new(&toast.message).size(12.0).color(pal.text));
                        });
                    });
            });
    }
}

impl App for CloudPierApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut Frame) {
        // Eframe does not paint a hidden window, but it still calls `logic`
        // when a repaint is requested. Keep this cadence so tray events are
        // drained even while the main window is hidden.
        ctx.request_repaint_after(Duration::from_millis(200));
        self.process_startup_hidden(ctx);
        self.handle_tray_events(ctx);
        self.process_close_request(ctx);
        self.sync_tray_state();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        let ctx = ui.ctx().clone();
        self.poll_jobs(&ctx);
        self.tick(&ctx);

        if self.last_theme_mode != Some(self.config.theme) {
            self.last_theme_mode = Some(self.config.theme);
            theme::set_theme(&ctx, self.config.theme);
        }

        let pal = Palette::from_ctx(&ctx);

        egui::Panel::left("cloudpier_sidebar")
            .exact_size(220.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(pal.sidebar)
                    .inner_margin(Margin::ZERO),
            )
            .show(ui, |ui| {
                ui::sidebar::show(ui, self, &pal);
            });

        egui::Panel::top("cloudpier_titlebar")
            .exact_size(48.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(pal.bg).inner_margin(Margin::ZERO))
            .show(ui, |ui| {
                ui::titlebar::show(ui, self, &pal);
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(pal.bg).inner_margin(Margin::ZERO))
            .show(ui, |ui| match self.view {
                View::Overview => ui::overview::show(ui, self, &pal),
                View::Local => ui::local::show(ui, self, &pal),
                View::Tunnel => ui::tunnel::show(ui, self, &pal),
                View::Logs => ui::logs::show(ui, self, &pal),
                View::Settings => ui::settings::show(ui, self, &pal),
            });

        self.show_toast(&ctx, &pal);
    }
}
