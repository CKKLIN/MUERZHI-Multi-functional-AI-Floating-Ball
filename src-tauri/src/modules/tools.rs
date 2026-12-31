// 自定义工具模块：扫描特定目录（custom-tools）下的 HTML 文件，每一个 HTML 即为一个独立工具
// 支持自适应读取 <title>、<meta> 元数据，并通过 custom-tool:// 自定义协议加载运行在独立原生窗口中。

use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use tauri::http::{Request, Response, StatusCode};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

/// 自定义工具元信息
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomToolItem {
    pub id: String,
    pub name: String,
    pub file_name: String,
    pub relative_path: String,
    pub absolute_path: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub modified_time: u64,
    pub file_size: u64,
    pub tool_url: Option<String>,
    #[serde(default)]
    pub is_builtin: bool,
}

const BUILTIN_IMAGE_PROCESSOR_REL: &str = "builtin/image-processor.html";
const BUILTIN_IMAGE_PROCESSOR_HTML: &str =
    include_str!("../../../custom-tools/图片视频批量压缩工具.html");

/// 内置常驻工具列表（不依赖 custom-tools 目录，不可删除，随二进制打包）
pub fn builtin_resident_tools() -> Vec<CustomToolItem> {
    let port = crate::modules::agent::server::AgentServer::global()
        .get_port()
        .unwrap_or(crate::modules::agent::server::DEFAULT_PORT);
    vec![
        CustomToolItem {
            id: "builtin_anti_revoke".to_string(),
            name: "防撤回助手".to_string(),
            file_name: "anti-revoke".to_string(),
            relative_path: "builtin://anti-revoke".to_string(),
            absolute_path: String::new(),
            description: Some("支持微信 (3.x/4.x) 与 QQNT 一键开启防撤回补丁与备份还原".to_string()),
            icon: Some("🛡️".to_string()),
            width: Some(860.0),
            height: Some(640.0),
            modified_time: u64::MAX,
            file_size: 0,
            tool_url: None,
            is_builtin: true,
        },
        CustomToolItem {
            id: "builtin_image_processor".to_string(),
            name: "图片与视频批量压缩工具".to_string(),
            file_name: "image-processor.html".to_string(),
            relative_path: BUILTIN_IMAGE_PROCESSOR_REL.to_string(),
            absolute_path: String::new(),
            description: Some("支持图片与视频批量压缩、格式转换、尺寸调整与离线预览".to_string()),
            icon: Some("🖼️".to_string()),
            width: Some(980.0),
            height: Some(720.0),
            modified_time: u64::MAX - 1,
            file_size: BUILTIN_IMAGE_PROCESSOR_HTML.len() as u64,
            tool_url: Some(format!(
                "http://127.0.0.1:{port}/custom-tool/{BUILTIN_IMAGE_PROCESSOR_REL}"
            )),
            is_builtin: true,
        },
    ]
}

/// 自定义工具根目录：
/// 统一放 %APPDATA%\com.muerzhi.aiball\custom-tools（本地运行与下载版一致）
pub fn tools_dir(app: &AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("custom-tools")
}

/// 确保工具目录存在；如果不存在则自动创建，并默认释放一个示例工具
pub fn ensure_tools_dir(app: &AppHandle) -> std::io::Result<PathBuf> {
    let dir = tools_dir(app);
    if !dir.exists() {
        fs::create_dir_all(&dir)?;
        let demo_path = dir.join("calculator.html");
        if !demo_path.exists() {
            let _ = fs::write(&demo_path, DEMO_CALCULATOR_HTML);
        }
    }
    Ok(dir)
}

