// 移动端远程工作台 HTTP 桥接服务（配合 frp / Cloudflare Tunnel 方案 B 使用）
// 默认监听 127.0.0.1:60020，所有 /api/mobile/* 接口均强制校验 Bearer Token。
// 配置文件保存在 app_data_dir()/mobile-bridge.json（含自动生成的随机 Token）。

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use futures_core::Stream;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::pin::Pin;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll};
use tauri::{AppHandle, Manager};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::mpsc;

pub const DEFAULT_MOBILE_PORT: u16 = 60020;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileBridgeConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default)]
    pub token: String,
    #[serde(default = "default_tunnel_mode")]
    pub tunnel_mode: String, // "named" (固定隧道，默认) | "quick" (临时隧道)
    #[serde(default)]
    pub tunnel_token: String,
    #[serde(default)]
    pub fixed_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolNotification {
    pub id: u64,
    pub tool: String,
    pub title: String,
    pub message: String,
    pub status: String, // "success" | "error" | "warning" | "info"
    pub detail: Option<Value>,
    pub timestamp_ms: i64,
    pub acked: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileBridgeStatus {
    pub enabled: bool,
    pub port: u16,
    pub token: String,
    pub running: bool,
    pub config_path: String,
    pub public_url: Option<String>,
    pub tunnel_running: bool,
    pub tunnel_error: Option<String>,
    pub cloudflared_installed: bool,
    pub tunnel_mode: String,
    pub tunnel_token: String,
    pub fixed_url: String,
}

fn default_true() -> bool {
    true
}

fn default_port() -> u16 {
    DEFAULT_MOBILE_PORT
}

fn default_tunnel_mode() -> String {
    "named".to_string()
}

impl Default for MobileBridgeConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            port: DEFAULT_MOBILE_PORT,
            token: generate_token(),
            tunnel_mode: default_tunnel_mode(),
            tunnel_token: String::new(),
            fixed_url: String::new(),
        }
    }
}

fn generate_token() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let c = COUNTER.fetch_add(1, Ordering::SeqCst);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id() as u128;
    // Mix timestamp, pid, and counter into 32 hex chars
    let a = now ^ (pid << 48) ^ ((c as u128) << 16);
    let b = now.wrapping_mul(6364136223846793005).wrapping_add(c as u128);
    format!("{:016x}{:016x}", (a as u64), (b as u64))
}

fn config_path(app: &AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("mobile-bridge.json")
}

pub fn load_or_init_config(app: &AppHandle) -> MobileBridgeConfig {
    let path = config_path(app);
    if let Ok(text) = std::fs::read_to_string(&path) {
        if let Ok(mut cfg) = serde_json::from_str::<MobileBridgeConfig>(&text) {
            if cfg.token.trim().is_empty() {
                cfg.token = generate_token();
                save_config(app, &cfg);
            }
            if cfg.port == 0 {
                cfg.port = DEFAULT_MOBILE_PORT;
            }
            return cfg;
        }
    }
    let cfg = MobileBridgeConfig::default();
    save_config(app, &cfg);
    cfg
}

pub fn save_config(app: &AppHandle, cfg: &MobileBridgeConfig) {
    let path = config_path(app);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(cfg) {
        let _ = std::fs::write(&path, text);
    }
}

pub struct MobileServer {
    pub running: Arc<AtomicBool>,
    pub port: Arc<AtomicU16>,
    pub token: Arc<Mutex<String>>,
    pub shutdown_tx: Arc<tokio::sync::watch::Sender<bool>>,
    pub shutdown_rx: tokio::sync::watch::Receiver<bool>,
    pub tunnel_running: Arc<AtomicBool>,
    pub public_url: Arc<Mutex<Option<String>>>,
    pub tunnel_error: Arc<Mutex<Option<String>>>,
    pub tunnel_child: Arc<Mutex<Option<tokio::process::Child>>>,
    pub notifications: Arc<Mutex<Vec<ToolNotification>>>,
    pub notifications_path: Arc<Mutex<Option<PathBuf>>>,
    pub next_notification_id: Arc<AtomicU64>,
    pub event_clients: Arc<Mutex<Vec<mpsc::Sender<Bytes>>>>,
}

pub struct SseEventStream {
    rx: mpsc::Receiver<Bytes>,
}

