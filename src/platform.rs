use std::ffi::c_void;
use std::io::Read;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Globalization::{MultiByteToWideChar, CP_ACP};
use windows_sys::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};
use windows_sys::Win32::System::Console::FreeConsole;
use windows_sys::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 释放当前进程的控制台（关闭 Windows 为控制台子系统进程分配的黑窗口）。
/// 发布版是 GUI 子系统，没有控制台，调用为空操作；调试版被「启动」项拉起时用它消除黑窗口。
pub fn detach_console() {
    unsafe {
        FreeConsole();
    }
}

#[derive(Debug, Clone)]
pub struct CommandOutput {
    pub success: bool,
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

impl CommandOutput {
    pub fn combined(&self) -> String {
        let mut text = self.stdout.trim().to_owned();
        let err = self.stderr.trim();
        if !err.is_empty() {
            if !text.is_empty() {
                text.push_str("\n");
            }
            text.push_str(err);
        }
        text
    }
}

/// Run a native command without flashing a console window and with a hard timeout.
/// Arguments are never included in errors, so callers can pass secrets safely.
pub fn run_command(
    program: &str,
    args: &[String],
    timeout: Duration,
) -> Result<CommandOutput, String> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("无法启动 {program}：{e}"))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let (out_tx, out_rx) = mpsc::channel();
    let (err_tx, err_rx) = mpsc::channel();

    if let Some(mut pipe) = stdout {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            let _ = out_tx.send(buf);
        });
    } else {
        let _ = out_tx.send(Vec::new());
    }
    if let Some(mut pipe) = stderr {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            let _ = err_tx.send(buf);
        });
    } else {
        let _ = err_tx.send(Vec::new());
    }

    let started = Instant::now();
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if started.elapsed() >= timeout {
                    timed_out = true;
                    let _ = child.kill();
                    break child
                        .wait()
                        .map_err(|e| format!("等待 {program} 结束时失败：{e}"))?;
                }
                thread::sleep(Duration::from_millis(25));
            }
            Err(e) => return Err(format!("读取 {program} 运行状态失败：{e}")),
        }
    };

    let stdout_bytes = out_rx
        .recv_timeout(Duration::from_millis(800))
        .unwrap_or_default();
    let stderr_bytes = err_rx
        .recv_timeout(Duration::from_millis(800))
        .unwrap_or_default();

    Ok(CommandOutput {
        success: status.success() && !timed_out,
        code: status.code(),
        stdout: decode_native_output(&stdout_bytes),
        stderr: decode_native_output(&stderr_bytes),
        timed_out,
    })
}

/// Windows CLI tools write in the ANSI code page when stdout is redirected.
/// Decode UTF-8 when possible, otherwise fall back to the active ANSI code page.
pub fn decode_native_output(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_owned();
    }

    unsafe {
        let needed = MultiByteToWideChar(
            CP_ACP,
            0,
            bytes.as_ptr(),
            bytes.len() as i32,
            std::ptr::null_mut(),
            0,
        );
        if needed > 0 {
            let mut wide = vec![0u16; needed as usize];
            let written = MultiByteToWideChar(
                CP_ACP,
                0,
                bytes.as_ptr(),
                bytes.len() as i32,
                wide.as_mut_ptr(),
                needed,
            );
            if written > 0 {
                return String::from_utf16_lossy(&wide[..written as usize]);
            }
        }
    }

    String::from_utf8_lossy(bytes).into_owned()
}

fn wide(value: &str) -> Vec<u16> {
    std::ffi::OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn is_elevated() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

/// Relaunch this executable through the UAC elevation prompt.
pub fn relaunch_elevated() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("获取程序路径失败：{e}"))?;
    let operation = wide("runas");
    let file = wide(&exe.to_string_lossy());
    let params = wide("--elevated");
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize > 32 {
        Ok(())
    } else {
        Err("已取消管理员授权，或系统拒绝启动。".to_owned())
    }
}

pub fn open_path(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("路径不存在：{}", path.display()));
    }
    shell_open(&path.to_string_lossy(), false)
}

pub fn open_url(url: &str) -> Result<(), String> {
    shell_open(url, true)
}

fn shell_open(target: &str, is_url: bool) -> Result<(), String> {
    let operation = wide("open");
    let target_w = wide(target);
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            target_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize > 32 {
        Ok(())
    } else if is_url {
        Err("无法调用系统浏览器打开链接。".to_owned())
    } else {
        Err("无法打开资源管理器。".to_owned())
    }
}