/// 从 HTML 源码前部提取元数据（title, description, icon, 窗口建议宽高等）
fn parse_html_meta(content: &str) -> (Option<String>, Option<String>, Option<String>, Option<f64>, Option<f64>) {
    let lower = content.to_lowercase();
    
    // 提取 <title>
    let title = if let Some(start_idx) = lower.find("<title") {
        if let Some(tag_end) = lower[start_idx..].find('>') {
            let content_start = start_idx + tag_end + 1;
            if let Some(end_idx) = lower[content_start..].find("</title>") {
                let raw_title = &content[content_start..content_start + end_idx];
                let trimmed = raw_title.trim();
                if !trimmed.is_empty() {
                    Some(trimmed.to_string())
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    // 辅助闭包：查找 <meta name="..." content="..."> 或 <meta content="..." name="...">
    let find_meta_val = |target_name: &str| -> Option<String> {
        let mut cur = &lower[..];
        let original = content;
        let mut orig_offset = 0;

        while let Some(meta_idx) = cur.find("<meta") {
            let meta_str = &cur[meta_idx..];
            let end_bracket = meta_str.find('>')?;
            let tag = &meta_str[..end_bracket];
            let orig_tag = &original[orig_offset + meta_idx..orig_offset + meta_idx + end_bracket];

            if tag.contains(target_name) {
                // 提取 content 属性值
                if let Some(content_attr_idx) = tag.find("content=") {
                    let after_content = orig_tag[content_attr_idx + 8..].trim_start();
                    let quote_char = after_content.chars().next()?;
                    if quote_char == '"' || quote_char == '\'' {
                        let val_part = &after_content[1..];
                        if let Some(end_quote) = val_part.find(quote_char) {
                            return Some(val_part[..end_quote].trim().to_string());
                        }
                    }
                }
            }
            let next_start = meta_idx + end_bracket + 1;
            cur = &cur[next_start..];
            orig_offset += next_start;
        }
        None
    };

    let description = find_meta_val("description");
    let icon = find_meta_val("icon");
    let width = find_meta_val("window-width").and_then(|s| s.parse::<f64>().ok());
    let height = find_meta_val("window-height").and_then(|s| s.parse::<f64>().ok());

    (title, description, icon, width, height)
}

/// 扫描指定路径生成 CustomToolItem
fn build_tool_item(file_path: &Path, rel_path: &str) -> Option<CustomToolItem> {
    let metadata = fs::metadata(file_path).ok()?;
    if !metadata.is_file() {
        return None;
    }

    let file_size = metadata.len();
    let modified_time = metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let file_name = file_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("tool")
        .to_string();

    // 只读取前 16KB 用于提取 meta，避免大文件卡顿
    let mut header_buf = vec![0u8; 16384];
    let bytes_read = match fs::File::open(file_path) {
        Ok(mut f) => {
            use std::io::Read;
            f.read(&mut header_buf).unwrap_or(0)
        }
        Err(_) => 0,
    };
    header_buf.truncate(bytes_read);
    let header_str = String::from_utf8_lossy(&header_buf);

    let (meta_title, description, icon, width, height) = parse_html_meta(&header_str);

    // 如果 HTML 没设置 <title>，回退使用文件名
    let name = meta_title.unwrap_or_else(|| {
        let stem = file_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("未命名工具");
        if stem.eq_ignore_ascii_case("index") {
            // 如果是 index.html，优先用父目录名作为工具名
            if let Some(parent_name) = file_path.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()) {
                return parent_name.to_string();
            }
        }
        stem.replace(['-', '_'], " ")
    });

    let id = rel_path.replace(['\\', '/', '.', ' '], "_");
    let clean_rel = rel_path.replace('\\', "/");
    let encoded_rel = clean_rel
        .split('/')
        .map(encode_uri_segment)
        .collect::<Vec<_>>()
        .join("/");
    let port = crate::modules::agent::server::AgentServer::global()
        .get_port()
        .unwrap_or(crate::modules::agent::server::DEFAULT_PORT);
    let tool_url = Some(format!("http://127.0.0.1:{port}/custom-tool/{encoded_rel}"));

    Some(CustomToolItem {
        id,
        name,
        file_name,
        relative_path: clean_rel,
        absolute_path: file_path.to_string_lossy().to_string(),
        description,
        icon,
        width,
        height,
        modified_time,
        file_size,
        tool_url,
        is_builtin: false,
    })
}

/// 扫描工具目录，返回所有工具列表（同步版本，供托盘菜单与内部快速调用）
pub fn list_custom_tools_sync(app: &AppHandle) -> Vec<CustomToolItem> {
    let mut tools = builtin_resident_tools();
    let dir = match ensure_tools_dir(app) {
        Ok(d) => d,
        Err(_) => return tools,
    };

    let entries = match fs::read_dir(&dir) {
        Ok(e) => e,
        Err(_) => return tools,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                let ext_lower = ext.to_lowercase();
                if ext_lower == "html" || ext_lower == "htm" {
                    if path.file_name().and_then(|n| n.to_str()) == Some("图片视频批量压缩工具.html") {
                        continue;
                    }
                    if let Some(rel) = path.strip_prefix(&dir).ok().and_then(|p| p.to_str()) {
                        if let Some(tool) = build_tool_item(&path, rel) {
                            tools.push(tool);
                        }
                    }
                }
            }
        } else if path.is_dir() {
            // 扫描一层子目录内的 index.html / index.htm
            for index_name in &["index.html", "index.htm"] {
                let index_file = path.join(index_name);
                if index_file.is_file() {
                    if let Some(rel) = index_file.strip_prefix(&dir).ok().and_then(|p| p.to_str()) {
                        if let Some(tool) = build_tool_item(&index_file, rel) {
                            tools.push(tool);
                        }
                    }
                    break;
                }
            }
        }
    }

    // 按修改时间倒序排列（最近更新的排前面，常驻工具置顶）
    tools.sort_by(|a, b| b.is_builtin.cmp(&a.is_builtin).then_with(|| b.modified_time.cmp(&a.modified_time)));
    tools
}

/// 扫描工具目录，返回所有工具列表
#[tauri::command]
pub async fn list_custom_tools(app: AppHandle) -> Result<Vec<CustomToolItem>, String> {
    let app_clone = app.clone();
    let tools = tokio::task::spawn_blocking(move || {
        list_custom_tools_sync(&app_clone)
    })
    .await
    .map_err(|e| e.to_string())?;

    crate::update_tray_menu(&app);
    Ok(tools)
}

/// 打开自定义工具存放目录（系统资源管理器）
#[tauri::command]
pub async fn open_custom_tools_dir(app: AppHandle) -> Result<(), String> {
    let dir = ensure_tools_dir(&app).map_err(|e| e.to_string())?;
    let path_str = dir.to_string_lossy().to_string();
    app.opener()
        .open_path(&path_str, None::<&str>)
        .map_err(|e| e.to_string())
}

/// 在文件资源管理器中定位并选中指定工具文件
#[tauri::command]
pub async fn locate_custom_tool(app: AppHandle, relative_path: String) -> Result<(), String> {
    let dir = tools_dir(&app);
    let target = dir.join(&relative_path);
    if !target.exists() {
        return Err("文件不存在".to_string());
    }
    app.opener()
        .reveal_item_in_dir(target)
        .map_err(|e| e.to_string())
}

/// 在默认浏览器中直接打开工具
#[tauri::command]
pub async fn open_custom_tool_in_browser(app: AppHandle, relative_path: String) -> Result<(), String> {
    let dir = tools_dir(&app);
    let target = dir.join(&relative_path);
    if !target.exists() {
        return Err("文件不存在".to_string());
    }
    let target_str = target.to_string_lossy().to_string();
    app.opener()
        .open_path(&target_str, None::<&str>)
        .map_err(|e| e.to_string())
}

/// 删除指定工具
#[tauri::command]
pub async fn delete_custom_tool(app: AppHandle, relative_path: String) -> Result<(), String> {
    let app_clone = app.clone();
    tokio::task::spawn_blocking(move || {
        let dir = tools_dir(&app_clone);
        let target = dir.join(&relative_path);
        
        // 安全检查：目标必须在 tools_dir 内
        let canonical_dir = dir.canonicalize().map_err(|e| e.to_string())?;
        let canonical_target = target.canonicalize().map_err(|e| e.to_string())?;
        if !canonical_target.starts_with(&canonical_dir) {
            return Err("非法的文件路径".to_string());
        }

        if canonical_target.is_file() {
            fs::remove_file(canonical_target).map_err(|e| e.to_string())?;
            Ok(())
        } else {
            Err("指定的工具不是有效文件".to_string())
        }
    })
    .await
    .map_err(|e| e.to_string())??;

    crate::update_tray_menu(&app);
    Ok(())
}

/// 快速创建一个示例小工具（若已存在同名工具则自动递增序号）
#[tauri::command]
pub async fn create_demo_custom_tool(app: AppHandle) -> Result<CustomToolItem, String> {
    let app_clone = app.clone();
    let tool = tokio::task::spawn_blocking(move || {
        let dir = ensure_tools_dir(&app_clone).map_err(|e| e.to_string())?;
        let mut idx = 1;
        let mut file_name = "clock_timer.html".to_string();
        while dir.join(&file_name).exists() {
            idx += 1;
            file_name = format!("clock_timer_{idx}.html");
        }

        let full_path = dir.join(&file_name);
        fs::write(&full_path, DEMO_CLOCK_HTML).map_err(|e| e.to_string())?;

        build_tool_item(&full_path, &file_name).ok_or_else(|| "生成工具元信息失败".to_string())
    })
    .await
    .map_err(|e| e.to_string())??;

    crate::update_tray_menu(&app);
    Ok(tool)
}

static PENDING_MAIN_TOOLS: std::sync::OnceLock<std::sync::Mutex<Vec<CustomToolItem>>> =
    std::sync::OnceLock::new();
static DETACH_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static DETACHED_TOOLS: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<String, CustomToolItem>>,
> = std::sync::OnceLock::new();

fn push_pending_tool_into(queue: &mut Vec<CustomToolItem>, tool: CustomToolItem) {
    queue.retain(|item| item.id != tool.id);
    queue.push(tool);
}

fn clear_pending_tool_in(queue: &mut Vec<CustomToolItem>, id: &str) {
    queue.retain(|item| item.id != id);
}

fn take_all_pending_tools_from(queue: &mut Vec<CustomToolItem>) -> Vec<CustomToolItem> {
    std::mem::take(queue)
}

pub fn set_last_tool(tool: CustomToolItem) {
    let mutex = PENDING_MAIN_TOOLS.get_or_init(|| std::sync::Mutex::new(Vec::new()));
    push_pending_tool_into(&mut mutex.lock().unwrap(), tool);
}

#[tauri::command]
pub fn get_initial_tool_tab(window: tauri::WebviewWindow) -> Option<CustomToolItem> {
    let label = window.label();
    if label == "tool-runner" {
        let mut guard = PENDING_MAIN_TOOLS.get()?.lock().unwrap();
        if guard.is_empty() {
            return None;
        }
        return Some(guard.remove(0));
    }
    DETACHED_TOOLS
        .get()
        .and_then(|m| m.lock().unwrap().remove(label))
}

#[tauri::command]
pub fn take_pending_tool_tabs(window: tauri::WebviewWindow) -> Vec<CustomToolItem> {
    let label = window.label();
    if label == "tool-runner" {
        return PENDING_MAIN_TOOLS
            .get()
            .map(|m| take_all_pending_tools_from(&mut m.lock().unwrap()))
            .unwrap_or_default();
    }
    DETACHED_TOOLS
        .get()
        .and_then(|m| m.lock().unwrap().remove(label))
        .into_iter()
        .collect()
}

#[tauri::command]
pub fn ack_tool_tab(window: tauri::WebviewWindow, id: String) {
    if window.label() != "tool-runner" {
        return;
    }
    if let Some(mutex) = PENDING_MAIN_TOOLS.get() {
        clear_pending_tool_in(&mut mutex.lock().unwrap(), &id);
    }
}

/// 在共用多标签原生桌面窗口中运行自定义工具（所有工具共用同一个窗口，顶部 Tab 来回切换）
#[tauri::command]
pub async fn open_custom_tool(app: AppHandle, relative_path: String) -> Result<(), String> {
    use tauri::Emitter;

    // 内置常驻工具直接构造元数据并打开多标签窗口
    let tool_item = if let Some(builtin) = builtin_resident_tools()
        .into_iter()
        .find(|t| t.relative_path == relative_path)
    {
        builtin
    } else {
        let dir = ensure_tools_dir(&app).map_err(|e| e.to_string())?;
        let target = dir.join(&relative_path);
        if !target.is_file() {
            return Err("工具文件不存在".to_string());
        }

        // 提取工具 meta
        build_tool_item(&target, &relative_path)
            .ok_or_else(|| "读取工具信息失败".to_string())?
    };

    set_last_tool(tool_item.clone());

    // 打开或聚焦共用窗口 tool-runner
    crate::modules::windows::open_or_focus(&app, "tool-runner", "/tool-runner");

    // 仅向主多标签宿主窗口 tool-runner 发送标签事件（已拖出的独立窗口保持隔离）
    let payload = serde_json::to_value(&tool_item).unwrap_or_default();
    if let Some(win) = app.get_webview_window("tool-runner") {
        let _ = win.emit("open-tool-tab", payload);
    }

    Ok(())
}

/// 将指定工具标签页拖出为独立运行窗口
#[tauri::command]
pub async fn detach_tool_tab(
    app: AppHandle,
    tool: CustomToolItem,
    screen_x: Option<f64>,
    screen_y: Option<f64>,
) -> Result<(), String> {
    // 防止已拖出的工具仍留在主窗口待消费队列中，导致主窗口重获焦点时重复打开
    if let Some(mutex) = PENDING_MAIN_TOOLS.get() {
        clear_pending_tool_in(&mut mutex.lock().unwrap(), &tool.id);
    }

    let seq = DETACH_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let label = format!("tool-runner-{seq}");

    DETACHED_TOOLS
        .get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
        .lock()
        .unwrap()
        .insert(label.clone(), tool.clone());

    let url = if cfg!(dev) {
        tauri::WebviewUrl::External(
            "http://127.0.0.1:21047/#/tool-runner"
                .parse()
                .expect("valid url"),
        )
    } else {
        tauri::WebviewUrl::App("index.html#/tool-runner".into())
    };

    let win_w = tool.width.unwrap_or(800.0).clamp(480.0, 1400.0);
    let win_h = tool.height.unwrap_or(560.0).clamp(360.0, 1000.0);
    let mut builder = tauri::WebviewWindowBuilder::new(&app, &label, url)
        .title(format!("{} - 小工具", tool.name))
        .inner_size(win_w, win_h)
        .decorations(false)
        .resizable(true)
        .maximizable(true)
        .minimizable(true)
        .skip_taskbar(false)
        .visible(false)
        .transparent(true)
        .shadow(false);

    if let (Some(sx), Some(sy)) = (screen_x, screen_y) {
        builder = builder.position(sx - 120.0, sy - 20.0);
    }

    let win = builder
        .build()
        .map_err(|e| format!("创建独立工具窗口失败: {e}"))?;

    crate::modules::windows::apply_window_corners(&win);
    crate::modules::windows::attach_tool_runner_surface_guard(&app, &win);

    let label_cleanup = label.clone();
    let app_cleanup = app.clone();
    win.on_window_event(move |ev| {
        if matches!(ev, tauri::WindowEvent::Destroyed) {
            if let Some(map) = DETACHED_TOOLS.get() {
                map.lock().unwrap().remove(&label_cleanup);
            }
            let app_refresh = app_cleanup.clone();
            let _ = app_cleanup.run_on_main_thread(move || {
                if let Some(main_runner) = app_refresh.get_webview_window("tool-runner") {
                    crate::modules::windows::refresh_webview_surface(&main_runner);
                }
            });
        }
    });

    // 同步刷新原宿主窗口合成表面，避免子窗建窗/泵消息后原透明窗表面停滞
    let app_main_refresh = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(main_runner) = app_main_refresh.get_webview_window("tool-runner") {
            crate::modules::windows::refresh_webview_surface(&main_runner);
        }
    });

    let app_fb = app.clone();
    let label_fb = label.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(1800)).await;
        if let Some(w) = app_fb.get_webview_window(&label_fb) {
            if !w.is_visible().unwrap_or(false) {
                crate::modules::windows::show_and_refresh(&w);
                if let Some(main_runner) = app_fb.get_webview_window("tool-runner") {
                    crate::modules::windows::refresh_webview_surface(&main_runner);
                }
            }
        }
    });

    Ok(())
}

