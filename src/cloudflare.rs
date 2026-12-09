use std::fmt;
use std::time::Duration;

use serde_json::{json, Value};

use crate::config::normalize_domain;
use crate::server;

pub const API_BASE: &str = "https://api.cloudflare.com/client/v4";
pub const ACCOUNT_ID: &str = "b1912b895837f8c7688e58c4f2440c30";
pub const TUNNEL_NAME: &str = "kratg-lol";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(25);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IngressMapping {
    pub hostname: String,
    pub service: String,
    pub is_root: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatedMapping {
    pub url: String,
    pub hostname: String,
    pub replaced_existing: bool,
    pub dns_updated: bool,
}

#[derive(Debug, Clone)]
pub struct CfError {
    pub message: String,
    pub record_exists: bool,
}

impl CfError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            record_exists: false,
        }
    }
}

impl fmt::Display for CfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CfError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DnsAction {
    Created,
    Updated,
}

struct ApiTargets {
    zone_id: String,
    tunnel_id: String,
}

pub struct CloudflareClient {
    token: String,
    agent: ureq::Agent,
}

impl CloudflareClient {
    pub fn new(token: &str) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(REQUEST_TIMEOUT))
            .http_status_as_error(false)
            .build()
            .new_agent();
        Self {
            token: token.trim().to_owned(),
            agent,
        }
    }

    pub fn fetch_mappings(&self, domain: &str) -> Result<Vec<IngressMapping>, CfError> {
        self.require_token()?;
        let domain = validate_domain(domain)?;
        let targets = self.resolve_targets(&domain)?;
        let config = self.get_configuration(&targets.tunnel_id)?;
        Ok(mappings_from_config(&config, &domain))
    }

    pub fn create_mapping(
        &self,
        domain: &str,
        subdomain: &str,
        port: u16,
    ) -> Result<CreatedMapping, CfError> {
        self.require_token()?;
        let domain = validate_domain(domain)?;
        server::validate_port(port).map_err(CfError::new)?;
        let hostname = build_hostname(subdomain, &domain)?;
        let service = format!("http://127.0.0.1:{port}");

        let targets = self.resolve_targets(&domain)?;
        let mut config = self.get_configuration(&targets.tunnel_id)?;
        let replaced = {
            let ingress = ingress_mut(&mut config)?;
            insert_ingress_rule(ingress, &hostname, &service)
        };
        self.put_configuration(&targets.tunnel_id, &config)?;

        let dns_action = self.ensure_dns_record(&targets.zone_id, &hostname, &targets.tunnel_id)?;
        Ok(CreatedMapping {
            url: format!("https://{hostname}"),
            hostname,
            replaced_existing: replaced,
            dns_updated: dns_action == DnsAction::Updated,
        })
    }

    pub fn delete_mapping(&self, domain: &str, hostname: &str) -> Result<String, CfError> {
        self.require_token()?;
        let domain = validate_domain(domain)?;
        let hostname = hostname.trim().to_ascii_lowercase();
        if hostname.is_empty() {
            return Err(CfError::new("映射主机名不能为空。"));
        }
        if hostname.eq_ignore_ascii_case(&domain) {
            return Err(CfError::new(format!(
                "根域名 {hostname} 为默认映射，不允许删除。"
            )));
        }

        let targets = self.resolve_targets(&domain)?;
        let mut config = self.get_configuration(&targets.tunnel_id)?;
        {
            let ingress = ingress_mut(&mut config)?;
            remove_ingress_rule(ingress, &hostname)?;
        }
        self.put_configuration(&targets.tunnel_id, &config)?;

        match self.delete_dns_record(&targets.zone_id, &hostname) {
            Ok(()) => Ok(format!("映射 {hostname} 已删除。")),
            Err(e) => Err(CfError::new(format!(
                "已删除 Tunnel 路由，但清理 DNS 记录失败：{}",
                e.message
            ))),
        }
    }

    fn require_token(&self) -> Result<(), CfError> {
        if self.token.is_empty() {
            Err(CfError::new("请先填写 Cloudflare API Token。"))
        } else {
            Ok(())
        }
    }

    fn resolve_targets(&self, domain: &str) -> Result<ApiTargets, CfError> {
        let zone_id = self.resolve_zone_id(domain)?;
        let tunnel_id = self.resolve_tunnel_id()?;
        Ok(ApiTargets { zone_id, tunnel_id })
    }

    fn resolve_zone_id(&self, domain: &str) -> Result<String, CfError> {
        let path = format!("/zones?name={domain}");
        let body = self.request("GET", &path, None)?;
        let results = body["result"]
            .as_array()
            .ok_or_else(|| CfError::new("Cloudflare 返回的 Zone 列表格式无效。"))?;
        let zone = results
            .iter()
            .find(|entry| {
                entry["name"]
                    .as_str()
                    .map(|name| name.eq_ignore_ascii_case(domain))
                    .unwrap_or(false)
            })
            .or_else(|| results.first())
            .ok_or_else(|| {
                CfError::new(format!(
                    "未找到域名 {domain} 对应的 Zone，请确认 API Token 权限与域名配置。"
                ))
            })?;
        zone["id"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| CfError::new("Cloudflare 返回的 Zone ID 为空。"))
    }

    fn resolve_tunnel_id(&self) -> Result<String, CfError> {
        let path = format!("/accounts/{ACCOUNT_ID}/cfd_tunnel?name={TUNNEL_NAME}");
        let body = self.request("GET", &path, None)?;
        let results = body["result"]
            .as_array()
            .ok_or_else(|| CfError::new("Cloudflare 返回的 Tunnel 列表格式无效。"))?;
        let tunnel = results
            .iter()
            .find(|entry| {
                entry["name"]
                    .as_str()
                    .map(|name| name.eq_ignore_ascii_case(TUNNEL_NAME))
                    .unwrap_or(false)
            })
            .or_else(|| results.first())
            .ok_or_else(|| {
                CfError::new(format!(
                    "未找到名为 {TUNNEL_NAME} 的 Tunnel，请确认 Account ID 与 API Token 权限。"
                ))
            })?;
        tunnel["id"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| CfError::new("Cloudflare 返回的 Tunnel ID 为空。"))
    }

    fn get_configuration(&self, tunnel_id: &str) -> Result<Value, CfError> {
        let path = format!("/accounts/{ACCOUNT_ID}/cfd_tunnel/{tunnel_id}/configurations");
        let body = self.request("GET", &path, None)?;
        let result = body
            .get("result")
            .ok_or_else(|| CfError::new("Cloudflare 返回的 Tunnel 配置为空。"))?;
        if let Some(config) = result.get("config") {
            if config.is_object() {
                return Ok(config.clone());
            }
        }
        if let Some(ingress) = result.get("ingress") {
            return Ok(json!({ "ingress": ingress.clone() }));
        }
        Err(CfError::new(
            "Cloudflare 返回的 Tunnel ingress 配置格式无效。",
        ))
    }

    fn put_configuration(&self, tunnel_id: &str, config: &Value) -> Result<(), CfError> {
        let path = format!("/accounts/{ACCOUNT_ID}/cfd_tunnel/{tunnel_id}/configurations");
        let body = json!({ "config": config });
        self.request("PUT", &path, Some(&body))?;
        Ok(())
    }

    fn ensure_dns_record(
        &self,
        zone_id: &str,
        hostname: &str,
        tunnel_id: &str,
    ) -> Result<DnsAction, CfError> {
        let record = dns_record_body(hostname, tunnel_id);
        let path = format!("/zones/{zone_id}/dns_records");
        match self.request("POST", &path, Some(&record)) {
            Ok(_) => Ok(DnsAction::Created),
            Err(e) if e.record_exists => {
                let records = self.find_dns_records(zone_id, hostname)?;
                let existing = records.iter().find(|record| {
                    record["type"]
                        .as_str()
                        .map(|kind| kind.eq_ignore_ascii_case("CNAME"))
                        .unwrap_or(false)
                });
                let Some(existing) = existing else {
                    return Err(CfError::new(
                        "DNS 记录已存在，但未能查询到可更新的 CNAME 记录 ID。",
                    ));
                };
                let record_id = existing["id"]
                    .as_str()
                    .ok_or_else(|| CfError::new("现有 DNS 记录缺少 ID。"))?;
                let update_path = format!("/zones/{zone_id}/dns_records/{record_id}");
                self.request("PUT", &update_path, Some(&record))?;
                Ok(DnsAction::Updated)
            }
            Err(e) => Err(e),
        }
    }

    fn find_dns_records(&self, zone_id: &str, hostname: &str) -> Result<Vec<Value>, CfError> {
        let path = format!("/zones/{zone_id}/dns_records?name={hostname}&type=CNAME&per_page=100");
        let body = self.request("GET", &path, None)?;
        Ok(body["result"].as_array().cloned().unwrap_or_default())
    }

    fn delete_dns_record(&self, zone_id: &str, hostname: &str) -> Result<(), CfError> {
        let records = self.find_dns_records(zone_id, hostname)?;
        let record = records
            .iter()
            .find(|record| {
                record["type"]
                    .as_str()
                    .map(|kind| kind.eq_ignore_ascii_case("CNAME"))
                    .unwrap_or(false)
            })
            .ok_or_else(|| CfError::new(format!("未找到 {hostname} 对应的 CNAME 记录。")))?;
        let record_id = record["id"]
            .as_str()
            .ok_or_else(|| CfError::new("DNS 记录缺少 ID，无法删除。"))?;
        let path = format!("/zones/{zone_id}/dns_records/{record_id}");
        self.request("DELETE", &path, None)?;
        Ok(())
    }

    fn request(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, CfError> {
        let url = format!("{API_BASE}{path}");
        let auth = format!("Bearer {}", self.token);
        let empty = json!({});
        let payload = body.unwrap_or(&empty);
        let result = match method {
            "GET" => self
                .agent
                .get(&url)
                .header("Authorization", auth.as_str())
                .header("Accept", "application/json")
                .header("User-Agent", "CloudPier/1.0")
                .call(),
            "POST" => self
                .agent
                .post(&url)
                .header("Authorization", auth.as_str())
                .header("Accept", "application/json")
                .header("User-Agent", "CloudPier/1.0")
                .send_json(payload),
            "PUT" => self
                .agent
                .put(&url)
                .header("Authorization", auth.as_str())
                .header("Accept", "application/json")
                .header("User-Agent", "CloudPier/1.0")
                .send_json(payload),
            "DELETE" => self
                .agent
                .delete(&url)
                .header("Authorization", auth.as_str())
                .header("Accept", "application/json")
                .header("User-Agent", "CloudPier/1.0")
                .call(),
            _ => return Err(CfError::new(format!("不支持的 HTTP 方法：{method}"))),
        };

        let mut response = result.map_err(map_ureq_error)?;
        let status = response.status().as_u16();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| CfError::new(format!("读取 Cloudflare API 响应失败：{e}")))?;
        let parsed = if text.trim().is_empty() {
            None
        } else {
            serde_json::from_str::<Value>(&text).ok()
        };
        let status_ok = (200..300).contains(&status);
        let api_ok = parsed
            .as_ref()
            .and_then(|value| value.get("success"))
            .and_then(Value::as_bool)
            .unwrap_or(status_ok);
        if status_ok && api_ok {
            return Ok(parsed.unwrap_or_else(|| json!({"success": true, "result": null})));
        }
        Err(parse_cloudflare_error(status, parsed.as_ref(), &text))
    }
}