pub fn appdata_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join("AppData")
        });
    base.join("CloudPier")
}

pub fn config_path() -> PathBuf {
    appdata_dir().join("config.json")
}

pub fn now_full() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn now_clock() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

pub fn format_duration(duration: Duration) -> String {
    let secs = duration.as_secs();
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

pub fn mask_secret(secret: &str) -> String {
    let chars: Vec<char> = secret.chars().collect();
    if chars.is_empty() {
        return "未设置".to_owned();
    }
    if chars.len() <= 6 {
        return "••••••".to_owned();
    }
    let prefix: String = chars.into_iter().take(6).collect();
    format!("{prefix}…")
}

pub fn redact_secret(text: &str, secret: &str) -> String {
    if secret.is_empty() {
        return text.to_owned();
    }
    text.replace(secret, &mask_secret(secret))
}

pub fn is_autostart_enabled() -> bool {
    let args = vec![
        "query".to_owned(),
        "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run".to_owned(),
        "/v".to_owned(),
        "CloudPier".to_owned(),
    ];
    run_command("reg.exe", &args, Duration::from_secs(4))
        .map(|out| out.success && out.combined().contains("CloudPier"))
        .unwrap_or(false)
}

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    if enabled {
        let exe = std::env::current_exe().map_err(|e| format!("获取程序路径失败：{e}"))?;
        let value = format!("\"{}\" --autostart", exe.display());
        let args = vec![
            "add".to_owned(),
            "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run".to_owned(),
            "/v".to_owned(),
            "CloudPier".to_owned(),
            "/t".to_owned(),
            "REG_SZ".to_owned(),
            "/d".to_owned(),
            value,
            "/f".to_owned(),
        ];
        let out = run_command("reg.exe", &args, Duration::from_secs(4))?;
        if out.success {
            Ok(())
        } else {
            Err(format!("写入开机自启失败：{}", out.combined()))
        }
    } else {
        let args = vec![
            "delete".to_owned(),
            "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run".to_owned(),
            "/v".to_owned(),
            "CloudPier".to_owned(),
            "/f".to_owned(),
        ];
        let out = run_command("reg.exe", &args, Duration::from_secs(4))?;
        if out.success
            || out.combined().contains("找不到")
            || out.combined().contains("unable to find")
        {
            Ok(())
        } else {
            Err(format!("关闭开机自启失败：{}", out.combined()))
        }
    }
}

fn dpapi_blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    }
}

pub fn dpapi_protect(plain: &str) -> Result<String, String> {
    let input = dpapi_blob(plain.as_bytes());
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &input,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err(format!(
            "DPAPI 加密失败：{}",
            std::io::Error::last_os_error()
        ));
    }
    let bytes = unsafe {
        if output.pbData.is_null() {
            Vec::new()
        } else {
            std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec()
        }
    };
    unsafe {
        if !output.pbData.is_null() {
            LocalFree(output.pbData as *mut c_void);
        }
    }
    Ok(B64.encode(bytes))
}

pub fn dpapi_unprotect(encoded: &str) -> Result<String, String> {
    let bytes = B64
        .decode(encoded.trim())
        .map_err(|_| "保存的 Token 数据格式无效。".to_owned())?;
    let input = dpapi_blob(&bytes);
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err("无法解密 Token（可能由其他 Windows 用户创建）。".to_owned());
    }
    let bytes = unsafe {
        if output.pbData.is_null() {
            Vec::new()
        } else {
            std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec()
        }
    };
    unsafe {
        if !output.pbData.is_null() {
            LocalFree(output.pbData as *mut c_void);
        }
    }
    String::from_utf8(bytes).map_err(|_| "Token 解密结果不是有效文本。".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_mask_never_reveals_full_token() {
        let token = "abcdefghijklmnop";
        let masked = mask_secret(token);
        assert_eq!(masked, "abcdef…");
        assert!(!masked.contains("ghijkl"));
    }

    #[test]
    fn dpapi_round_trip() {
        let input = "test-token-云渡-1234567890";
        let encrypted = dpapi_protect(input).expect("protect");
        assert_ne!(encrypted, input);
        assert!(!encrypted.contains(input));
        assert_eq!(dpapi_unprotect(&encrypted).expect("unprotect"), input);
    }
}
