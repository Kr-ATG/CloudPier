use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use chrono::Local;
use serde_json::json;

const MAX_REQUEST_BYTES: usize = 8 * 1024;

#[derive(Debug, Clone)]
pub struct RequestSummary {
    pub method: String,
    pub path: String,
    pub time: String,
}

#[derive(Debug, Clone)]
pub struct ServerSnapshot {
    pub running: bool,
    pub port: u16,
    pub requests: u64,
    pub last_request: Option<RequestSummary>,
    pub uptime: Option<Duration>,
    pub last_error: Option<String>,
}

struct ServerState {
    running: AtomicBool,
    port: AtomicU16,
    requests: AtomicU64,
    last_request: Mutex<Option<RequestSummary>>,
    started_at: Mutex<Option<Instant>>,
    last_error: Mutex<Option<String>>,
}

impl ServerState {
    fn new() -> Self {
        Self {
            running: AtomicBool::new(false),
            port: AtomicU16::new(8787),
            requests: AtomicU64::new(0),
            last_request: Mutex::new(None),
            started_at: Mutex::new(None),
            last_error: Mutex::new(None),
        }
    }

    fn record(&self, method: &str, path: &str) {
        self.requests.fetch_add(1, Ordering::Relaxed);
        let summary = RequestSummary {
            method: method.to_owned(),
            path: truncate_path(path),
            time: Local::now().format("%H:%M:%S").to_string(),
        };
        *self.last_request.lock().unwrap_or_else(|e| e.into_inner()) = Some(summary);
    }
}

pub struct LocalServer {
    state: Arc<ServerState>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl Default for LocalServer {
    fn default() -> Self {
        Self {
            state: Arc::new(ServerState::new()),
            thread: Mutex::new(None),
        }
    }
}

impl LocalServer {
    pub fn is_running(&self) -> bool {
        self.state.running.load(Ordering::Relaxed)
    }

    pub fn start(&self, port: u16) -> Result<(), String> {
        validate_port(port)?;
        if self.is_running() {
            return Err("本地服务已在运行。".to_owned());
        }
        if self
            .thread
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
        {
            // Reap a thread that is just about to exit.
            self.stop()?;
        }

        let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| {
            if e.kind() == std::io::ErrorKind::AddrInUse {
                format!("端口 {port} 已被占用，请更换端口后重试。")
            } else {
                format!("无法监听 127.0.0.1:{port}：{e}")
            }
        })?;
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("设置监听模式失败：{e}"))?;

        self.state.port.store(port, Ordering::Relaxed);
        self.state.requests.store(0, Ordering::Relaxed);
        *self
            .state
            .last_request
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        *self
            .state
            .last_error
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        *self
            .state
            .started_at
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        self.state.running.store(true, Ordering::SeqCst);

        let state = Arc::clone(&self.state);
        let handle = thread::Builder::new()
            .name("cloudpier-http".to_owned())
            .spawn(move || {
                while state.running.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let _ = handle_connection(stream, &state);
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(25));
                        }
                        Err(e) => {
                            *state.last_error.lock().unwrap_or_else(|p| p.into_inner()) =
                                Some(format!("监听请求失败：{e}"));
                            thread::sleep(Duration::from_millis(200));
                        }
                    }
                }
            })
            .map_err(|e| {
                self.state.running.store(false, Ordering::SeqCst);
                format!("启动本地服务线程失败：{e}")
            })?;

        *self.thread.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle);
        Ok(())
    }

    pub fn stop(&self) -> Result<(), String> {
        if !self.state.running.swap(false, Ordering::SeqCst) {
            return Ok(());
        }
        if let Some(handle) = self.thread.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = handle.join();
        }
        *self
            .state
            .started_at
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = None;
        Ok(())
    }

    pub fn snapshot(&self) -> ServerSnapshot {
        let last_request = self
            .state
            .last_request
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let started = *self
            .state
            .started_at
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let last_error = self
            .state
            .last_error
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        ServerSnapshot {
            running: self.state.running.load(Ordering::Relaxed),
            port: self.state.port.load(Ordering::Relaxed),
            requests: self.state.requests.load(Ordering::Relaxed),
            last_request,
            uptime: if self.state.running.load(Ordering::Relaxed) {
                started.map(|t| t.elapsed())
            } else {
                None
            },
            last_error,
        }
    }
}

