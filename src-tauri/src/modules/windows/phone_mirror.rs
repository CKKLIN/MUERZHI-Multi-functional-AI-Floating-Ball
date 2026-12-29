// 手机投屏独立窗口（phone-mirror）
// 无边框透明圆角窗口，承载 WebCodecs H.264 硬解画面与鼠标/键盘反控。

use super::{apply_window_corners, show_and_refresh};
use serde_json::Value;
use tauri::{AppHandle, LogicalSize, Manager, Size, WebviewUrl, WebviewWindowBuilder};

pub const PHONE_MIRROR_LABEL: &str = "phone-mirror";

pub fn show_phone_mirror_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(PHONE_MIRROR_LABEL) {
        show_and_refresh(&win);
        return;
    }

    match WebviewWindowBuilder::new(
        app,
        PHONE_MIRROR_LABEL,
        WebviewUrl::App("windows/phone-mirror.html".into()),
    )
    .title("手机投屏 · MUERZHI")
    .inner_size(390.0, 790.0)
    .min_inner_size(280.0, 420.0)
    .resizable(true)
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .visible(false)
    .center()
    .build()
    {
        Ok(win) => {
            apply_window_corners(&win);
            show_and_refresh(&win);
        }
        Err(e) => {
            log::error!("[PhoneMirror] failed to create window: {e}");
        }
    }
}

#[tauri::command]
pub fn open_phone_mirror_window(app: AppHandle) {
    show_phone_mirror_window(&app);
}

#[tauri::command]
pub fn close_phone_mirror_window(app: AppHandle) {
    if let Some(win) = app.get_webview_window(PHONE_MIRROR_LABEL) {
        let _ = win.close();
    }
}

#[tauri::command]
pub fn get_phone_mirror_info() -> Value {
    crate::modules::mobile_mirror::get_local_mirror_info()
}

#[tauri::command]
pub fn set_phone_mirror_always_on_top(app: AppHandle, on_top: bool) {
    if let Some(win) = app.get_webview_window(PHONE_MIRROR_LABEL) {
        let _ = win.set_always_on_top(on_top);
    }
}

#[tauri::command]
pub fn resize_phone_mirror_aspect(app: AppHandle, width: u32, height: u32) {
    if width == 0 || height == 0 {
        return;
    }
    let Some(win) = app.get_webview_window(PHONE_MIRROR_LABEL) else {
        return;
    };
    // 顶部栏 42px + 底部导航栏 44px + 上下内边距 16px = 102px 纵向开销，横向 12px 内边距
    let chrome_w = 12.0_f64;
    let chrome_h = 102.0_f64;
    let aspect = width as f64 / height as f64;
    let is_landscape = width > height;
    let (mut content_w, mut content_h) = if is_landscape {
        let w = 680.0_f64;
        (w, w / aspect)
    } else {
        let w = 360.0_f64;
        (w, w / aspect)
    };
    // 纵向不超过 720px 时按比例反算宽度，避免左右出现多余留白条
    if content_h > 720.0 {
        content_h = 720.0;
        content_w = (content_h * aspect).max(268.0);
    } else if content_h < 240.0 {
        content_h = 240.0;
        content_w = (content_h * aspect).max(268.0);
    }
    let final_w = (content_w + chrome_w).round();
    let final_h = (content_h + chrome_h).round();
    let _ = win.set_size(Size::Logical(LogicalSize::new(final_w, final_h)));
}