pub fn build_hostname(subdomain: &str, domain: &str) -> Result<String, CfError> {
    let domain = validate_domain(domain)?;
    let prefix = subdomain.trim().to_ascii_lowercase();
    if prefix.is_empty() {
        return Ok(domain);
    }
    if prefix.contains('.') {
        return Err(CfError::new(
            "子域名只填写前缀（例如 app），不要包含点或完整域名。",
        ));
    }
    if prefix.len() > 63
        || prefix.starts_with('-')
        || prefix.ends_with('-')
        || !prefix
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err(CfError::new(
            "子域名只能包含英文字母、数字和连字符，且不能以连字符开头或结尾。",
        ));
    }
    Ok(format!("{prefix}.{domain}"))
}

pub fn validate_domain(domain: &str) -> Result<String, CfError> {
    let domain = normalize_domain(domain);
    if domain.is_empty()
        || domain.len() > 253
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || domain
            .chars()
            .any(|c| !(c.is_ascii_alphanumeric() || c == '-' || c == '.'))
        || domain.split('.').any(|label| {
            label.is_empty() || label.len() > 63 || label.starts_with('-') || label.ends_with('-')
        })
    {
        return Err(CfError::new(format!("域名格式不正确：{domain}")));
    }
    Ok(domain)
}

