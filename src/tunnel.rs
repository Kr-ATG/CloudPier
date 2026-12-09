use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::platform::{self, CommandOutput};

pub const SERVICE_NAME: &str = "Cloudflared";
pub const SERVICE_KEY: &str = "HKLM\\SYSTEM\\CurrentControlSet\\Services\\Cloudflared";
pub const DOWNLOAD_URL: &str =
    "https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-windows-amd64.exe";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceState {
    NotInstalled,
    Running,
    Stopped,
    StartPending,
    StopPending,
    Paused,
    Unknown(String),
}

impl ServiceState {
    pub fn label(&self) -> &str {
        match self {
            Self::NotInstalled => "未安装",
            Self::Running => "运行中",
            Self::Stopped => "已停止",
            Self::StartPending => "正在启动",
            Self::StopPending => "正在停止",
            Self::Paused => "已暂停",
            Self::Unknown(_) => "未知",
        }
    }

    pub fn is_running(&self) -> bool {
        matches!(self, Self::Running)
    }
}

#[derive(Debug, Clone)]
pub struct ServiceInfo {
    pub installed: bool,
    pub state: ServiceState,
    pub start_type: String,
    pub protocol_http2: bool,
    pub image_path: Option<String>,
}

impl Default for ServiceInfo {
    fn default() -> Self {
        Self {
            installed: false,
            state: ServiceState::NotInstalled,
            start_type: "—".to_owned(),
            protocol_http2: false,
            image_path: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct CloudflaredInfo {
    pub path: Option<PathBuf>,
    pub version: Option<String>,
    pub error: Option<String>,
}

impl CloudflaredInfo {
    pub fn found(&self) -> bool {
        self.path.is_some()
    }

    pub fn path_label(&self) -> String {
        self.path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "未检测到".to_owned())
    }

    pub fn version_label(&self) -> String {
        self.version
            .clone()
            .unwrap_or_else(|| "版本未知".to_owned())
    }
}

fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

pub fn detect_cloudflared() -> CloudflaredInfo {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Some(path) = std::env::var_os("CLOUDFLARED_PATH") {
        candidates.push(PathBuf::from(path));
    }

    if let Ok(out) =
        platform::run_command("where.exe", &args(&["cloudflared"]), Duration::from_secs(4))
    {
        if out.success {
            for line in out.stdout.lines() {
                let line = line.trim();
                if !line.is_empty() {
                    candidates.push(PathBuf::from(line));
                }
            }
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("cloudflared.exe"));
        }
    }

    let mut known: Vec<PathBuf> = Vec::new();
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        known.push(
            PathBuf::from(pf)
                .join("cloudflared")
                .join("cloudflared.exe"),
        );
    }
    if let Some(pf86) = std::env::var_os("ProgramFiles(x86)") {
        known.push(
            PathBuf::from(pf86)
                .join("cloudflared")
                .join("cloudflared.exe"),
        );
    }
    if let Some(program_data) = std::env::var_os("ProgramData") {
        known.push(
            PathBuf::from(program_data)
                .join("cloudflared")
                .join("cloudflared.exe"),
        );
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        known.push(
            PathBuf::from(local)
                .join("cloudflared")
                .join("cloudflared.exe"),
        );
    }
    if let Some(user) = std::env::var_os("USERPROFILE") {
        known.push(
            PathBuf::from(user)
                .join(".cloudflared")
                .join("cloudflared.exe"),
        );
    }
    candidates.extend(known);

    let mut seen = std::collections::HashSet::new();
    for candidate in candidates {
        let normalized = candidate.to_string_lossy().to_ascii_lowercase();
        if !seen.insert(normalized) {
            continue;
        }
        if candidate.is_file() {
            let mut info = CloudflaredInfo {
                path: Some(candidate.clone()),
                version: None,
                error: None,
            };
            match run_cloudflared(&candidate, &["--version"], Duration::from_secs(5)) {
                Ok(out) if out.success => {
                    info.version = out
                        .stdout
                        .lines()
                        .chain(out.stderr.lines())
                        .find(|line| !line.trim().is_empty())
                        .map(|line| line.trim().to_owned());
                }
                Ok(out) => {
                    info.error = Some(format!("无法读取 cloudflared 版本：{}", out.combined()));
                }
                Err(e) => info.error = Some(e),
            }
            return info;
        }
    }