impl Drop for LocalServer {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

pub fn validate_port(port: u16) -> Result<(), String> {
    if (1..=65535).contains(&port) {
        Ok(())
    } else {
        Err("端口必须在 1–65535 之间。".to_owned())
    }
}

pub fn validate_port_str(input: &str) -> Result<u16, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("请输入端口号。".to_owned());
    }
    let port: u16 = trimmed
        .parse()
        .map_err(|_| "端口必须是 1–65535 之间的整数。".to_owned())?;
    validate_port(port)?;
    Ok(port)
}

pub fn port_available(port: u16) -> bool {
    if validate_port(port).is_err() {
        return false;
    }
    TcpListener::bind(("127.0.0.1", port)).is_ok()
}

fn truncate_path(path: &str) -> String {
    let mut value: String = path.chars().take(140).collect();
    if path.chars().count() > 140 {
        value.push('…');
    }
    value
}

fn handle_connection(mut stream: TcpStream, state: &ServerState) -> Result<(), String> {
    let peer_ip = stream
        .peer_addr()
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "未知".to_owned());
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));

    let mut buf = vec![0u8; MAX_REQUEST_BYTES];
    let read = stream
        .read(&mut buf)
        .map_err(|e| format!("读取请求失败：{e}"))?;
    if read == 0 {
        return Ok(());
    }
    let request = String::from_utf8_lossy(&buf[..read]);
    let first_line = request.lines().next().unwrap_or_default();
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or_default();
    let target = parts.next().unwrap_or_default();
    if method.is_empty() || target.is_empty() {
        let body = "bad request";
        return write_response(
            &mut stream,
            "400 Bad Request",
            "text/plain; charset=utf-8",
            body.as_bytes(),
        );
    }

    let client_ip = forwarded_client_ip(&request, &peer_ip);
    let path = target.split('?').next().unwrap_or("/");
    state.record(method, path);

    if method != "GET" {
        return write_response(
            &mut stream,
            "405 Method Not Allowed",
            "text/plain; charset=utf-8",
            "只支持 GET 请求。\n".as_bytes(),
        );
    }

    match path {
        "/" | "/index.html" => {
            let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
            let port = state.port.load(Ordering::Relaxed);
            let page = render_index_page(
                &now,
                &client_ip,
                port,
                state.requests.load(Ordering::Relaxed),
            );
            write_response(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                page.as_bytes(),
            )
        }
        "/api/status" => {
            let payload = json!({
                "ok": true,
                "service": "CloudPier 云渡",
                "status": "online",
                "port": state.port.load(Ordering::Relaxed),
                "time": Local::now().to_rfc3339(),
                "client_ip": client_ip,
                "requests": state.requests.load(Ordering::Relaxed),
            });
            let body = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_owned());
            write_response(
                &mut stream,
                "200 OK",
                "application/json; charset=utf-8",
                body.as_bytes(),
            )
        }
        "/favicon.ico" => write_response(&mut stream, "204 No Content", "image/x-icon", &[]),
        _ => {
            let body = "404 Not Found — CloudPier 本地服务\n";
            write_response(
                &mut stream,
                "404 Not Found",
                "text/plain; charset=utf-8",
                body.as_bytes(),
            )
        }
    }
}

fn write_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> Result<(), String> {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nServer: CloudPier\r\nX-Content-Type-Options: nosniff\r\n\r\n",
        body.len()
    );
    stream
        .write_all(header.as_bytes())
        .and_then(|_| stream.write_all(body))
        .and_then(|_| stream.flush())
        .map_err(|e| format!("写入响应失败：{e}"))
}