/// 读取工具的完整文本内容（供前端加载或调试备用）
#[tauri::command]
pub async fn read_custom_tool_content(
    app: AppHandle,
    relative_path: String,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let dir = tools_dir(&app);
        let target = dir.join(&relative_path);
        let canonical_dir = dir.canonicalize().map_err(|e| e.to_string())?;
        let canonical_target = target.canonicalize().map_err(|e| e.to_string())?;
        if !canonical_target.starts_with(&canonical_dir) || !canonical_target.is_file() {
            return Err("非法的文件路径或文件不存在".to_string());
        }
        fs::read_to_string(canonical_target).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// custom-tool:// 自定义协议处理器
pub fn handle_custom_tool(app: &AppHandle, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let uri = request.uri().to_string();
    let decoded_path = match parse_uri_path(&uri) {
        Some(p) => p,
        None => {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(b"Bad Request".to_vec())
                .unwrap();
        }
    };

    if decoded_path == BUILTIN_IMAGE_PROCESSOR_REL {
        return Response::builder()
            .status(StatusCode::OK)
            .header("Content-Type", "text/html; charset=utf-8")
            .header("Access-Control-Allow-Origin", "*")
            .body(BUILTIN_IMAGE_PROCESSOR_HTML.as_bytes().to_vec())
            .unwrap();
    }

    let base_dir = tools_dir(app);
    let target = base_dir.join(&decoded_path);

    // 安全检查：防目录穿越
    let canonical_base = match base_dir.canonicalize() {
        Ok(b) => b,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(b"Tools directory not found".to_vec())
                .unwrap();
        }
    };

    let canonical_target = match target.canonicalize() {
        Ok(t) => t,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(format!("File not found: {decoded_path}").into_bytes())
                .unwrap();
        }
    };

    if !canonical_target.starts_with(&canonical_base) || !canonical_target.is_file() {
        return Response::builder()
            .status(StatusCode::FORBIDDEN)
            .body(b"Forbidden".to_vec())
            .unwrap();
    }

    let mime = tool_mime_of(&canonical_target);

    match fs::read(&canonical_target) {
        Ok(data) => Response::builder()
            .status(StatusCode::OK)
            .header("Content-Type", mime)
            .header("Access-Control-Allow-Origin", "*")
            .body(data)
            .unwrap(),
        Err(e) => Response::builder()
            .status(StatusCode::INTERNAL_SERVER_ERROR)
            .body(e.to_string().into_bytes())
            .unwrap(),
    }
}