    CloudflaredInfo {
        path: None,
        version: None,
        error: Some(format!(
            "未检测到 cloudflared.exe。请安装到 C:\\Program Files\\cloudflared\\cloudflared.exe，或加入 PATH。下载地址：{DOWNLOAD_URL}"
        )),
    }
}

pub fn service_info() -> Result<ServiceInfo, String> {
    let query = platform::run_command(
        "sc.exe",
        &args(&["query", SERVICE_NAME]),
        Duration::from_secs(6),
    )?;
    let query_text = query.combined();

    if !query.success {
        if is_not_installed_error(&query) {
            return Ok(ServiceInfo::default());
        }
        if query.timed_out {
            return Err("查询 Cloudflared 服务状态超时。".to_owned());
        }
        return Err(format!("查询 Cloudflared 服务状态失败：{query_text}"));
    }

    let state = parse_service_state(&query_text);
    let qc = platform::run_command(
        "sc.exe",
        &args(&["qc", SERVICE_NAME]),
        Duration::from_secs(6),
    );
    let start_type = qc
        .as_ref()
        .ok()
        .filter(|out| out.success)
        .map(|out| parse_start_type(&out.combined()))
        .unwrap_or_else(|| "未知".to_owned());

    let image_path = query_image_path().unwrap_or(None);
    let protocol_http2 = image_path
        .as_deref()
        .map(has_http2_protocol)
        .unwrap_or(false);

    Ok(ServiceInfo {
        installed: true,
        state,
        start_type,
        protocol_http2,
        image_path,
    })
}

pub fn install_service(
    token: &str,
    proxy_enabled: bool,
    proxy_url: &str,
) -> Result<String, String> {
    ensure_admin()?;
    let token = token.trim();
    if token.is_empty() {
        return Err("请先填写 Tunnel Token。".to_owned());
    }
    let cloudflared = detect_cloudflared();
    let exe = cloudflared.path.as_ref().ok_or_else(|| {
        cloudflared
            .error
            .clone()
            .unwrap_or_else(|| "未检测到 cloudflared.exe。".to_owned())
    })?;

    let out = run_cloudflared(exe, &["service", "install", token], Duration::from_secs(35))
        .map_err(|e| platform::redact_secret(&e, token))?;
    if out.timed_out {
        return Err("安装 Cloudflared 服务超时。请检查网络或稍后重试。".to_owned());
    }
    if !out.success {
        let detail = platform::redact_secret(&out.combined(), token);
        return Err(format!(
            "Cloudflared 服务安装失败{}：{}",
            if detail.is_empty() {
                format!("（退出码 {:?}）", out.code)
            } else {
                String::new()
            },
            detail
        ));
    }

    let image_path = wait_for_image_path(Duration::from_secs(5))
        .map_err(|e| platform::redact_secret(&e, token))?;
    if let Some(current) = image_path.as_deref() {
        let updated = inject_protocol_http2(current);
        if updated != current {
            set_image_path(&updated).map_err(|e| platform::redact_secret(&e, token))?;
        }
    } else {
        return Err("服务已安装，但无法读取 ImagePath。请以管理员身份运行后重试。".to_owned());
    }

    if proxy_enabled {
        set_proxy_environment(true, proxy_url.trim())
            .map_err(|e| platform::redact_secret(&e, token))?;
    } else {
        set_proxy_environment(false, "").map_err(|e| platform::redact_secret(&e, token))?;
    }

    let start_result = platform::run_command(
        "sc.exe",
        &args(&["start", SERVICE_NAME]),
        Duration::from_secs(15),
    );
    if let Ok(out) = &start_result {
        if !out.success && out.code != Some(1056) && !out.combined().contains("已经运行") {
            return Err(format!(
                "服务已安装，但启动失败：{}",
                platform::redact_secret(&out.combined(), token)
            ));
        }
    }

    wait_for_state(ServiceState::Running, Duration::from_secs(15))
        .map_err(|e| platform::redact_secret(&e, token))?;

    Ok(format!(
        "Cloudflared 服务安装完成，已启用 http2{}，服务正在运行。",
        if proxy_enabled {
            " 与本地代理"
        } else {
            ""
        }
    ))
}

