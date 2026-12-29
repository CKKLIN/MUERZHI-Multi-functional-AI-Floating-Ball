// 手机实时投屏与反控 WebSocket 中继枢纽
// - 手机端连接 /api/mobile/mirror/phone/ws（支持公网 Cloudflare Tunnel wss:// 或局域网 ws://）
//   - 上传：Binary H.264 帧（[1B type=0x01][4B flags LE][8B ptsUs LE][Annex-B NALUs]）+ Text 元数据 JSON
//   - 下行：Text 反控指令 JSON（touch / scroll / key / text / request_idr / quality / stop）
// - 电脑端投屏窗连接 ws://127.0.0.1:<port>/api/mobile/mirror/viewer/ws?token=<token>
//   - 控制/SPS-PPS 走独立高优先级队列，视频帧走有界队列（满队丢帧防延迟堆积）

use axum::{
    body::Bytes,
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Query, State,
    },
    http::{HeaderMap, StatusCode},
    response::Response,
    Json,
};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter};
use tokio::sync::{mpsc, oneshot};

use crate::modules::mobile::{check_auth_token_or_header, MobileServer};
use crate::modules::windows::phone_mirror;

const VIEWER_VIDEO_QUEUE_CAP: usize = 4;
const VIEWER_CTRL_QUEUE_CAP: usize = 32;
const PHONE_CMD_QUEUE_CAP: usize = 64;

#[derive(Debug, Clone)]
pub enum MirrorOutMsg {
    Text(String),
    Binary(Bytes),
}

struct ViewerEntry {
    id: u64,
    ctrl_tx: mpsc::Sender<MirrorOutMsg>,
    video_tx: mpsc::Sender<Bytes>,
}

pub struct MirrorHub {
    phone_connected: AtomicBool,
    phone_gen: AtomicU64,
    next_viewer_id: AtomicU64,
    phone_tx: Mutex<Option<mpsc::Sender<String>>>,
    phone_close_tx: Mutex<Option<oneshot::Sender<()>>>,
    viewers: Mutex<Vec<ViewerEntry>>,
    last_meta: Mutex<Option<String>>,
    last_config_frame: Mutex<Option<Bytes>>,
}

impl MirrorHub {
    pub fn global() -> &'static MirrorHub {
        static HUB: OnceLock<MirrorHub> = OnceLock::new();
        HUB.get_or_init(|| MirrorHub {
            phone_connected: AtomicBool::new(false),
            phone_gen: AtomicU64::new(0),
            next_viewer_id: AtomicU64::new(1),
            phone_tx: Mutex::new(None),
            phone_close_tx: Mutex::new(None),
            viewers: Mutex::new(Vec::new()),
            last_meta: Mutex::new(None),
            last_config_frame: Mutex::new(None),
        })
    }

    pub fn is_phone_connected(&self) -> bool {
        self.phone_connected.load(Ordering::SeqCst)
    }

    pub fn last_meta_json(&self) -> Option<Value> {
        self.last_meta
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|s| serde_json::from_str::<Value>(s).ok())
    }

    pub fn send_to_phone(&self, cmd_json: String) -> bool {
        let tx = self.phone_tx.lock().unwrap().clone();
        if let Some(tx) = tx {
            tx.try_send(cmd_json).is_ok()
        } else {
            false
        }
    }

    /// 重置 Token 或关闭服务时主动踢掉当前手机投屏会话
    pub fn disconnect_phone(&self) {
        self.phone_gen.fetch_add(1, Ordering::SeqCst);
        self.phone_connected.store(false, Ordering::SeqCst);
        *self.phone_tx.lock().unwrap() = None;
        *self.last_config_frame.lock().unwrap() = None;
        *self.last_meta.lock().unwrap() = None;
        if let Some(tx) = self.phone_close_tx.lock().unwrap().take() {
            let _ = tx.send(());
        }
        self.broadcast_ctrl(MirrorOutMsg::Text(
            json!({ "type": "phone_disconnected" }).to_string(),
        ));
    }

    /// 广播高优先级控制消息与 SPS/PPS 配置帧（与视频帧队列隔离，不被 P 帧阻塞或丢弃）
    fn broadcast_ctrl(&self, msg: MirrorOutMsg) {
        let mut viewers = self.viewers.lock().unwrap();
        viewers.retain(|v| match v.ctrl_tx.try_send(msg.clone()) {
            Ok(()) => true,
            Err(mpsc::error::TrySendError::Full(_)) => true,
            Err(mpsc::error::TrySendError::Closed(_)) => false,
        });
    }

    /// 广播视频帧（队列满时直接丢弃以防止延迟堆积）
    fn broadcast_video(&self, data: Bytes) {
        let mut viewers = self.viewers.lock().unwrap();
        viewers.retain(|v| match v.video_tx.try_send(data.clone()) {
            Ok(()) => true,
            Err(mpsc::error::TrySendError::Full(_)) => true,
            Err(mpsc::error::TrySendError::Closed(_)) => false,
        });
    }
}