/// 为 Agent HTTP 服务提供 /custom-tool/* 静态文件响应
pub fn serve_tool_file_http(app: &AppHandle, raw_path: &str) -> axum::response::Response {
    use axum::response::IntoResponse;

    let decoded_path = percent_decode(raw_path.trim_start_matches('/'));
    if decoded_path == BUILTIN_IMAGE_PROCESSOR_REL {
        let mut resp = (
            axum::http::StatusCode::OK,
            BUILTIN_IMAGE_PROCESSOR_HTML.as_bytes().to_vec(),
        )
            .into_response();
        resp.headers_mut().insert(
            axum::http::header::CONTENT_TYPE,
            axum::http::HeaderValue::from_static("text/html; charset=utf-8"),
        );
        resp.headers_mut().insert(
            axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN,
            axum::http::HeaderValue::from_static("*"),
        );
        return resp;
    }
    let base_dir = tools_dir(app);
    let target = base_dir.join(&decoded_path);

    // 安全检查：防目录穿越
    let canonical_base = match base_dir.canonicalize() {
        Ok(b) => b,
        Err(_) => {
            return (
                axum::http::StatusCode::NOT_FOUND,
                "Tools directory not found",
            )
                .into_response();
        }
    };

    let canonical_target = match target.canonicalize() {
        Ok(t) => t,
        Err(_) => {
            return (
                axum::http::StatusCode::NOT_FOUND,
                format!("File not found: {decoded_path}"),
            )
                .into_response();
        }
    };

    if !canonical_target.starts_with(&canonical_base) || !canonical_target.is_file() {
        return (axum::http::StatusCode::FORBIDDEN, "Forbidden").into_response();
    }

    let mime = tool_mime_of(&canonical_target);

    match fs::read(&canonical_target) {
        Ok(data) => {
            let mut resp = (axum::http::StatusCode::OK, data).into_response();
            if let Ok(val) = axum::http::HeaderValue::from_str(mime) {
                resp.headers_mut().insert(axum::http::header::CONTENT_TYPE, val);
            }
            resp.headers_mut().insert(
                axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN,
                axum::http::HeaderValue::from_static("*"),
            );
            resp
        }
        Err(e) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            e.to_string(),
        )
            .into_response(),
    }
}

