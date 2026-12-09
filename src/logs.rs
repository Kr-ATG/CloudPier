use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::platform;

const MAX_ENTRIES: usize = 1_500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Success,
    Warn,
    Error,
}

impl LogLevel {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Success => " OK ",
            Self::Warn => "WARN",
            Self::Error => "ERR ",
        }
    }
}

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub time: String,
    pub level: LogLevel,
    pub scope: String,
    pub message: String,
}

impl LogEntry {
    pub fn line(&self) -> String {
        format!(
            "{}  {}  [{}] {}",
            self.time,
            self.level.tag(),
            self.scope,
            self.message
        )
    }
}

#[derive(Debug)]
pub struct AppLogger {
    entries: Mutex<Vec<LogEntry>>,
}

impl Default for AppLogger {
    fn default() -> Self {
        Self {
            entries: Mutex::new(Vec::new()),
        }
    }
}

impl AppLogger {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn push(&self, level: LogLevel, scope: impl Into<String>, message: impl Into<String>) {
        let entry = LogEntry {
            time: platform::now_full(),
            level,
            scope: scope.into(),
            message: message.into(),
        };
        let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        entries.push(entry);
        let overflow = entries.len().saturating_sub(MAX_ENTRIES);
        if overflow > 0 {
            entries.drain(0..overflow);
        }
    }

    pub fn info(&self, scope: impl Into<String>, message: impl Into<String>) {
        self.push(LogLevel::Info, scope, message);
    }

    pub fn success(&self, scope: impl Into<String>, message: impl Into<String>) {
        self.push(LogLevel::Success, scope, message);
    }

    pub fn warn(&self, scope: impl Into<String>, message: impl Into<String>) {
        self.push(LogLevel::Warn, scope, message);
    }

    pub fn error(&self, scope: impl Into<String>, message: impl Into<String>) {
        self.push(LogLevel::Error, scope, message);
    }

    pub fn recent(&self, count: usize) -> Vec<LogEntry> {
        let entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        let start = entries.len().saturating_sub(count);
        entries[start..].to_vec()
    }

    pub fn all(&self) -> Vec<LogEntry> {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn clear(&self) {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    pub fn export_text(&self) -> String {
        self.all()
            .iter()
            .map(LogEntry::line)
            .collect::<Vec<_>>()
            .join("\r\n")
    }
}

#[derive(Debug, Clone, Default)]
pub struct CloudflaredEvents {
    pub text: String,
    pub error: Option<String>,
    pub fetched_at: Option<String>,
}

impl CloudflaredEvents {
    pub fn empty() -> Self {
        Self {
            text: String::new(),
            error: None,
            fetched_at: None,
        }
    }
}

pub fn fetch_cloudflared_events() -> Result<String, String> {
    let args = vec![
        "qe".to_owned(),
        "Application".to_owned(),
        "/q:*[System[Provider[@Name='Cloudflared']]]".to_owned(),
        "/c:80".to_owned(),
        "/rd:true".to_owned(),
        "/f:text".to_owned(),
    ];
    let out = platform::run_command("wevtutil.exe", &args, Duration::from_secs(10))
        .map_err(|e| format!("读取 Cloudflared 事件日志失败：{e}"))?;

    if out.timed_out {
        return Err("读取 Cloudflared 事件日志超时，请稍后刷新。".to_owned());
    }
    if !out.success {
        let detail = out.combined();
        let hint = if detail.contains("5") && (detail.contains("拒绝") || detail.contains("Access"))
        {
            "（可能需要管理员权限）"
        } else {
            ""
        };
        return Err(format!(
            "读取 Cloudflared 事件日志失败{hint}：{}",
            if detail.is_empty() {
                format!("wevtutil 退出码 {:?}", out.code)
            } else {
                detail
            }
        ));
    }

    let text = out.combined();
    if text.trim().is_empty() {
        Ok("暂无 Cloudflared 事件日志。服务产生日志后会显示在这里。".to_owned())
    } else {
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logger_keeps_latest_entries_and_clears() {
        let logger = AppLogger::new();
        for i in 0..5 {
            logger.info("测试", format!("第 {i} 条"));
        }
        assert_eq!(logger.all().len(), 5);
        let recent = logger.recent(2);
        assert_eq!(recent.len(), 2);
        assert!(recent[1].message.contains("第 4 条"));
        logger.clear();
        assert!(logger.all().is_empty());
    }
}