#[derive(Debug, Deserialize)]
pub struct WsTokenQuery {
    pub token: Option<String>,
}

pub async fn handle_mirror_status(headers: HeaderMap) -> Response {
    if let Err(resp) = check_auth_token_or_header(&headers, None) {
        return resp;
    }
    let hub = MirrorHub::global();
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "phoneConnected": hub.is_phone_connected(),
            "meta": hub.last_meta_json(),
        })),
    )
        .into_response_with_cors()
}

trait WithCors {
    fn into_response_with_cors(self) -> Response;
}

impl WithCors for (StatusCode, Json<Value>) {
    fn into_response_with_cors(self) -> Response {
        use axum::response::IntoResponse;
        let mut resp = self.into_response();
        resp.headers_mut().insert(
            axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN,
            axum::http::HeaderValue::from_static("*"),
        );
        resp
    }
}

pub async fn handle_phone_ws(
    State(app): State<AppHandle>,
    headers: HeaderMap,
    Query(query): Query<WsTokenQuery>,
    ws: WebSocketUpgrade,
) -> Response {
    if let Err(resp) = check_auth_token_or_header(&headers, query.token.as_deref()) {
        return resp;
    }
    ws.max_message_size(8 * 1024 * 1024)
        .on_upgrade(move |socket| serve_phone_socket(app, socket))
}

pub async fn handle_viewer_ws(
    headers: HeaderMap,
    Query(query): Query<WsTokenQuery>,
    ws: WebSocketUpgrade,
) -> Response {
    if let Err(resp) = check_auth_token_or_header(&headers, query.token.as_deref()) {
        return resp;
    }
    ws.max_message_size(8 * 1024 * 1024)
        .on_upgrade(serve_viewer_socket)
}

async fn serve_phone_socket(app: AppHandle, socket: WebSocket) {
    let hub = MirrorHub::global();
    let gen = hub.phone_gen.fetch_add(1, Ordering::SeqCst) + 1;
    let (cmd_tx, mut cmd_rx) = mpsc::channel::<String>(PHONE_CMD_QUEUE_CAP);
    let (close_tx, mut close_rx) = oneshot::channel::<()>();

    let prev_close = {
        *hub.phone_tx.lock().unwrap() = Some(cmd_tx);
        *hub.last_config_frame.lock().unwrap() = None;
        hub.phone_connected.store(true, Ordering::SeqCst);
        hub.phone_close_tx.lock().unwrap().replace(close_tx)
    };
    if let Some(tx) = prev_close {
        let _ = tx.send(());
    }

    log::info!("[MobileMirror] phone connected (gen={gen})");
    let _ = app.emit("mobile-mirror-state", json!({ "connected": true }));
    hub.broadcast_ctrl(MirrorOutMsg::Text(
        json!({ "type": "phone_connected" }).to_string(),
    ));

    // 手机开始投屏时自动弹出/聚焦电脑端投屏窗口
    let app_for_win = app.clone();
    tauri::async_runtime::spawn(async move {
        phone_mirror::show_phone_mirror_window(&app_for_win);
    });

    let (mut ws_tx, mut ws_rx) = socket.split();

    let write_task = tokio::spawn(async move {
        while let Some(cmd) = cmd_rx.recv().await {
            if ws_tx.send(Message::Text(cmd.into())).await.is_err() {
                break;
            }
        }
    });

    loop {
        if hub.phone_gen.load(Ordering::SeqCst) != gen {
            break;
        }
        tokio::select! {
            _ = &mut close_rx => {
                break;
            }
            next_msg = ws_rx.next() => {
                let Some(Ok(msg)) = next_msg else { break };
                if hub.phone_gen.load(Ordering::SeqCst) != gen {
                    break;
                }
                match msg {
                    Message::Binary(data) => {
                        // 包格式：[0]=0x01, [1..5]=flags(LE u32), [5..13]=ptsUs(LE u64), [13..]=H.264 Annex-B
                        let is_config = if data.len() >= 5 && data[0] == 0x01 {
                            let flags = u32::from_le_bytes([data[1], data[2], data[3], data[4]]);
                            (flags & 2) != 0
                        } else {
                            false
                        };
                        if is_config {
                            *hub.last_config_frame.lock().unwrap() = Some(data.clone());
                            hub.broadcast_ctrl(MirrorOutMsg::Binary(data));
                        } else {
                            hub.broadcast_video(data);
                        }
                    }
                    Message::Text(text) => {
                        let s = text.to_string();
                        if let Ok(v) = serde_json::from_str::<Value>(&s) {
                            if v.get("type").and_then(|t| t.as_str()) == Some("meta") {
                                *hub.last_meta.lock().unwrap() = Some(s.clone());
                            }
                        }
                        hub.broadcast_ctrl(MirrorOutMsg::Text(s));
                    }
                    Message::Ping(_) | Message::Pong(_) => {}
                    Message::Close(_) => break,
                }
            }
        }
    }

    write_task.abort();

    if hub.phone_gen.load(Ordering::SeqCst) == gen {
        hub.phone_connected.store(false, Ordering::SeqCst);
        *hub.phone_tx.lock().unwrap() = None;
        *hub.phone_close_tx.lock().unwrap() = None;
        *hub.last_config_frame.lock().unwrap() = None;
        *hub.last_meta.lock().unwrap() = None;
        log::info!("[MobileMirror] phone disconnected (gen={gen})");
        let _ = app.emit("mobile-mirror-state", json!({ "connected": false }));
        hub.broadcast_ctrl(MirrorOutMsg::Text(
            json!({ "type": "phone_disconnected" }).to_string(),
        ));
    }
}