pub fn mappings_from_config(config: &Value, domain: &str) -> Vec<IngressMapping> {
    let Some(ingress) = config.get("ingress").and_then(Value::as_array) else {
        return Vec::new();
    };
    let domain = normalize_domain(domain);
    ingress
        .iter()
        .filter_map(|rule| {
            let hostname = rule.get("hostname")?.as_str()?.trim();
            if hostname.is_empty() {
                return None;
            }
            let service = rule
                .get("service")
                .and_then(Value::as_str)
                .unwrap_or("—")
                .to_owned();
            Some(IngressMapping {
                hostname: hostname.to_owned(),
                service,
                is_root: hostname.eq_ignore_ascii_case(&domain),
            })
        })
        .collect()
}

pub fn insert_ingress_rule(ingress: &mut Vec<Value>, hostname: &str, service: &str) -> bool {
    let catchall = take_catchall(ingress);
    let new_rule = json!({
        "hostname": hostname,
        "service": service,
    });
    let existing = ingress.iter().position(|rule| {
        rule.get("hostname")
            .and_then(Value::as_str)
            .map(|value| value.eq_ignore_ascii_case(hostname))
            .unwrap_or(false)
    });
    let replaced = if let Some(index) = existing {
        ingress[index] = new_rule;
        true
    } else {
        ingress.push(new_rule);
        false
    };
    ingress.push(catchall.unwrap_or_else(default_catchall));
    replaced
}

