use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

use crate::platform;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Dark,
    Light,
    #[default]
    System,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "深色",
            Self::Light => "浅色",
            Self::System => "跟随系统",
        }
    }

    pub fn all() -> [Self; 3] {
        [Self::Dark, Self::Light, Self::System]
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub domain: String,
    pub port: u16,
    pub theme: ThemeMode,
    /// Start the embedded HTTP service when the application launches.
    pub start_local_on_launch: bool,
    /// Hide the main window to the system tray when the window is closed.
    pub minimize_to_tray: bool,
    pub proxy_enabled: bool,
    pub proxy_url: String,
    /// Plaintext Tunnel token lives in memory only and is never serialized.
    #[serde(skip)]
    pub token: String,
    /// DPAPI-protected Tunnel token, base64 encoded.
    #[serde(rename = "token_protected", skip_serializing_if = "Option::is_none")]
    pub token_protected: Option<String>,
    /// Plaintext Cloudflare API token lives in memory only and is never serialized.
    #[serde(skip)]
    pub api_token: String,
    /// DPAPI-protected Cloudflare API token, base64 encoded.
    #[serde(
        rename = "api_token_protected",
        skip_serializing_if = "Option::is_none"
    )]
    pub api_token_protected: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            domain: "kratg.lol".to_owned(),
            port: 8787,
            theme: ThemeMode::System,
            start_local_on_launch: true,
            minimize_to_tray: true,
            proxy_enabled: false,
            proxy_url: "http://127.0.0.1:7890".to_owned(),
            token: String::new(),
            token_protected: None,
            api_token: String::new(),
            api_token_protected: None,
        }
    }
}

impl Config {
    pub fn load() -> (Self, Option<String>) {
        Self::load_from(&platform::config_path())
    }

    pub fn load_from(path: &Path) -> (Self, Option<String>) {
        let raw = match fs::read_to_string(path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return (Self::default(), None);
            }
            Err(e) => {
                return (
                    Self::default(),
                    Some(format!("读取配置失败，已使用默认配置：{e}")),
                );
            }
        };

        let mut config: Config = match serde_json::from_str(&raw) {
            Ok(config) => config,
            Err(e) => {
                return (
                    Self::default(),
                    Some(format!("配置文件格式无效，已使用默认配置：{e}")),
                );
            }
        };

        let mut warnings = Vec::new();
        if let Some(protected) = config.token_protected.as_deref() {
            match platform::dpapi_unprotect(protected) {
                Ok(token) => config.token = token,
                Err(e) => {
                    warnings.push(format!("{e} 请重新输入 Tunnel Token。"));
                    config.token.clear();
                }
            }
        }
        if let Some(protected) = config.api_token_protected.as_deref() {
            match platform::dpapi_unprotect(protected) {
                Ok(token) => config.api_token = token,
                Err(e) => {
                    warnings.push(format!("{e} 请重新输入 Cloudflare API Token。"));
                    config.api_token.clear();
                }
            }
        }

        config.normalize();
        let warning = if warnings.is_empty() {
            None
        } else {
            Some(warnings.join(" "))
        };
        (config, warning)
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&platform::config_path())
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        let mut stored = self.clone();
        if stored.token.trim().is_empty() {
            stored.token_protected = None;
        } else {
            stored.token_protected =
                Some(platform::dpapi_protect(&stored.token).map_err(|e| e.to_string())?);
        }
        if stored.api_token.trim().is_empty() {
            stored.api_token_protected = None;
        } else {
            stored.api_token_protected =
                Some(platform::dpapi_protect(&stored.api_token).map_err(|e| e.to_string())?);
        }

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("创建配置目录失败（{}）：{e}", parent.display()))?;
        }

        let json =
            serde_json::to_string_pretty(&stored).map_err(|e| format!("序列化配置失败：{e}"))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json).map_err(|e| format!("写入配置失败：{e}"))?;

        if path.exists() {
            let _ = fs::remove_file(path);
        }
        fs::rename(&tmp, path).map_err(|e| format!("保存配置失败：{e}"))?;
        Ok(())
    }

    pub fn normalize(&mut self) {
        self.domain = normalize_domain(&self.domain);
        if self.port == 0 {
            self.port = 8787;
        }
        if self.proxy_url.trim().is_empty() {
            self.proxy_url = "http://127.0.0.1:7890".to_owned();
        }
    }

    pub fn domain(&self) -> String {
        normalize_domain(&self.domain)
    }

    pub fn public_url(&self) -> String {
        format!("https://{}", self.domain())
    }

    pub fn masked_token(&self) -> String {
        platform::mask_secret(self.token.trim())
    }

    pub fn masked_api_token(&self) -> String {
        platform::mask_secret(self.api_token.trim())
    }
}