/// 解析 custom-tool://localhost/{path}
fn parse_uri_path(uri: &str) -> Option<String> {
    let after_scheme = uri.split_once("://").map(|(_, rest)| rest)?;
    let slash = after_scheme.find('/')?;
    let raw = &after_scheme[slash + 1..];
    let decoded = percent_decode(raw);
    let trimmed = decoded.trim_start_matches('/').to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

/// 简单且健壮的 percent decode
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).replace('\\', "/")
}

/// 对 URL 单段进行编码
fn encode_uri_segment(seg: &str) -> String {
    seg.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// 常见工具文件 MIME 类型判断
fn tool_mime_of(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "txt" => "text/plain; charset=utf-8",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

/// 默认内置示例小工具 1：极简拟物计算器
const DEMO_CALCULATOR_HTML: &str = r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
  <meta charset="UTF-8">
  <title>快捷拟物计算器</title>
  <meta name="description" content="简洁高效的极简拟物计算器小工具，支持键盘快捷键">
  <meta name="window-width" content="360">
  <meta name="window-height" content="520">
  <style>
    * { box-sizing: border-box; margin: 0; padding: 0; user-select: none; }
    body {
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
      background: #f4f5f8;
      display: flex;
      flex-direction: column;
      height: 100vh;
      padding: 16px;
      color: #2c3e50;
    }
    .header {
      font-size: 13px;
      font-weight: 600;
      color: #7f8c8d;
      margin-bottom: 8px;
      display: flex;
      justify-content: space-between;
    }
    .display {
      background: #ffffff;
      border-radius: 14px;
      padding: 16px;
      text-align: right;
      box-shadow: 0 4px 12px rgba(0,0,0,0.04), inset 0 1px 2px rgba(0,0,0,0.02);
      margin-bottom: 16px;
      flex: 0 0 84px;
      display: flex;
      flex-direction: column;
      justify-content: flex-end;
    }
    .history { font-size: 13px; color: #95a5a6; height: 18px; overflow: hidden; }
    .screen { font-size: 32px; font-weight: 700; color: #2c3e50; overflow: hidden; text-overflow: ellipsis; }
    .keys {
      display: grid;
      grid-template-columns: repeat(4, 1fr);
      gap: 10px;
      flex: 1;
    }
    button {
      border: none;
      border-radius: 12px;
      font-size: 18px;
      font-weight: 600;
      cursor: pointer;
      background: #ffffff;
      color: #34495e;
      box-shadow: 0 2px 6px rgba(0,0,0,0.04), 0 1px 2px rgba(0,0,0,0.02);
      transition: all 0.1s ease;
    }
    button:hover { background: #f8f9fa; transform: translateY(-1px); }
    button:active { transform: translateY(1px); box-shadow: none; }
    button.op { background: #eef2f7; color: #6876A4; font-weight: 700; }
    button.op:hover { background: #e2e8f0; }
    button.equal { background: #6876A4; color: #ffffff; }
    button.equal:hover { background: #576591; }
    button.clear { background: #fee2e2; color: #ef4444; }
    button.clear:hover { background: #fecaca; }
  </style>
</head>
<body>
  <div class="header">
    <span>快捷计算器</span>
    <span>MUERZHI 工具</span>
  </div>
  <div class="display">
    <div class="history" id="history"></div>
    <div class="screen" id="screen">0</div>
  </div>
  <div class="keys">
    <button class="clear" onclick="clearAll()">C</button>
    <button class="op" onclick="deleteLast()">DEL</button>
    <button class="op" onclick="inputOp('%')">%</button>
    <button class="op" onclick="inputOp('/')">÷</button>

    <button onclick="inputNum('7')">7</button>
    <button onclick="inputNum('8')">8</button>
    <button onclick="inputNum('9')">9</button>
    <button class="op" onclick="inputOp('*')">×</button>

    <button onclick="inputNum('4')">4</button>
    <button onclick="inputNum('5')">5</button>
    <button onclick="inputNum('6')">6</button>
    <button class="op" onclick="inputOp('-')">-</button>

    <button onclick="inputNum('1')">1</button>
    <button onclick="inputNum('2')">2</button>
    <button onclick="inputNum('3')">3</button>
    <button class="op" onclick="inputOp('+')">+</button>

    <button onclick="inputNum('0')">0</button>
    <button onclick="inputNum('.')">.</button>
    <button class="equal" style="grid-column: span 2;" onclick="calculate()">=</button>
  </div>

  <script>
    let cur = '0', prev = '', op = '';
    const screen = document.getElementById('screen');
    const hist = document.getElementById('history');

    function update() {
      screen.textContent = cur;
      hist.textContent = op ? `${prev} ${op}` : '';
    }
    function inputNum(n) {
      if (cur === '0' && n !== '.') cur = n;
      else if (n === '.' && cur.includes('.')) return;
      else cur += n;
      update();
    }
    function inputOp(o) {
      if (op && prev) calculate();
      op = o; prev = cur; cur = '0';
      update();
    }
    function clearAll() { cur = '0'; prev = ''; op = ''; update(); }
    function deleteLast() {
      cur = cur.length > 1 ? cur.slice(0, -1) : '0';
      update();
    }
    function calculate() {
      if (!op || !prev) return;
      let a = parseFloat(prev), b = parseFloat(cur), res = 0;
      if (op === '+') res = a + b;
      else if (op === '-') res = a - b;
      else if (op === '*') res = a * b;
      else if (op === '/') res = b !== 0 ? a / b : '错误';
      else if (op === '%') res = a % b;
      cur = String(res); prev = ''; op = '';
      update();
    }
    window.addEventListener('keydown', (e) => {
      if (e.key >= '0' && e.key <= '9') inputNum(e.key);
      else if (e.key === '.') inputNum('.');
      else if (['+', '-', '*', '/'].includes(e.key)) inputOp(e.key);
      else if (e.key === 'Enter' || e.key === '=') calculate();
      else if (e.key === 'Backspace') deleteLast();
      else if (e.key === 'Escape') clearAll();
    });
  </script>
</body>
</html>
"#;

/// 默认内置示例小工具 2：极简番茄钟与灵感时钟
const DEMO_CLOCK_HTML: &str = r#"<!DOCTYPE html>
<html lang="zh-CN">
<head>
  <meta charset="UTF-8">
  <title>极简桌面时钟 & 番茄钟</title>
  <meta name="description" content="美观柔和的莫兰迪风格桌面时钟与专注番茄钟">
  <meta name="window-width" content="420">
  <meta name="window-height" content="360">
  <style>
    * { box-sizing: border-box; margin: 0; padding: 0; user-select: none; }
    body {
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
      background: linear-gradient(135deg, #f5f6f9 0%, #e9ecf2 100%);
      color: #333d47;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      height: 100vh;
      text-align: center;
      padding: 20px;
    }
    .date { font-size: 14px; font-weight: 500; color: #8893a4; margin-bottom: 6px; }
    .clock { font-size: 52px; font-weight: 700; color: #2c3642; font-variant-numeric: tabular-nums; margin-bottom: 20px; }
    .card {
      background: rgba(255, 255, 255, 0.85);
      backdrop-filter: blur(8px);
      padding: 16px 24px;
      border-radius: 16px;
      box-shadow: 0 4px 16px rgba(0,0,0,0.05);
      width: 100%;
      max-width: 320px;
    }
    .timer-title { font-size: 13px; font-weight: 600; color: #6876A4; margin-bottom: 8px; }
    .timer-time { font-size: 28px; font-weight: 700; color: #434c56; margin-bottom: 12px; }
    .btn-group { display: flex; gap: 8px; justify-content: center; }
    button {
      border: none;
      padding: 6px 14px;
      border-radius: 8px;
      font-size: 12px;
      font-weight: 600;
      cursor: pointer;
      background: #6876A4;
      color: #fff;
      transition: all 0.2s;
    }
    button:hover { background: #55628d; }
    button.secondary { background: #e2e6ea; color: #495057; }
    button.secondary:hover { background: #d5dae0; }
  </style>
</head>
<body>
  <div class="date" id="date">2026年11月25日 星期三</div>
  <div class="clock" id="clock">00:00:00</div>
  <div class="card">
    <div class="timer-title">⏱️ 专注番茄钟 (25分钟)</div>
    <div class="timer-time" id="timer">25:00</div>
    <div class="btn-group">
      <button id="startBtn" onclick="toggleTimer()">开始专注</button>
      <button class="secondary" onclick="resetTimer()">重置</button>
    </div>
  </div>

  <script>
    function updateClock() {
      const now = new Date();
      document.getElementById('clock').textContent = now.toTimeString().split(' ')[0];
      const opt = { year: 'numeric', month: 'long', day: 'numeric', weekday: 'long' };
      document.getElementById('date').textContent = now.toLocaleDateString('zh-CN', opt);
    }
    setInterval(updateClock, 1000);
    updateClock();

    let timeLeft = 25 * 60;
    let timerId = null;
    function renderTimer() {
      const m = String(Math.floor(timeLeft / 60)).padStart(2, '0');
      const s = String(timeLeft % 60).padStart(2, '0');
      document.getElementById('timer').textContent = `${m}:${s}`;
    }
    function toggleTimer() {
      const btn = document.getElementById('startBtn');
      if (timerId) {
        clearInterval(timerId);
        timerId = null;
        btn.textContent = '继续';
      } else {
        btn.textContent = '暂停';
        timerId = setInterval(() => {
          if (timeLeft > 0) {
            timeLeft--;
            renderTimer();
          } else {
            clearInterval(timerId);
            timerId = null;
            btn.textContent = '开始专注';
            alert('🎉 恭喜完成一次番茄钟专注！');
          }
        }, 1000);
      }
    }
    function resetTimer() {
      if (timerId) clearInterval(timerId);
      timerId = null;
      timeLeft = 25 * 60;
      renderTimer();
      document.getElementById('startBtn').textContent = '开始专注';
    }
    renderTimer();
  </script>
</body>
</html>
"#;

/// 自定义工具本地选择的文件信息
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedToolFile {
    pub path: String,
    pub name: String,
    pub is_binary: bool,
    pub content: String,
}

const DEFAULT_PICK_EXTENSIONS: &[&str] = &["html", "htm", "png", "jpg", "jpeg", "gif", "webp"];

fn normalize_pick_extensions(extensions: Option<Vec<String>>) -> Vec<String> {
    extensions
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| DEFAULT_PICK_EXTENSIONS.iter().map(|s| (*s).to_string()).collect())
}

async fn read_picked_tool_file(
    file_path: tauri_plugin_dialog::FilePath,
) -> Result<PickedToolFile, String> {
    let path_buf = file_path
        .into_path()
        .map_err(|e| format!("解析文件路径失败: {e}"))?;
    let path_str = path_buf.to_string_lossy().to_string();
    let name = path_buf
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());

    let ext = path_buf
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let is_image = matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp");
    if is_image {
        let bytes = tokio::task::spawn_blocking(move || fs::read(&path_buf))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| format!("读取图片失败: {e}"))?;
        let mime = tool_mime_of(Path::new(&name));
        let b64 = STANDARD.encode(bytes);
        Ok(PickedToolFile {
            path: path_str,
            name,
            is_binary: true,
            content: format!("data:{mime};base64,{b64}"),
        })
    } else {
        let text = tokio::task::spawn_blocking(move || fs::read_to_string(&path_buf))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| format!("读取文本文件失败: {e}"))?;
        Ok(PickedToolFile {
            path: path_str,
            name,
            is_binary: false,
            content: text,
        })
    }
}

/// 通过系统原生文件选择对话框选择本地文件并读取内容（用于突破跨域 iframe 的 File System Access 限制）
#[tauri::command]
pub async fn pick_tool_local_file(
    app: AppHandle,
    extensions: Option<Vec<String>>,
) -> Result<Option<PickedToolFile>, String> {
    let exts = normalize_pick_extensions(extensions);

    let picked = tokio::task::spawn_blocking(move || {
        let ext_refs: Vec<&str> = exts.iter().map(|s| s.as_str()).collect();
        app.dialog()
            .file()
            .add_filter("支持的文件", &ext_refs)
            .blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;

    let Some(file_path) = picked else {
        return Ok(None);
    };

    read_picked_tool_file(file_path).await.map(Some)
}

/// 通过系统原生文件选择对话框多选本地文件并读取内容
#[tauri::command]
pub async fn pick_tool_local_files(
    app: AppHandle,
    extensions: Option<Vec<String>>,
) -> Result<Vec<PickedToolFile>, String> {
    let exts = normalize_pick_extensions(extensions);

    let picked = tokio::task::spawn_blocking(move || {
        let ext_refs: Vec<&str> = exts.iter().map(|s| s.as_str()).collect();
        app.dialog()
            .file()
            .add_filter("支持的文件", &ext_refs)
            .blocking_pick_files()
    })
    .await
    .map_err(|e| e.to_string())?;

    let Some(file_paths) = picked else {
        return Ok(Vec::new());
    };

    let mut results = Vec::with_capacity(file_paths.len());
    for file_path in file_paths {
        results.push(read_picked_tool_file(file_path).await?);
    }
    Ok(results)
}

/// 将自定义工具编辑后的内容直接覆盖写回原本地文件
#[tauri::command]
pub async fn write_tool_local_file(path: String, content: String) -> Result<(), String> {
    let trimmed = path.trim().to_string();
    if trimmed.is_empty() {
        return Err("文件路径不能为空".to_string());
    }
    tokio::task::spawn_blocking(move || {
        let target = PathBuf::from(&trimmed);
        if target.exists() && !target.is_file() {
            return Err("目标路径不是有效文件".to_string());
        }
        if let Some(parent) = target.parent() {
            if !parent.exists() {
                return Err("目标目录不存在".to_string());
            }
        }
        fs::write(&target, content.as_bytes()).map_err(|e| format!("写入文件失败: {e}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_html_metadata() {
        let sample = r#"<!DOCTYPE html>
<html>
<head>
  <title>我的小工具</title>
  <meta name="description" content="测试小工具的简介">
  <meta name="icon" content="🚀">
  <meta name="window-width" content="640">
  <meta name="window-height" content="480">
</head>
<body><h1>Hello</h1></body>
</html>"#;
        let (title, desc, icon, w, h) = parse_html_meta(sample);
        assert_eq!(title.as_deref(), Some("我的小工具"));
        assert_eq!(desc.as_deref(), Some("测试小工具的简介"));
        assert_eq!(icon.as_deref(), Some("🚀"));
        assert_eq!(w, Some(640.0));
        assert_eq!(h, Some(480.0));
    }

    #[test]
    fn parses_uri_path_correctly() {
        let uri = "custom-tool://localhost/sub/my-tool.html";
        assert_eq!(parse_uri_path(uri).as_deref(), Some("sub/my-tool.html"));

        let uri_encoded = "custom-tool://localhost/%E6%B5%8B%E8%AF%95.html";
        assert_eq!(parse_uri_path(uri_encoded).as_deref(), Some("测试.html"));
    }

    #[test]
    fn detects_mime_types() {
        assert_eq!(tool_mime_of(Path::new("index.html")), "text/html; charset=utf-8");
        assert_eq!(tool_mime_of(Path::new("style.css")), "text/css; charset=utf-8");
        assert_eq!(tool_mime_of(Path::new("app.js")), "text/javascript; charset=utf-8");
        assert_eq!(tool_mime_of(Path::new("icon.png")), "image/png");
        assert_eq!(tool_mime_of(Path::new("logo.svg")), "image/svg+xml");
    }

    #[test]
    fn test_tool_menu_display_name_truncation() {
        let short_name = "计算器";
        let display_short = if short_name.chars().count() > 28 {
            format!("{}...", short_name.chars().take(27).collect::<String>())
        } else {
            short_name.to_string()
        };
        assert_eq!(display_short, "计算器");

        let long_name = "这是一个名字超级超级超级超级超级长长长长长长长长长的工具名称";
        let display_long = if long_name.chars().count() > 28 {
            format!("{}...", long_name.chars().take(27).collect::<String>())
        } else {
            long_name.to_string()
        };
        assert_eq!(display_long.chars().count(), 30);
        assert!(display_long.ends_with("..."));
    }

    fn make_dummy_tool(id: &str, name: &str) -> CustomToolItem {
        CustomToolItem {
            id: id.to_string(),
            name: name.to_string(),
            file_name: format!("{id}.html"),
            relative_path: format!("{id}.html"),
            absolute_path: String::new(),
            description: None,
            icon: None,
            width: None,
            height: None,
            modified_time: 0,
            file_size: 0,
            tool_url: None,
            is_builtin: false,
        }
    }

    #[test]
    fn pending_tools_are_consumed_and_cleared_on_ack_or_detach() {
        let mut queue = Vec::new();
        push_pending_tool_into(&mut queue, make_dummy_tool("t1", "图片热区"));
        push_pending_tool_into(&mut queue, make_dummy_tool("t2", "商品编码提取"));
        // 重复打开同 id 应去重并移至队尾
        push_pending_tool_into(&mut queue, make_dummy_tool("t1", "图片热区"));
        assert_eq!(
            queue.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            vec!["t2", "t1"]
        );

        // 消费一次后应清空，防止旧窗口重新聚焦时复开已拖出的工具
        let drained = take_all_pending_tools_from(&mut queue);
        assert_eq!(drained.len(), 2);
        assert!(take_all_pending_tools_from(&mut queue).is_empty());

        // 若通过 ack 或 detach 单独移除，队列应同步清除
        push_pending_tool_into(&mut queue, make_dummy_tool("t2", "商品编码提取"));
        clear_pending_tool_in(&mut queue, "t2");
        assert!(take_all_pending_tools_from(&mut queue).is_empty());
    }
}