pub fn remove_ingress_rule(ingress: &mut Vec<Value>, hostname: &str) -> Result<(), CfError> {
    let index = ingress.iter().position(|rule| {
        rule.get("hostname")
            .and_then(Value::as_str)
            .map(|value| value.eq_ignore_ascii_case(hostname))
            .unwrap_or(false)
    });
    let Some(index) = index else {
        return Err(CfError::new(format!("未找到映射 {hostname}。")));
    };
    ingress.remove(index);
    let catchall = take_catchall(ingress);
    ingress.push(catchall.unwrap_or_else(default_catchall));
    Ok(())
}

fn ingress_mut(config: &mut Value) -> Result<&mut Vec<Value>, CfError> {
    if !config.is_object() {
        *config = json!({});
    }
    let object = config
        .as_object_mut()
        .ok_or_else(|| CfError::new("Tunnel 配置格式无效。"))?;
    if !object.get("ingress").map(Value::is_array).unwrap_or(false) {
        object.insert("ingress".to_owned(), json!([]));
    }
    object
        .get_mut("ingress")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| CfError::new("Tunnel ingress 配置格式无效。"))
}

fn is_catchall(rule: &Value) -> bool {
    rule.get("service")
        .and_then(Value::as_str)
        .map(|service| service == "http_status:404")
        .unwrap_or(false)
        || rule.get("http_status").and_then(Value::as_u64) == Some(404)
}

fn default_catchall() -> Value {
    json!({ "service": "http_status:404" })
}

fn take_catchall(ingress: &mut Vec<Value>) -> Option<Value> {
    let mut found = None;
    let mut index = 0;
    while index < ingress.len() {
        if is_catchall(&ingress[index]) {
            found = Some(ingress.remove(index));
        } else {
            index += 1;
        }
    }
    found
}

fn dns_record_body(hostname: &str, tunnel_id: &str) -> Value {
    json!({
        "type": "CNAME",
        "name": hostname,
        "content": format!("{tunnel_id}.cfargotunnel.com"),
        "proxied": true,
        "ttl": 1,
    })
}