pub fn start_service() -> Result<String, String> {
    ensure_admin()?;
    let info = service_info()?;
    match info.state {
        ServiceState::NotInstalled => {
            return Err(
                "Cloudflared 服务尚未安装，请先填写 Token 并点击“安装/更新服务”。".to_owned(),
            );
        }
        ServiceState::Running => return Ok("Cloudflared 服务已在运行。".to_owned()),
        _ => {}
    }

    let out = platform::run_command(
        "sc.exe",
        &args(&["start", SERVICE_NAME]),
        Duration::from_secs(15),
    )?;
    if !out.success && out.code != Some(1056) && !out.combined().contains("已经运行") {
        return Err(format!("启动 Cloudflared 服务失败：{}", out.combined()));
    }
    wait_for_state(ServiceState::Running, Duration::from_secs(15))?;
    Ok("Cloudflared 服务已启动。".to_owned())
}

pub fn stop_service() -> Result<String, String> {
    ensure_admin()?;
    let info = service_info()?;
    if !info.installed {
        return Err("Cloudflared 服务尚未安装。".to_owned());
    }
    if matches!(info.state, ServiceState::Stopped) {
        return Ok("Cloudflared 服务已停止。".to_owned());
    }

    let out = platform::run_command(
        "sc.exe",
        &args(&["stop", SERVICE_NAME]),
        Duration::from_secs(15),
    )?;
    if !out.success && out.code != Some(1062) && !out.combined().contains("未启动") {
        return Err(format!("停止 Cloudflared 服务失败：{}", out.combined()));
    }
    wait_for_state(ServiceState::Stopped, Duration::from_secs(15))?;
    Ok("Cloudflared 服务已停止。".to_owned())
}

pub fn restart_service() -> Result<String, String> {
    ensure_admin()?;
    let info = service_info()?;
    if !info.installed {
        return Err("Cloudflared 服务尚未安装。".to_owned());
    }
    if info.state.is_running() {
        let _ = platform::run_command(
            "sc.exe",
            &args(&["stop", SERVICE_NAME]),
            Duration::from_secs(15),
        );
        wait_for_state(ServiceState::Stopped, Duration::from_secs(15))?;
    }
    let out = platform::run_command(
        "sc.exe",
        &args(&["start", SERVICE_NAME]),
        Duration::from_secs(15),
    )?;
    if !out.success {
        return Err(format!("重启 Cloudflared 服务失败：{}", out.combined()));
    }
    wait_for_state(ServiceState::Running, Duration::from_secs(15))?;
    Ok("Cloudflared 服务已重启。".to_owned())
}

pub fn uninstall_service() -> Result<String, String> {
    ensure_admin()?;
    let info = service_info()?;
    if !info.installed {
        return Ok("Cloudflared 服务未安装。".to_owned());
    }

    if !matches!(info.state, ServiceState::Stopped) {
        let _ = platform::run_command(
            "sc.exe",
            &args(&["stop", SERVICE_NAME]),
            Duration::from_secs(15),
        );
        let _ = wait_for_state(ServiceState::Stopped, Duration::from_secs(10));
    }

    let mut deleted = false;
    if let Some(exe) = detect_cloudflared().path {
        if let Ok(out) = run_cloudflared(&exe, &["service", "uninstall"], Duration::from_secs(25)) {
            deleted = out.success;
        }
    }
    if !deleted {
        let out = platform::run_command(
            "sc.exe",
            &args(&["delete", SERVICE_NAME]),
            Duration::from_secs(15),
        )?;
        if !out.success {
            return Err(format!("卸载 Cloudflared 服务失败：{}", out.combined()));
        }
    }

    wait_for_absent(Duration::from_secs(8))?;
    Ok("Cloudflared 服务已卸载。".to_owned())
}

pub fn inject_protocol_http2(image_path: &str) -> String {
    if image_path.contains("--protocol http2") || image_path.contains("--protocol=http2") {
        return image_path.to_owned();
    }
    if let Some(pos) = image_path.rfind(" tunnel") {
        let after = &image_path[pos + " tunnel".len()..];
        if after.trim_start().starts_with("run") {
            let mut updated = String::with_capacity(image_path.len() + 21);
            updated.push_str(&image_path[..pos]);
            updated.push_str(" tunnel --protocol http2");
            updated.push_str(after);
            return updated;
        }
    }
    image_path.to_owned()
}