impl Stream for SseEventStream {
    type Item = Result<Bytes, std::convert::Infallible>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        match Pin::new(&mut self.rx).poll_recv(cx) {
            Poll::Ready(Some(bytes)) => Poll::Ready(Some(Ok(bytes))),
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }
}

impl MobileServer {
    pub fn global() -> &'static MobileServer {
        static S: OnceLock<MobileServer> = OnceLock::new();
        S.get_or_init(|| {
            let (tx, rx) = tokio::sync::watch::channel(false);
            MobileServer {
                running: Arc::new(AtomicBool::new(false)),
                port: Arc::new(AtomicU16::new(0)),
                token: Arc::new(Mutex::new(String::new())),
                shutdown_tx: Arc::new(tx),
                shutdown_rx: rx,
                tunnel_running: Arc::new(AtomicBool::new(false)),
                public_url: Arc::new(Mutex::new(None)),
                tunnel_error: Arc::new(Mutex::new(None)),
                tunnel_child: Arc::new(Mutex::new(None)),
                notifications: Arc::new(Mutex::new(Vec::new())),
                notifications_path: Arc::new(Mutex::new(None)),
                next_notification_id: Arc::new(AtomicU64::new(1)),
                event_clients: Arc::new(Mutex::new(Vec::new())),
            }
        })
    }

    pub fn subscribe_events(&self) -> SseEventStream {
        let (tx, rx) = mpsc::channel(64);
        let _ = tx.try_send(Bytes::from_static(b"event: init\ndata: {\"ok\":true}\n\n"));
        {
            let mut clients = self.event_clients.lock().unwrap();
            clients.push(tx.clone());
        }
        // 每 20 秒发送 SSE 心跳，防止隧道或移动网络断开空闲长连接
        tauri::async_runtime::spawn(async move {
            let mut ticker = tokio::time::interval(std::time::Duration::from_secs(20));
            ticker.tick().await;
            loop {
                ticker.tick().await;
                if tx.send(Bytes::from_static(b": keepalive\n\n")).await.is_err() {
                    break;
                }
            }
        });
        SseEventStream { rx }
    }

    pub fn broadcast_event(&self, event_type: &str, payload: Value) {
        let frame = format!("event: {event_type}\ndata: {payload}\n\n");
        let bytes = Bytes::from(frame.into_bytes());
        let mut clients = self.event_clients.lock().unwrap();
        clients.retain(|tx| match tx.try_send(bytes.clone()) {
            Ok(()) => true,
            Err(mpsc::error::TrySendError::Full(_)) => true,
            Err(mpsc::error::TrySendError::Closed(_)) => false,
        });
    }

    pub fn init_notifications_store(&self, app: &AppHandle) {
        let path = app
            .path()
            .app_data_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("mobile-notifications.json");
        *self.notifications_path.lock().unwrap() = Some(path.clone());
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(items) = serde_json::from_str::<Vec<ToolNotification>>(&text) {
                let max_id = items.iter().map(|n| n.id).max().unwrap_or(0);
                self.next_notification_id.store(max_id + 1, Ordering::SeqCst);
                *self.notifications.lock().unwrap() = items;
            }
        }
    }

    fn save_notifications_snapshot(&self, items: &[ToolNotification]) {
        let path = self.notifications_path.lock().unwrap().clone();
        if let Some(path) = path {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(text) = serde_json::to_string_pretty(items) {
                let _ = std::fs::write(path, text);
            }
        }
    }

    pub fn push_tool_notification(
        &self,
        tool: String,
        title: String,
        message: String,
        status: String,
        detail: Option<Value>,
    ) -> ToolNotification {
        let id = self.next_notification_id.fetch_add(1, Ordering::SeqCst);
        let timestamp_ms = crate::modules::todo::store::now_ms();
        let item = ToolNotification {
            id,
            tool,
            title,
            message,
            status,
            detail,
            timestamp_ms,
            acked: false,
        };
        let snapshot = {
            let mut list = self.notifications.lock().unwrap();
            list.push(item.clone());
            if list.len() > 100 {
                let excess = list.len() - 100;
                list.drain(0..excess);
            }
            list.clone()
        };
        self.save_notifications_snapshot(&snapshot);
        self.broadcast_event("notification", json!({ "item": item }));
        item
    }

    pub fn pending_notifications(&self) -> Vec<ToolNotification> {
        self.notifications
            .lock()
            .unwrap()
            .iter()
            .filter(|n| !n.acked)
            .cloned()
            .collect()
    }

    pub fn all_notifications(&self) -> Vec<ToolNotification> {
        let mut items = self.notifications.lock().unwrap().clone();
        items.sort_by(|a, b| b.id.cmp(&a.id));
        items
    }

    pub fn ack_notifications(&self, up_to_id: Option<u64>, single: bool) {
        let snapshot = {
            let mut list = self.notifications.lock().unwrap();
            for n in list.iter_mut() {
                if let Some(target_id) = up_to_id {
                    if (single && n.id == target_id) || (!single && n.id <= target_id) {
                        n.acked = true;
                    }
                } else {
                    n.acked = true;
                }
            }
            list.clone()
        };
        self.save_notifications_snapshot(&snapshot);
        self.broadcast_event("notifications_updated", json!({}));
    }

    pub fn clear_notifications(&self, only_acked: bool) {
        let snapshot = {
            let mut list = self.notifications.lock().unwrap();
            if only_acked {
                list.retain(|n| !n.acked);
            } else {
                list.clear();
            }
            list.clone()
        };
        self.save_notifications_snapshot(&snapshot);
        self.broadcast_event("notifications_updated", json!({}));
    }

    pub fn stop_tunnel(&self) {
        if let Some(mut child) = self.tunnel_child.lock().unwrap().take() {
            let _ = child.start_kill();
        }
        self.tunnel_running.store(false, Ordering::SeqCst);
        *self.public_url.lock().unwrap() = None;
    }

    pub fn stop(&self) {
        let _ = self.shutdown_tx.send(true);
        self.running.store(false, Ordering::SeqCst);
        self.port.store(0, Ordering::SeqCst);
        self.stop_tunnel();
    }
}