pub fn translate_cf_message(message: &str) -> String {
    let lower = message.to_ascii_lowercase();
    if lower.contains("authentication")
        || lower.contains("invalid access token")
        || lower.contains("unknown api token")
        || lower.contains("unable to authenticate")
        || lower.contains("unauthorized")
    {
        return "API Token 无效或未授权".to_owned();
    }
    if lower.contains("permission")
        || lower.contains("not authorized")
        || lower.contains("insufficient")
    {
        return "API Token 权限不足".to_owned();
    }
    if lower.contains("already exists") || lower.contains("duplicate") {
        return "DNS 记录已存在".to_owned();
    }
    if lower.contains("record not found") || lower.contains("dns record not found") {
        return "DNS 记录不存在".to_owned();
    }
    if lower.contains("could not find zone")
        || lower.contains("zone not found")
        || lower.contains("zone does not exist")
    {
        return "未找到对应域名（Zone）".to_owned();
    }
    if lower.contains("tunnel not found") || lower.contains("tunnel does not exist") {
        return "未找到 Tunnel".to_owned();
    }
    if lower.contains("invalid hostname")
        || (lower.contains("hostname") && lower.contains("invalid"))
    {
        return "主机名格式不正确".to_owned();
    }
    if lower.contains("bad request") || lower.contains("invalid request") {
        return "请求参数不正确".to_owned();
    }
    if lower.contains("not found") {
        return "请求的资源不存在".to_owned();
    }
    if lower.contains("internal server error") {
        return "Cloudflare 服务内部错误".to_owned();
    }
    if lower.contains("service unavailable") || lower.contains("temporarily unavailable") {
        return "Cloudflare 服务暂时不可用".to_owned();
    }
    if message.trim().is_empty() {
        "未知错误".to_owned()
    } else {
        format!("Cloudflare 返回错误：{message}")
    }
}

pub fn parse_cloudflare_error(status: u16, body: Option<&Value>, raw: &str) -> CfError {
    let mut message_parts = Vec::new();
    let mut code = None;
    let mut record_exists = false;

    if let Some(errors) = body
        .and_then(|value| value.get("errors"))
        .and_then(Value::as_array)
    {
        for error in errors {
            let current_code = error.get("code").and_then(Value::as_u64);
            if code.is_none() {
                code = current_code;
            }
            let raw_message = error.get("message").and_then(Value::as_str).unwrap_or("");
            let lower = raw_message.to_ascii_lowercase();
            if current_code == Some(81057)
                || lower.contains("already exists")
                || lower.contains("duplicate")
            {
                record_exists = true;
            }
            let translated = translate_cf_message(raw_message);
            if !translated.is_empty() && !message_parts.contains(&translated) {
                message_parts.push(translated);
            }
        }
    }

    let hint = match status {
        400 => "请求参数不正确",
        401 => "API Token 无效或未授权",
        403 => "API Token 权限不足",
        404 => "请求的资源不存在",
        429 => "请求过于频繁，请稍后重试",
        500..=599 => "Cloudflare 服务暂时不可用",
        _ if raw.trim().is_empty() => "Cloudflare API 请求失败",
        _ => "Cloudflare API 请求失败",
    };
    if message_parts.is_empty() {
        message_parts.push(hint.to_owned());
    }
    let detail = message_parts.join("；");
    let suffix = match code {
        Some(code) => format!("（错误码 {code}）"),
        None => format!("（HTTP {status}）"),
    };
    CfError {
        message: format!("Cloudflare API：{detail}{suffix}"),
        record_exists,
    }
}