pub fn has_http2_protocol(image_path: &str) -> bool {
    image_path.contains("--protocol http2") || image_path.contains("--protocol=http2")
}

fn ensure_admin() -> Result<(), String> {
    if platform::is_elevated() {
        Ok(())
    } else {
        Err("此操作需要管理员权限，请点击右上角“管理员”按钮重启程序。".to_owned())
    }
}

fn run_cloudflared(exe: &Path, args: &[&str], timeout: Duration) -> Result<CommandOutput, String> {
    let mut full = Vec::with_capacity(args.len());
    for arg in args {
        full.push((*arg).to_owned());
    }
    platform::run_command(&exe.to_string_lossy(), &full, timeout)
}

fn is_not_installed_error(out: &CommandOutput) -> bool {
    let text = out.combined();
    out.code == Some(1060)
        || text.contains("1060")
        || text.to_ascii_lowercase().contains("does not exist")
        || text.contains("指定的服务未安装")
        || text.contains("没有安装")
}

fn parse_state_token(text: &str) -> Option<String> {
    for line in text.lines() {
        if line.contains("STATE") {
            let after_colon = line.split(':').nth(1)?.trim();
            let mut parts = after_colon.split_whitespace();
            let _number = parts.next();
            if let Some(name) = parts.next() {
                return Some(name.trim().to_owned());
            }
        }
    }
    None
}

fn parse_service_state(text: &str) -> ServiceState {
    let Some(token) = parse_state_token(text) else {
        return ServiceState::Unknown("无法解析服务状态".to_owned());
    };
    match token.as_str() {
        "RUNNING" => ServiceState::Running,
        "STOPPED" => ServiceState::Stopped,
        "START_PENDING" => ServiceState::StartPending,
        "STOP_PENDING" => ServiceState::StopPending,
        "PAUSED" | "PAUSE_PENDING" => ServiceState::Paused,
        other => ServiceState::Unknown(other.to_owned()),
    }
}

fn parse_start_type(text: &str) -> String {
    for line in text.lines() {
        if line.contains("START_TYPE") {
            if line.contains("AUTO_START") {
                return "自动".to_owned();
            }
            if line.contains("DEMAND_START") {
                return "手动".to_owned();
            }
            if line.contains("DISABLED") {
                return "已禁用".to_owned();
            }
        }
    }
    "未知".to_owned()
}

fn parse_reg_value(text: &str, value_name: &str) -> Option<String> {
    for line in text.lines() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with(value_name) {
            continue;
        }
        let after_name = trimmed[value_name.len()..].trim_start();
        if after_name.is_empty() {
            continue;
        }
        if let Some(type_pos) = after_name.find("REG_") {
            let rest = &after_name[type_pos..];
            if let Some(ws) = rest.find(char::is_whitespace) {
                let value = rest[ws..].trim();
                if !value.is_empty() {
                    return Some(value.to_owned());
                }
            }
        }
    }
    None
}

pub fn query_image_path() -> Result<Option<String>, String> {
    let out = platform::run_command(
        "reg.exe",
        &args(&["query", SERVICE_KEY, "/v", "ImagePath"]),
        Duration::from_secs(6),
    )?;
    if !out.success {
        return Ok(None);
    }
    Ok(parse_reg_value(&out.stdout, "ImagePath"))
}