fn detect_lan_ip() -> Option<String> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("8.8.8.8:80").ok()?;
    let addr = sock.local_addr().ok()?;
    let ip = addr.ip();
    if ip.is_ipv4() && !ip.is_loopback() {
        Some(ip.to_string())
    } else {
        None
    }
}

fn default_fixed_url(port: u16) -> String {
    let host = detect_lan_ip().unwrap_or_else(|| "127.0.0.1".to_string());
    format!("http://{host}:{port}")
}

fn local_cloudflared_path(app: &AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("cloudflared.exe")
}

fn find_cloudflared(app: &AppHandle) -> Option<PathBuf> {
    let local = local_cloudflared_path(app);
    if local.is_file() {
        return Some(local);
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let cand = dir.join("cloudflared.exe");
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

fn extract_trycloudflare_url(line: &str) -> Option<String> {
    let idx = line.find("https://")?;
    let rest = &line[idx..];
    let end = rest
        .find(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == '|' || c == ')')
        .unwrap_or(rest.len());
    let candidate = &rest[..end];
    if candidate.contains(".trycloudflare.com") {
        Some(candidate.trim_end_matches('/').to_string())
    } else {
        None
    }
}

fn start_tunnel(app: AppHandle, cfg: &MobileBridgeConfig) {
    let srv = MobileServer::global();
    srv.stop_tunnel();
    *srv.tunnel_error.lock().unwrap() = None;

    let Some(bin) = find_cloudflared(&app) else {
        *srv.tunnel_error.lock().unwrap() =
            Some("未检测到 cloudflared，请点击「一键安装穿透组件」".to_string());
        return;
    };

    let is_named = cfg.tunnel_mode != "quick";
    if is_named {
        let fixed = cfg.fixed_url.trim().trim_end_matches('/').to_string();
        let effective_url = if !fixed.is_empty() && fixed != "https://muerzhi.yourdomain.com" {
            fixed
        } else {
            default_fixed_url(cfg.port)
        };
        *srv.public_url.lock().unwrap() = Some(effective_url);
        if cfg.tunnel_token.trim().is_empty() {
            *srv.tunnel_error.lock().unwrap() =
                Some("未填 Tunnel Token：当前默认地址仅限同 Wi-Fi 局域网；填 Token 可走公网".to_string());
            return;
        }
    }

    let mut cmd = tokio::process::Command::new(&bin);
    if is_named {
        cmd.args([
            "tunnel",
            "--no-autoupdate",
            "run",
            "--token",
            cfg.tunnel_token.trim(),
        ]);
    } else {
        cmd.args([
            "tunnel",
            "--no-autoupdate",
            "--url",
            &format!("http://127.0.0.1:{}", cfg.port),
        ]);
    }
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(target_os = "windows")]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    match cmd.spawn() {
        Ok(mut child) => {
            srv.tunnel_running.store(true, Ordering::SeqCst);
            let stdout = child.stdout.take();
            let stderr = child.stderr.take();
            *srv.tunnel_child.lock().unwrap() = Some(child);

            if !is_named {
                let scan_stream = |stream: Option<tokio::process::ChildStdout>,
                                   err_stream: Option<tokio::process::ChildStderr>| {
                    if let Some(out) = stream {
                        tauri::async_runtime::spawn(async move {
                            let mut lines = BufReader::new(out).lines();
                            while let Ok(Some(line)) = lines.next_line().await {
                                if let Some(url) = extract_trycloudflare_url(&line) {
                                    log::info!("[MobileBridge] tunnel public URL: {url}");
                                    *MobileServer::global().public_url.lock().unwrap() = Some(url);
                                }
                            }
                        });
                    }
                    if let Some(err) = err_stream {
                        tauri::async_runtime::spawn(async move {
                            let mut lines = BufReader::new(err).lines();
                            while let Ok(Some(line)) = lines.next_line().await {
                                if let Some(url) = extract_trycloudflare_url(&line) {
                                    log::info!("[MobileBridge] tunnel public URL: {url}");
                                    *MobileServer::global().public_url.lock().unwrap() = Some(url);
                                }
                            }
                        });
                    }
                };
                scan_stream(stdout, stderr);
            }
        }
        Err(e) => {
            srv.tunnel_running.store(false, Ordering::SeqCst);
            *srv.tunnel_error.lock().unwrap() = Some(format!("启动 cloudflared 失败: {e}"));
        }
    }
}

pub async fn start(app: AppHandle) {
    let cfg = load_or_init_config(&app);
    let srv = MobileServer::global();
    srv.init_notifications_store(&app);
    *srv.token.lock().unwrap() = cfg.token.clone();

    if !cfg.enabled {
        srv.stop();
        log::info!("[MobileBridge] disabled in mobile-bridge.json");
        return;
    }

    srv.stop();
    let _ = srv.shutdown_tx.send(false);

    let router = Router::new()
        .route("/health", get(handle_health))
        .route("/api/mobile/ping", get(handle_ping))
        .route("/api/mobile/agent/status", get(handle_agent_status))
        .route("/api/mobile/agent/respond", post(handle_agent_respond))
        .route("/api/mobile/notifications", get(handle_mobile_notifications))
        .route("/api/mobile/notifications/ack", post(handle_mobile_notifications_ack))
        .route("/api/mobile/notifications/clear", post(handle_mobile_notifications_clear))
        .route("/api/mobile/events", get(handle_mobile_events))
        .route("/api/mobile/audio/stream", get(handle_mobile_audio_stream))
        .route("/api/mobile/mirror/phone/ws", get(crate::modules::mobile_mirror::handle_phone_ws))
        .route("/api/mobile/mirror/viewer/ws", get(crate::modules::mobile_mirror::handle_viewer_ws))
        .route("/api/mobile/mirror/status", get(crate::modules::mobile_mirror::handle_mirror_status))
        .route("/api/mobile/todos", get(handle_todos_list).post(handle_todos_create))
        .route(
            "/api/mobile/todos/{id}",
            put(handle_todos_update).delete(handle_todos_delete),
        )
        .route(
            "/api/mobile/todos/{id}/toggle-done",
            post(handle_todos_toggle_done),
        )
        .route(
            "/api/mobile/todos/{id}/toggle-pin",
            post(handle_todos_toggle_pin),
        )
        .fallback(handle_preflight)
        .with_state(app.clone());

    let addr = ("0.0.0.0", cfg.port);
    match tokio::net::TcpListener::bind(addr).await {
        Ok(listener) => {
            srv.running.store(true, Ordering::SeqCst);
            srv.port.store(cfg.port, Ordering::SeqCst);
            log::info!(
                "[MobileBridge] listening on 0.0.0.0:{} (config: {})",
                cfg.port,
                config_path(&app).display()
            );
            let mut shutdown_rx = srv.shutdown_rx.clone();
            shutdown_rx.borrow_and_update();
            tauri::async_runtime::spawn(async move {
                let _ = axum::serve(listener, router)
                    .with_graceful_shutdown(async move {
                        let _ = shutdown_rx.changed().await;
                    })
                    .await;
            });
            start_tunnel(app.clone(), &cfg);
        }
        Err(e) => {
            srv.running.store(false, Ordering::SeqCst);
            srv.port.store(0, Ordering::SeqCst);
            log::error!("[MobileBridge] failed to bind 127.0.0.1:{}: {e}", cfg.port);
        }
    }
}

fn cors_headers() -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert("Access-Control-Allow-Origin", HeaderValue::from_static("*"));
    h.insert(
        "Access-Control-Allow-Headers",
        HeaderValue::from_static("Content-Type, Authorization"),
    );
    h.insert(
        "Access-Control-Allow-Methods",
        HeaderValue::from_static("GET, POST, PUT, DELETE, OPTIONS"),
    );
    h
}