fn map_ureq_error(error: ureq::Error) -> CfError {
    let message = match error {
        ureq::Error::Timeout(_) => "连接 Cloudflare API 超时，请检查网络后重试。".to_owned(),
        ureq::Error::HostNotFound => "无法解析 Cloudflare API 域名，请检查网络。".to_owned(),
        ureq::Error::Io(e) => format!("无法连接 Cloudflare API：{e}"),
        ureq::Error::Tls(e) => format!("Cloudflare API TLS 连接失败：{e}"),
        ureq::Error::Json(e) => format!("Cloudflare API 响应解析失败：{e}"),
        other => format!("Cloudflare API 请求失败：{other}"),
    };
    CfError::new(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_hostname_from_prefix_or_root() {
        assert_eq!(build_hostname("app", "kratg.lol").unwrap(), "app.kratg.lol");
        assert_eq!(build_hostname("", "kratg.lol").unwrap(), "kratg.lol");
        assert_eq!(
            build_hostname("api-v2", "kratg.lol").unwrap(),
            "api-v2.kratg.lol"
        );
        assert!(build_hostname("app.example", "kratg.lol").is_err());
        assert!(build_hostname("-bad", "kratg.lol").is_err());
        assert!(build_hostname("bad_", "kratg.lol").is_err());
    }

    #[test]
    fn builds_api_paths() {
        assert_eq!(
            format!("{API_BASE}/zones?name={}", "kratg.lol"),
            "https://api.cloudflare.com/client/v4/zones?name=kratg.lol"
        );
        assert_eq!(
            format!("/accounts/{ACCOUNT_ID}/cfd_tunnel?name={TUNNEL_NAME}"),
            "/accounts/b1912b895837f8c7688e58c4f2440c30/cfd_tunnel?name=kratg-lol"
        );
        assert_eq!(
            dns_record_body("app.kratg.lol", "9737bf24-2735-458c-a276-9706062233a7"),
            json!({
                "type": "CNAME",
                "name": "app.kratg.lol",
                "content": "9737bf24-2735-458c-a276-9706062233a7.cfargotunnel.com",
                "proxied": true,
                "ttl": 1
            })
        );
    }

    #[test]
    fn inserts_and_replaces_ingress_before_catchall() {
        let mut ingress = vec![
            json!({"hostname":"kratg.lol","service":"http://127.0.0.1:8787"}),
            json!({"service":"http_status:404"}),
        ];
        let replaced = insert_ingress_rule(&mut ingress, "app.kratg.lol", "http://127.0.0.1:8787");
        assert!(!replaced);
        assert_eq!(ingress.len(), 3);
        assert_eq!(ingress[0]["hostname"], "kratg.lol");
        assert_eq!(ingress[1]["hostname"], "app.kratg.lol");
        assert_eq!(ingress[2]["service"], "http_status:404");

        let replaced = insert_ingress_rule(&mut ingress, "APP.kratg.lol", "http://127.0.0.1:9000");
        assert!(replaced);
        assert_eq!(ingress.len(), 3);
        assert_eq!(ingress[1]["service"], "http://127.0.0.1:9000");
        assert_eq!(ingress[2]["service"], "http_status:404");
    }

    #[test]
    fn removes_ingress_and_keeps_catchall_last() {
        let mut ingress = vec![
            json!({"hostname":"kratg.lol","service":"http://127.0.0.1:8787"}),
            json!({"service":"http_status:404"}),
            json!({"hostname":"app.kratg.lol","service":"http://127.0.0.1:8787"}),
        ];
        remove_ingress_rule(&mut ingress, "app.kratg.lol").unwrap();
        assert_eq!(ingress.len(), 2);
        assert_eq!(ingress[1]["service"], "http_status:404");
        assert!(remove_ingress_rule(&mut ingress, "missing.kratg.lol").is_err());
    }

    #[test]
    fn parses_mappings_and_marks_root() {
        let config = json!({
            "ingress": [
                {"hostname":"kratg.lol","service":"http://127.0.0.1:8787"},
                {"hostname":"app.kratg.lol","service":"http://127.0.0.1:8787"},
                {"service":"http_status:404"}
            ]
        });
        let mappings = mappings_from_config(&config, "kratg.lol");
        assert_eq!(mappings.len(), 2);
        assert!(mappings[0].is_root);
        assert!(!mappings[1].is_root);
    }

    #[test]
    fn translates_and_flags_cloudflare_errors() {
        let body = json!({
            "success": false,
            "errors": [{
                "code": 81057,
                "message": "An A, AAAA, or CNAME record with that host already exists."
            }]
        });
        let error = parse_cloudflare_error(400, Some(&body), "");
        assert!(error.record_exists);
        assert!(error.message.contains("DNS 记录已存在"));
        assert!(!error.message.contains("already exists"));

        let body = json!({
            "success": false,
            "errors": [{"code": 10000, "message": "Authentication error"}]
        });
        let error = parse_cloudflare_error(401, Some(&body), "");
        assert!(error.message.contains("API Token 无效或未授权"));
        assert!(!error.message.contains("Authentication error"));

        let body = json!({
            "success": false,
            "errors": [{"code": 9109, "message": "Invalid access token"}]
        });
        let error = parse_cloudflare_error(401, Some(&body), "");
        assert!(error.message.contains("API Token 无效或未授权"));
        assert!(error.message.contains("9109"));
        assert!(!error.message.contains("Invalid access token"));
    }

    #[test]
    fn token_is_redacted_from_error_text() {
        let token = "cf-api-secret-token-1234567890";
        let text = format!("Authorization: Bearer {token}");
        let safe = crate::platform::redact_secret(&text, token);
        assert!(!safe.contains(token));
        assert!(safe.contains("cf-api…"));
    }
}