fn render_index_page(now: &str, client_ip: &str, port: u16, requests: u64) -> String {
    INDEX_HTML
        .replace("__TIME__", now)
        .replace("__CLIENT_IP__", &html_escape(client_ip))
        .replace("__PORT__", &port.to_string())
        .replace("__REQUESTS__", &requests.to_string())
}

fn forwarded_client_ip(request: &str, peer: &str) -> String {
    for line in request.lines().skip(1) {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        if name.eq_ignore_ascii_case("cf-connecting-ip")
            || name.eq_ignore_ascii_case("x-forwarded-for")
        {
            let value = value.split(',').next().unwrap_or(value).trim();
            if !value.is_empty() {
                return value.chars().filter(|c| !c.is_control()).take(64).collect();
            }
        }
    }
    peer.to_owned()
}

fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

const INDEX_HTML: &str = r##"<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>CloudPier 云渡 · 本地服务已上线</title>
<style>
  :root { color-scheme: dark; --bg:#1b1c20; --panel:#212227; --card:#26272d; --border:#36373e; --text:#ededf0; --muted:#a0a1a9; --accent:#ededef; }
  * { box-sizing:border-box; }
  html,body { margin:0; min-height:100%; }
  body { background: radial-gradient(900px 500px at 75% -10%, #2a2b32 0, transparent 60%), var(--bg); color:var(--text); font-family:"Segoe UI","Microsoft YaHei UI","Microsoft YaHei",sans-serif; -webkit-font-smoothing:antialiased; }
  .wrap { max-width: 880px; margin: 0 auto; padding: 38px 28px 30px; }
  header { display:flex; align-items:center; justify-content:space-between; padding-bottom:24px; border-bottom:1px solid #2d2e34; }
  .brand { display:flex; gap:12px; align-items:center; font-size:15px; letter-spacing:.2px; }
  .brand small { color:var(--muted); font-size:12px; margin-left:4px; font-weight:400; }
  .mark { width:38px; height:38px; border:1px solid var(--border); border-radius:12px; display:grid; place-items:center; background:#202127; }
  .mark svg { width:23px; height:23px; }
  .pill { display:inline-flex; align-items:center; gap:8px; border:1px solid #3c3d45; color:#dfe0e4; background:#24252b; border-radius:999px; padding:8px 13px; font-size:12px; }
  .dot { width:7px; height:7px; border-radius:50%; background:#9db8a8; box-shadow:0 0 0 4px rgba(157,184,168,.10); }
  main { padding: 76px 0 70px; }
  .eyebrow { font-size:11px; letter-spacing:.22em; color:var(--muted); text-transform:uppercase; margin-bottom:16px; }
  h1 { font-size: clamp(34px, 6vw, 54px); line-height:1.08; letter-spacing:-.035em; font-weight:600; margin:0 0 18px; }
  .lead { color:var(--muted); font-size:15px; line-height:1.8; max-width:580px; margin:0 0 30px; }
  .address { display:inline-flex; align-items:center; gap:10px; border:1px solid var(--border); background:var(--card); border-radius:12px; padding:13px 16px; font-family:"Cascadia Mono","Consolas",monospace; font-size:13px; color:#e7e7ea; }
  .address span { color:var(--muted); font-family:"Segoe UI","Microsoft YaHei UI",sans-serif; font-size:11px; border-left:1px solid var(--border); padding-left:10px; }
  .grid { display:grid; grid-template-columns:repeat(3,1fr); gap:12px; margin-top:34px; }
  .card { background:var(--card); border:1px solid var(--border); border-radius:16px; padding:18px; min-width:0; }
  .card label { display:block; color:var(--muted); font-size:11px; margin-bottom:12px; letter-spacing:.04em; }
  .card strong { font-size:15px; font-weight:500; font-variant-numeric: tabular-nums; overflow-wrap:anywhere; }
  .endpoint { margin-top:12px; display:flex; align-items:center; justify-content:space-between; gap:16px; background:var(--panel); border:1px solid #303138; border-radius:16px; padding:18px 20px; }
  .endpoint label { display:block; color:var(--muted); font-size:11px; margin-bottom:8px; }
  .endpoint code { font-family:"Cascadia Mono","Consolas",monospace; font-size:13px; color:#e7e7ea; }
  .endpoint a { color:var(--text); text-decoration:none; border:1px solid var(--border); background:var(--card); border-radius:10px; padding:9px 13px; font-size:12px; white-space:nowrap; }
  .endpoint a:hover { background:#2d2e35; }
  footer { display:flex; align-items:center; justify-content:space-between; border-top:1px solid #2d2e34; padding-top:22px; color:var(--muted); font-size:11px; }
  @media (max-width:640px) { .wrap{padding:24px 18px;} main{padding:52px 0;} .grid{grid-template-columns:1fr;} .endpoint{align-items:flex-start; flex-direction:column;} footer{gap:8px; flex-wrap:wrap;} }
</style>
</head>
<body>
<div class="wrap">
  <header>
    <div class="brand">
      <span class="mark" aria-hidden="true">
        <svg viewBox="0 0 24 24" fill="none"><path d="M7.2 16.6h9.3a3.3 3.3 0 0 0 .3-6.6 5.1 5.1 0 0 0-9.7-1.2 3.9 3.9 0 0 0 .1 7.8Z" stroke="#ededf0" stroke-width="1.5" stroke-linejoin="round"/><path d="M5 20h14" stroke="#a0a1a9" stroke-width="1.3" stroke-linecap="round"/></svg>
      </span>
      <span>CloudPier <small>云渡</small></span>
    </div>
    <span class="pill"><span class="dot"></span>本地服务运行中</span>
  </header>
  <main>
    <div class="eyebrow">Local Service / Online</div>
    <h1>本地服务已上线</h1>
    <p class="lead">CloudPier 正在本机监听请求。将 Cloudflare Tunnel 指向这个端口，即可通过你的自有域名安全访问此页面。</p>
    <div class="address">http://127.0.0.1:__PORT__ <span>仅绑定本机回环地址</span></div>
    <div class="grid">
      <div class="card"><label>当前时间</label><strong id="clock">__TIME__</strong></div>
      <div class="card"><label>客户端 IP</label><strong>__CLIENT_IP__</strong></div>
      <div class="card"><label>请求计数</label><strong>__REQUESTS__</strong></div>
    </div>
    <div class="endpoint">
      <div><label>JSON 状态端点</label><code>GET /api/status</code></div>
      <a href="/api/status" target="_blank" rel="noreferrer">查看 JSON →</a>
    </div>
  </main>
  <footer><span>CloudPier 云渡 · 原生 Windows 本地服务</span><span>Powered by Rust + egui</span></footer>
</div>
<script>
  const pad = n => String(n).padStart(2, '0');
  function tick() {
    const d = new Date();
    document.getElementById('clock').textContent =
      `${d.getFullYear()}-${pad(d.getMonth()+1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
  }
  tick();
  setInterval(tick, 1000);
</script>
</body>
</html>"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_port_range() {
        assert_eq!(validate_port_str("8787").unwrap(), 8787);
        assert_eq!(validate_port_str(" 1 ").unwrap(), 1);
        assert_eq!(validate_port_str("65535").unwrap(), 65535);
        assert!(validate_port_str("0").is_err());
        assert!(validate_port_str("65536").is_err());
        assert!(validate_port_str("abc").is_err());
        assert!(validate_port_str("").is_err());
    }

    #[test]
    fn rejects_occupied_port() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(!port_available(port));
    }

    #[test]
    fn landing_page_contains_brand_and_endpoint() {
        let page = render_index_page("2026-12-09 21:00:00", "127.0.0.1", 8787, 3);
        assert!(page.contains("CloudPier"));
        assert!(page.contains("本地服务已上线"));
        assert!(page.contains("/api/status"));
        assert!(page.contains("8787"));
        assert!(!page.contains("__PORT__"));
    }
}