fn json_response(status: StatusCode, body: Value) -> Response {
    let mut resp = (status, Json(body)).into_response();
    for (k, v) in cors_headers() {
        if let Some(k) = k {
            resp.headers_mut().insert(k, v);
        }
    }
    resp
}

pub fn check_auth_token_or_header(
    headers: &HeaderMap,
    query_token: Option<&str>,
) -> Result<(), Response> {
    let expected = MobileServer::global().token.lock().unwrap().clone();
    if expected.is_empty() {
        return Err(json_response(
            StatusCode::SERVICE_UNAVAILABLE,
            json!({ "ok": false, "error": "bridge token not initialized" }),
        ));
    }
    let auth = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let header_token = auth.strip_prefix("Bearer ").map(str::trim).unwrap_or("");
    let q_token = query_token.map(str::trim).unwrap_or("");
    if header_token != expected && q_token != expected {
        return Err(json_response(
            StatusCode::UNAUTHORIZED,
            json!({ "ok": false, "error": "unauthorized" }),
        ));
    }
    Ok(())
}

fn check_auth(headers: &HeaderMap) -> Result<(), Response> {
    check_auth_token_or_header(headers, None)
}

async fn handle_preflight(method: Method) -> Response {
    if method == Method::OPTIONS {
        return (StatusCode::NO_CONTENT, cors_headers()).into_response();
    }
    json_response(StatusCode::NOT_FOUND, json!({ "ok": false, "error": "not found" }))
}