pub fn normalize_domain(domain: &str) -> String {
    let mut value = domain.trim().to_ascii_lowercase();
    for prefix in ["https://", "http://"] {
        if let Some(rest) = value.strip_prefix(prefix) {
            value = rest.to_owned();
            break;
        }
    }
    while value.ends_with('/') {
        value.pop();
    }
    if value.is_empty() {
        "kratg.lol".to_owned()
    } else {
        value
    }
}

pub fn redact(token: &str, text: &str) -> String {
    platform::redact_secret(text, token.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_product_requirements() {
        let c = Config::default();
        assert_eq!(c.domain, "kratg.lol");
        assert_eq!(c.port, 8787);
        assert_eq!(c.theme, ThemeMode::System);
        assert!(c.start_local_on_launch);
        assert!(c.minimize_to_tray);
        assert!(!c.proxy_enabled);
        assert_eq!(c.proxy_url, "http://127.0.0.1:7890");
        assert!(c.api_token.is_empty());
        assert!(c.api_token_protected.is_none());
    }

    #[test]
    fn serialization_never_contains_plaintext_token() {
        let mut c = Config::default();
        c.token = "plain-token-must-never-hit-disk-1234567890".to_owned();
        c.token_protected = Some("opaque-dpapi-ciphertext".to_owned());
        c.api_token = "plain-api-token-must-never-hit-disk-0987654321".to_owned();
        c.api_token_protected = Some("opaque-api-dpapi-ciphertext".to_owned());
        let json = serde_json::to_string_pretty(&c).unwrap();
        assert!(!json.contains(&c.token));
        assert!(!json.contains(&c.api_token));
        assert!(json.contains("token_protected"));
        assert!(json.contains("opaque-dpapi-ciphertext"));
        assert!(json.contains("api_token_protected"));
        assert!(json.contains("opaque-api-dpapi-ciphertext"));
    }

    #[test]
    fn token_is_masked_to_six_chars() {
        let mut c = Config::default();
        c.token = "1234567890abcdef".to_owned();
        assert_eq!(c.masked_token(), "123456…");
        c.api_token = "abcdef1234567890".to_owned();
        assert_eq!(c.masked_api_token(), "abcdef…");
        c.token = "short".to_owned();
        assert_eq!(c.masked_token(), "••••••");
        c.token.clear();
        assert_eq!(c.masked_token(), "未设置");
        c.api_token.clear();
        assert_eq!(c.masked_api_token(), "未设置");
    }

    #[test]
    fn missing_fields_use_defaults() {
        let c: Config = serde_json::from_str(r#"{"domain":"example.com"}"#).unwrap();
        assert_eq!(c.domain, "example.com");
        assert_eq!(c.port, 8787);
        assert!(c.start_local_on_launch);
        assert!(c.minimize_to_tray);
        assert!(c.api_token.is_empty());
        assert!(c.api_token_protected.is_none());
    }

    #[test]
    fn domain_normalization_handles_scheme_and_slash() {
        assert_eq!(normalize_domain(" HTTPS://Kratg.LOL/ "), "kratg.lol");
        assert_eq!(normalize_domain(""), "kratg.lol");
    }

    #[test]
    fn config_round_trip_uses_dpapi_on_disk() {
        let dir = std::env::temp_dir().join(format!(
            "CloudPier-test-{}-{}",
            std::process::id(),
            chrono::Local::now()
                .timestamp_nanos_opt()
                .unwrap_or_default()
        ));
        let path = dir.join("config.json");
        let mut c = Config::default();
        c.token = "round-trip-secret-token-42".to_owned();
        c.api_token = "round-trip-api-token-84".to_owned();
        c.domain = "demo.example.com".to_owned();
        c.port = 9312;
        c.save_to(&path).unwrap();

        let raw = fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("round-trip-secret-token-42"));
        assert!(!raw.contains("round-trip-api-token-84"));
        assert!(raw.contains("token_protected"));
        assert!(raw.contains("api_token_protected"));

        let (loaded, warning) = Config::load_from(&path);
        assert!(warning.is_none());
        assert_eq!(loaded.token, "round-trip-secret-token-42");
        assert_eq!(loaded.api_token, "round-trip-api-token-84");
        assert_eq!(loaded.domain, "demo.example.com");
        assert_eq!(loaded.port, 9312);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn clearing_tokens_removes_protected_fields() {
        let dir = std::env::temp_dir().join(format!(
            "CloudPier-clear-test-{}-{}",
            std::process::id(),
            chrono::Local::now()
                .timestamp_nanos_opt()
                .unwrap_or_default()
        ));
        let path = dir.join("config.json");
        let mut c = Config::default();
        c.token = "old-tunnel-token".to_owned();
        c.api_token = "old-api-token".to_owned();
        c.save_to(&path).unwrap();

        c.token.clear();
        c.api_token.clear();
        c.save_to(&path).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("token_protected"));
        assert!(!raw.contains("api_token_protected"));
        assert!(!raw.contains("old-tunnel-token"));
        assert!(!raw.contains("old-api-token"));

        let _ = fs::remove_dir_all(dir);
    }
}