fn wait_for_image_path(timeout: Duration) -> Result<Option<String>, String> {
    let started = Instant::now();
    loop {
        if let Ok(Some(path)) = query_image_path() {
            return Ok(Some(path));
        }
        if started.elapsed() >= timeout {
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn set_image_path(value: &str) -> Result<(), String> {
    let out = platform::run_command(
        "reg.exe",
        &args(&[
            "add",
            SERVICE_KEY,
            "/v",
            "ImagePath",
            "/t",
            "REG_EXPAND_SZ",
            "/d",
            value,
            "/f",
        ]),
        Duration::from_secs(8),
    )?;
    if out.success {
        Ok(())
    } else {
        Err(format!("写入服务 ImagePath 失败：{}", out.combined()))
    }
}

pub fn set_proxy_environment(enabled: bool, proxy_url: &str) -> Result<(), String> {
    if enabled {
        let url = proxy_url.trim();
        if url.is_empty() {
            return Err("本地代理地址不能为空。".to_owned());
        }
        let data = format!("HTTP_PROXY={url}\\0HTTPS_PROXY={url}\\0");
        let out = platform::run_command(
            "reg.exe",
            &args(&[
                "add",
                SERVICE_KEY,
                "/v",
                "Environment",
                "/t",
                "REG_MULTI_SZ",
                "/d",
                &data,
                "/f",
            ]),
            Duration::from_secs(8),
        )?;
        if out.success {
            Ok(())
        } else {
            Err(format!("写入服务代理环境变量失败：{}", out.combined()))
        }
    } else {
        let out = platform::run_command(
            "reg.exe",
            &args(&["delete", SERVICE_KEY, "/v", "Environment", "/f"]),
            Duration::from_secs(8),
        )?;
        let detail = out.combined();
        if out.success
            || detail.contains("找不到")
            || detail.to_ascii_lowercase().contains("unable to find")
        {
            Ok(())
        } else {
            Err(format!("清理服务代理环境变量失败：{detail}"))
        }
    }
}

fn wait_for_state(target: ServiceState, timeout: Duration) -> Result<(), String> {
    let started = Instant::now();
    loop {
        if let Ok(info) = service_info() {
            if info.state == target {
                return Ok(());
            }
            if matches!(info.state, ServiceState::NotInstalled) {
                return Err("Cloudflared 服务不存在。".to_owned());
            }
            if info.state.is_running() && target == ServiceState::Running {
                return Ok(());
            }
        }
        if started.elapsed() >= timeout {
            return Err(format!(
                "等待服务进入“{}”状态超时，请在日志中查看 Cloudflared 事件。",
                target.label()
            ));
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

fn wait_for_absent(timeout: Duration) -> Result<(), String> {
    let started = Instant::now();
    loop {
        match service_info() {
            Ok(info) if !info.installed => return Ok(()),
            Ok(_) => {}
            Err(_) => return Ok(()),
        }
        if started.elapsed() >= timeout {
            return Err("服务卸载指令已发送，但服务仍在列表中，请稍后刷新。".to_owned());
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn injects_http2_between_tunnel_and_run() {
        let input = r#""C:\Program Files\cloudflared\cloudflared.exe" tunnel run"#;
        assert_eq!(
            inject_protocol_http2(input),
            r#""C:\Program Files\cloudflared\cloudflared.exe" tunnel --protocol http2 run"#
        );
    }

    #[test]
    fn keeps_existing_http2_protocol() {
        let input = r#""C:\cloudflared.exe" tunnel --protocol http2 run --token-file C:\x"#;
        assert_eq!(inject_protocol_http2(input), input);
    }

    #[test]
    fn handles_tunnel_in_directory_and_extra_arguments() {
        let input = r#""C:\Apps\tunnel\cloudflared.exe" tunnel run --token-file "C:\ProgramData\cloudflared\token""#;
        let output = inject_protocol_http2(input);
        assert!(output.contains("tunnel --protocol http2 run"));
        assert!(!output.contains("tunnel --protocol http2 --protocol"));
    }

    #[test]
    fn parses_state_and_start_type() {
        let sample = "SERVICE_NAME: Cloudflared\n        TYPE : 10\n        STATE : 4  RUNNING\n";
        assert_eq!(parse_service_state(sample), ServiceState::Running);
        let stopped = "        STATE              : 1  STOPPED\n";
        assert_eq!(parse_service_state(stopped), ServiceState::Stopped);
        assert_eq!(parse_start_type("START_TYPE : 2   AUTO_START"), "自动");
        assert_eq!(parse_start_type("START_TYPE : 3   DEMAND_START"), "手动");
    }

    #[test]
    fn parses_image_path_with_spaces() {
        let sample = "HKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Services\\Cloudflared\n    ImagePath    REG_EXPAND_SZ    \"C:\\Program Files (x86)\\cloudflared\\cloudflared.exe\" tunnel --protocol http2 run\n";
        assert_eq!(
            parse_reg_value(sample, "ImagePath").unwrap(),
            "\"C:\\Program Files (x86)\\cloudflared\\cloudflared.exe\" tunnel --protocol http2 run"
        );
    }
}