async fn handle_health() -> Response {
    json_response(
        StatusCode::OK,
        json!({ "ok": true, "service": "muerzhi-mobile-bridge" }),
    )
}

async fn handle_ping(headers: HeaderMap) -> Response {
    if let Err(resp) = check_auth(&headers) {
        return resp;
    }
    json_response(
        StatusCode::OK,
        json!({
            "ok": true,
            "app": "MUERZHI 工作台",
            "port": MobileServer::global().port.load(Ordering::SeqCst),
        }),
    )
}

async fn handle_agent_status(headers: HeaderMap) -> Response {
    if let Err(resp) = check_auth(&headers) {
        return resp;
    }
    let status = tokio::task::spawn_blocking(|| {
        let mut s = crate::modules::agent::bridge::get_status();
        let queue_len = crate::modules::agent::server::AgentServer::global()
            .queue
            .lock()
            .map(|q| q.len())
            .unwrap_or(0);
        if let Some(obj) = s.as_object_mut() {
            obj.insert("queueLength".to_string(), json!(queue_len));
            obj.insert(
                "notifications".to_string(),
                json!(MobileServer::global().pending_notifications()),
            );
        }
        s
    })
    .await
    .unwrap_or_else(|_| json!({ "error": "status unavailable" }));

    json_response(StatusCode::OK, json!({ "ok": true, "data": status }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RespondReq {
    kind: String,
    behavior: Option<String>,
    action: Option<String>,
    session_id: Option<String>,
    answers: Option<Value>,
}

async fn handle_agent_respond(
    headers: HeaderMap,
    Json(body): Json<RespondReq>,
) -> Response {
    if let Err(resp) = check_auth(&headers) {
        return resp;
    }
    let server = crate::modules::agent::server::AgentServer::global();
    match body.kind.as_str() {
        "permission" => {
            let behavior = body.behavior.as_deref().unwrap_or("deny");
            if !matches!(behavior, "allow" | "deny" | "always") {
                return json_response(
                    StatusCode::BAD_REQUEST,
                    json!({ "ok": false, "error": "invalid behavior" }),
                );
            }
            server.resolve_pending_permission(behavior);
            json_response(StatusCode::OK, json!({ "ok": true }))
        }
        "question" => {
            let action = body.action.as_deref().unwrap_or("dismiss");
            if action == "submit" {
                let sid = body.session_id.unwrap_or_default();
                let answers = body.answers.unwrap_or_else(|| json!({}));
                server.submit_question(&sid, answers);
            } else {
                server.dismiss_question();
            }
            json_response(StatusCode::OK, json!({ "ok": true }))
        }
        _ => json_response(
            StatusCode::BAD_REQUEST,
            json!({ "ok": false, "error": "unknown kind" }),
        ),
    }
}

async fn handle_todos_list(
    State(app): State<AppHandle>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = check_auth(&headers) {
        return resp;
    }
    let items = crate::modules::todo::store::load_items(&app);
    let settings = crate::modules::todo::store::load_settings(&app);
    json_response(
        StatusCode::OK,
        json!({ "ok": true, "items": items, "settings": settings }),
    )
}

async fn handle_todos_create(
    State(app): State<AppHandle>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if let Err(resp) = check_auth(&headers) {
        return resp;
    }
    let items = crate::modules::todo::store::create(&app, &body);
    crate::modules::windows::todo_windows::after_todo_change(&app);
    json_response(StatusCode::OK, json!({ "ok": true, "items": items }))
}

async fn handle_todos_update(
    State(app): State<AppHandle>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if let Err(resp) = check_auth(&headers) {
        return resp;
    }
    let items = crate::modules::todo::store::update(&app, &id, &body);
    crate::modules::windows::todo_windows::after_todo_change(&app);
    json_response(StatusCode::OK, json!({ "ok": true, "items": items }))
}

async fn handle_todos_toggle_done(
    State(app): State<AppHandle>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = check_auth(&headers) {
        return resp;
    }
    let items = crate::modules::todo::store::toggle_done(&app, &id);
    crate::modules::windows::todo_windows::after_todo_change(&app);
    json_response(StatusCode::OK, json!({ "ok": true, "items": items }))
}

async fn handle_todos_toggle_pin(
    State(app): State<AppHandle>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = check_auth(&headers) {
        return resp;
    }
    let items = crate::modules::todo::store::toggle_pin(&app, &id);
    crate::modules::windows::todo_windows::after_todo_change(&app);
    json_response(StatusCode::OK, json!({ "ok": true, "items": items }))
}

async fn handle_todos_delete(
    State(app): State<AppHandle>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = check_auth(&headers) {
        return resp;
    }
    let items = crate::modules::todo::store::delete(&app, &id);
    crate::modules::windows::todo_windows::after_todo_change(&app);
    json_response(StatusCode::OK, json!({ "ok": true, "items": items }))
}

async fn handle_mobile_events(headers: HeaderMap) -> Response {
    if let Err(resp) = check_auth(&headers) {
        return resp;
    }
    let stream = MobileServer::global().subscribe_events();
    let mut resp = Response::new(axum::body::Body::from_stream(stream));
    *resp.status_mut() = StatusCode::OK;
    resp.headers_mut().insert(
        "Content-Type",
        HeaderValue::from_static("text/event-stream; charset=utf-8"),
    );
    resp.headers_mut().insert(
        "Cache-Control",
        HeaderValue::from_static("no-cache"),
    );
    resp.headers_mut().insert(
        "X-Accel-Buffering",
        HeaderValue::from_static("no"),
    );
    resp
}

async fn handle_mobile_notifications(headers: HeaderMap) -> Response {
    if let Err(resp) = check_auth(&headers) {
        return resp;
    }
    let items = MobileServer::global().all_notifications();
    json_response(StatusCode::OK, json!({ "ok": true, "items": items }))
}

#[derive(Deserialize)]
struct AckReq {
    id: Option<u64>,
    single: Option<bool>,
}

async fn handle_mobile_notifications_ack(
    headers: HeaderMap,
    body: Option<Json<AckReq>>,
) -> Response {
    if let Err(resp) = check_auth(&headers) {
        return resp;
    }
    let (id, single) = match body {
        Some(Json(req)) => (req.id, req.single.unwrap_or(false)),
        None => (None, false),
    };
    MobileServer::global().ack_notifications(id, single);
    let items = MobileServer::global().all_notifications();
    json_response(StatusCode::OK, json!({ "ok": true, "items": items }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClearNotificationsReq {
    only_acked: Option<bool>,
}

async fn handle_mobile_notifications_clear(
    headers: HeaderMap,
    body: Option<Json<ClearNotificationsReq>>,
) -> Response {
    if let Err(resp) = check_auth(&headers) {
        return resp;
    }
    let only_acked = body
        .and_then(|b| b.0.only_acked)
        .unwrap_or(false);
    MobileServer::global().clear_notifications(only_acked);
    let items = MobileServer::global().all_notifications();
    json_response(StatusCode::OK, json!({ "ok": true, "items": items }))
}

async fn handle_mobile_audio_stream(headers: HeaderMap) -> Response {
    if let Err(resp) = check_auth(&headers) {
        return resp;
    }
    match crate::modules::audio_stream::AudioStreamHub::global().subscribe() {
        Ok(stream) => {
            let mut resp = Response::new(axum::body::Body::from_stream(stream));
            *resp.status_mut() = StatusCode::OK;
            resp.headers_mut().insert(
                "Content-Type",
                HeaderValue::from_static("application/octet-stream"),
            );
            resp.headers_mut().insert(
                "Cache-Control",
                HeaderValue::from_static("no-cache"),
            );
            resp.headers_mut().insert(
                "X-Accel-Buffering",
                HeaderValue::from_static("no"),
            );
            resp.headers_mut().insert(
                "Access-Control-Allow-Origin",
                HeaderValue::from_static("*"),
            );
            resp
        }
        Err(msg) => json_response(
            StatusCode::SERVICE_UNAVAILABLE,
            json!({ "ok": false, "error": msg }),
        ),
    }
}

// ===== 工具箱 HTML 公共接口（挂载于本机 AgentServer 60000-60019）=====

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolNotifyReq {
    #[serde(default)]
    pub tool: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub detail: Option<Value>,
}

pub async fn handle_tools_notify(Json(body): Json<ToolNotifyReq>) -> Response {
    let tool = body
        .tool
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "自定义工具".to_string());
    let status = match body.status.as_deref() {
        Some("success" | "error" | "warning" | "info") => body.status.unwrap(),
        _ => "info".to_string(),
    };
    let title = body.title.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| {
        match status.as_str() {
            "success" => "任务执行成功".to_string(),
            "error" => "任务执行失败".to_string(),
            "warning" => "任务提示".to_string(),
            _ => "状态通知".to_string(),
        }
    });
    let message = body.message.unwrap_or_default();
    let item = MobileServer::global().push_tool_notification(
        tool,
        title,
        message,
        status,
        body.detail,
    );
    log::info!(
        "[ToolsAPI] notify id={} tool={} status={} title={}",
        item.id,
        item.tool,
        item.status,
        item.title
    );
    json_response(StatusCode::OK, json!({ "ok": true, "item": item }))
}

pub async fn handle_tools_notifications_list() -> Response {
    let items = MobileServer::global().notifications.lock().unwrap().clone();
    json_response(StatusCode::OK, json!({ "ok": true, "items": items }))
}

pub async fn handle_tools_options() -> Response {
    (StatusCode::NO_CONTENT, cors_headers()).into_response()
}

pub async fn handle_tools_sdk_js() -> Response {
    const SDK: &str = r#"(function(global){
  const base = (global.location && global.location.origin && global.location.origin.startsWith('http'))
    ? global.location.origin
    : 'http://127.0.0.1:60000';
  async function notify(payload){
    const res = await fetch(base + '/api/tools/notify', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload || {})
    });
    return res.json();
  }
  global.MuerzhiToolbox = {
    notify,
    success: (tool, title, message, detail) => notify({ tool, title, message, status: 'success', detail }),
    error: (tool, title, message, detail) => notify({ tool, title, message, status: 'error', detail }),
    warning: (tool, title, message, detail) => notify({ tool, title, message, status: 'warning', detail }),
    info: (tool, title, message, detail) => notify({ tool, title, message, status: 'info', detail })
  };
})(window);
"#;
    let mut resp = (StatusCode::OK, SDK).into_response();
    resp.headers_mut().insert(
        "Content-Type",
        HeaderValue::from_static("application/javascript; charset=utf-8"),
    );
    resp.headers_mut().insert(
        "Access-Control-Allow-Origin",
        HeaderValue::from_static("*"),
    );
    resp
}