async fn serve_viewer_socket(socket: WebSocket) {
    let hub = MirrorHub::global();
    let viewer_id = hub.next_viewer_id.fetch_add(1, Ordering::SeqCst);
    let (ctrl_tx, mut ctrl_rx) = mpsc::channel::<MirrorOutMsg>(VIEWER_CTRL_QUEUE_CAP);
    let (video_tx, mut video_rx) = mpsc::channel::<Bytes>(VIEWER_VIDEO_QUEUE_CAP);

    {
        hub.viewers.lock().unwrap().push(ViewerEntry {
            id: viewer_id,
            ctrl_tx: ctrl_tx.clone(),
            video_tx,
        });
    }

    // 立即补发当前连接状态、屏幕元数据、SPS/PPS 并向手机请求一个 IDR 关键帧
    let connected = hub.is_phone_connected();
    let _ = ctrl_tx.try_send(MirrorOutMsg::Text(
        json!({
            "type": if connected { "phone_connected" } else { "phone_disconnected" }
        })
        .to_string(),
    ));
    if let Some(meta) = hub.last_meta.lock().unwrap().clone() {
        let _ = ctrl_tx.try_send(MirrorOutMsg::Text(meta));
    }
    if let Some(cfg) = hub.last_config_frame.lock().unwrap().clone() {
        let _ = ctrl_tx.try_send(MirrorOutMsg::Binary(cfg));
    }
    if connected {
        hub.send_to_phone(json!({ "type": "request_idr" }).to_string());
    }

    let (mut ws_tx, mut ws_rx) = socket.split();

    let write_task = tokio::spawn(async move {
        loop {
            let msg = tokio::select! {
                biased;
                Some(ctrl) = ctrl_rx.recv() => ctrl,
                Some(frame) = video_rx.recv() => MirrorOutMsg::Binary(frame),
                else => break,
            };
            let res = match msg {
                MirrorOutMsg::Text(s) => ws_tx.send(Message::Text(s.into())).await,
                MirrorOutMsg::Binary(b) => ws_tx.send(Message::Binary(b)).await,
            };
            if res.is_err() {
                break;
            }
        }
    });

    while let Some(Ok(msg)) = ws_rx.next().await {
        match msg {
            Message::Text(text) => {
                hub.send_to_phone(text.to_string());
            }
            Message::Close(_) => break,
            _ => {}
        }
    }

    write_task.abort();
    hub.viewers.lock().unwrap().retain(|v| v.id != viewer_id);
}

/// 供 Tauri 命令查询本地投屏连接参数
pub fn get_local_mirror_info() -> Value {
    let srv = MobileServer::global();
    let hub = MirrorHub::global();
    json!({
        "port": srv.port.load(Ordering::SeqCst),
        "token": srv.token.lock().unwrap().clone(),
        "phoneConnected": hub.is_phone_connected(),
        "meta": hub.last_meta_json(),
    })
}