// ===== Tauri 命令 =====

fn build_status(app: &AppHandle, cfg: &MobileBridgeConfig) -> MobileBridgeStatus {
    let srv = MobileServer::global();
    let effective_fixed = if !cfg.fixed_url.trim().is_empty()
        && cfg.fixed_url.trim() != "https://muerzhi.yourdomain.com"
    {
        cfg.fixed_url.trim().trim_end_matches('/').to_string()
    } else {
        default_fixed_url(cfg.port)
    };
    let mut public_url = srv.public_url.lock().unwrap().clone();
    if public_url.is_none() && cfg.tunnel_mode != "quick" {
        public_url = Some(effective_fixed.clone());
    }
    MobileBridgeStatus {
        enabled: cfg.enabled,
        port: cfg.port,
        token: cfg.token.clone(),
        running: srv.running.load(Ordering::SeqCst),
        config_path: config_path(app).to_string_lossy().into_owned(),
        public_url,
        tunnel_running: srv.tunnel_running.load(Ordering::SeqCst),
        tunnel_error: srv.tunnel_error.lock().unwrap().clone(),
        cloudflared_installed: find_cloudflared(app).is_some(),
        tunnel_mode: cfg.tunnel_mode.clone(),
        tunnel_token: cfg.tunnel_token.clone(),
        fixed_url: effective_fixed,
    }
}

#[tauri::command]
pub async fn mobile_bridge_install_cloudflared(app: AppHandle) -> Result<MobileBridgeStatus, String> {
    let target = local_cloudflared_path(&app);
    if let Some(parent) = target.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let url = "https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-windows-amd64.exe";
    let resp = reqwest::Client::new()
        .get(url)
        .send()
        .await
        .map_err(|e| format!("下载 cloudflared 失败: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("下载失败: HTTP {}", resp.status()));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("读取下载内容失败: {e}"))?;
    let tmp = target.with_extension("exe.tmp");
    std::fs::write(&tmp, &bytes).map_err(|e| format!("写入文件失败: {e}"))?;
    std::fs::rename(&tmp, &target).map_err(|e| format!("保存文件失败: {e}"))?;

    let cfg = load_or_init_config(&app);
    if cfg.enabled && MobileServer::global().running.load(Ordering::SeqCst) {
        start_tunnel(app.clone(), &cfg);
    }
    Ok(build_status(&app, &cfg))
}

#[tauri::command]
pub fn mobile_bridge_get_status(app: AppHandle) -> MobileBridgeStatus {
    let cfg = load_or_init_config(&app);
    build_status(&app, &cfg)
}

#[tauri::command]
pub async fn mobile_bridge_regenerate_token(app: AppHandle) -> MobileBridgeStatus {
    let mut cfg = load_or_init_config(&app);
    cfg.token = generate_token();
    save_config(&app, &cfg);
    *MobileServer::global().token.lock().unwrap() = cfg.token.clone();
    crate::modules::mobile_mirror::MirrorHub::global().disconnect_phone();
    build_status(&app, &cfg)
}

#[tauri::command]
pub async fn mobile_bridge_set_config(
    app: AppHandle,
    enabled: Option<bool>,
    port: Option<u16>,
    tunnel_mode: Option<String>,
    tunnel_token: Option<String>,
    fixed_url: Option<String>,
) -> MobileBridgeStatus {
    let mut cfg = load_or_init_config(&app);
    if let Some(e) = enabled {
        cfg.enabled = e;
    }
    if let Some(p) = port {
        if p > 0 {
            cfg.port = p;
        }
    }
    if let Some(m) = tunnel_mode {
        if m == "named" || m == "quick" {
            cfg.tunnel_mode = m;
        }
    }
    if let Some(t) = tunnel_token {
        cfg.tunnel_token = t.trim().to_string();
    }
    if let Some(u) = fixed_url {
        cfg.fixed_url = u.trim().trim_end_matches('/').to_string();
    }
    save_config(&app, &cfg);
    start(app.clone()).await;
    build_status(&app, &cfg)
}
