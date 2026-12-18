// Snipaste 复刻模块：多屏冻结抓图、Win32/DWM + UI Automation 窗口与按钮检测、
// 剪贴板图像/文本/文件读写、截图历史、自定义全局快捷键、
// 多屏选区标注窗 (snip-overlay-{i}) 与多实例置顶贴图窗 (snip-pin-{id}) 管理。

use crate::modules::settings::settings_file;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder,
};

const MAX_HISTORY: usize = 8;
const SHORTCUTS_FILE: &str = "snip-settings.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnipWindowRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnipHistoryItem {
    pub id: u64,
    pub data_url: String,
    pub width: u32,
    pub height: u32,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorBackdrop {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub scale_factor: f64,
    pub data_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnipSessionPayload {
    pub virtual_x: i32,
    pub virtual_y: i32,
    pub virtual_w: i32,
    pub virtual_h: i32,
    pub scale_factor: f64,
    pub monitors: Vec<MonitorBackdrop>,
    pub windows: Vec<SnipWindowRect>,
    pub history: Vec<SnipHistoryItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinPayload {
    pub id: String,
    pub kind: String, // "image" | "text" | "color" | "whiteboard"
    pub content: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinInfo {
    pub id: String,
    pub kind: String,
    pub summary: String,
    pub width: u32,
    pub height: u32,
    pub visible: bool,
    pub click_through: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardReadResult {
    pub kind: String, // "image" | "text" | "color" | "empty"
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrLineBox {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrResultPayload {
    pub image_width: u32,
    pub image_height: u32,
    pub lines: Vec<OcrLineBox>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinMenuState {
    pub id: String,
    pub annotating: bool,
    pub is_thumb: bool,
    pub is_text_or_color: bool,
    pub no_chrome: bool,
}

fn default_true() -> bool {
    true
}

fn default_save_mode() -> String {
    "ask".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnipPreferences {
    #[serde(default = "default_true")]
    pub double_click_close: bool,
    #[serde(default = "default_save_mode")]
    pub save_mode: String, // "default" | "ask"
    #[serde(default)]
    pub save_dir: String,
}

impl Default for SnipPreferences {
    fn default() -> Self {
        Self {
            double_click_close: true,
            save_mode: default_save_mode(),
            save_dir: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SnipSettingsFile {
    #[serde(flatten, default)]
    pub shortcuts: SnipShortcuts,
    #[serde(default = "default_true")]
    pub double_click_close: bool,
    #[serde(default = "default_save_mode")]
    pub save_mode: String,
    #[serde(default)]
    pub save_dir: String,
}

impl Default for SnipSettingsFile {
    fn default() -> Self {
        Self {
            shortcuts: SnipShortcuts::default(),
            double_click_close: true,
            save_mode: default_save_mode(),
            save_dir: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SnipShortcuts {
    pub capture: String,
    pub paste: String,
    pub toggle_pins: String,
    pub disable_through: String,
}

impl Default for SnipShortcuts {
    fn default() -> Self {
        Self {
            capture: "Ctrl+Q".to_string(),
            paste: "Ctrl+1".to_string(),
            toggle_pins: "Ctrl+2".to_string(),
            disable_through: "Ctrl+3".to_string(),
        }
    }
}

struct PinEntry {
    payload: PinPayload,
    visible: bool,
    click_through: bool,
}

pub struct SnipState {
    pub current_session: Mutex<Option<SnipSessionPayload>>,
    pub history: Mutex<Vec<SnipHistoryItem>>,
    pins: Mutex<HashMap<String, PinEntry>>,
    pub pin_menu_state: Mutex<Option<PinMenuState>>,
    pub next_id: AtomicU64,
    pub registered_shortcuts: Mutex<Vec<String>>,
}

impl SnipState {
    pub fn global() -> &'static SnipState {
        use std::sync::OnceLock;
        static S: OnceLock<SnipState> = OnceLock::new();
        S.get_or_init(|| SnipState {
            current_session: Mutex::new(None),
            history: Mutex::new(Vec::new()),
            pins: Mutex::new(HashMap::new()),
            pin_menu_state: Mutex::new(None),
            next_id: AtomicU64::new(1),
            registered_shortcuts: Mutex::new(Vec::new()),
        })
    }
}

fn emit_pins_changed(app: &AppHandle) {
    let list = list_pins_internal();
    let _ = app.emit("snip-pins-changed", &list);
}

fn emit_history_changed(app: &AppHandle) {
    let list = SnipState::global().history.lock().unwrap().clone();
    let _ = app.emit("snip-history-changed", &list);
}

fn list_pins_internal() -> Vec<PinInfo> {
    let pins = SnipState::global().pins.lock().unwrap();
    let mut out: Vec<PinInfo> = pins
        .values()
        .map(|entry| {
            let summary = match entry.payload.kind.as_str() {
                "image" => format!("图片贴图 ({}×{})", entry.payload.width, entry.payload.height),
                "whiteboard" => format!("白板 ({}×{})", entry.payload.width, entry.payload.height),
                "color" => format!("色卡 {}", entry.payload.content),
                _ => {
                    let s: String = entry.payload.content.chars().take(24).collect();
                    if entry.payload.content.chars().count() > 24 {
                        format!("文本: {s}…")
                    } else {
                        format!("文本: {s}")
                    }
                }
            };
            PinInfo {
                id: entry.payload.id.clone(),
                kind: entry.payload.kind.clone(),
                summary,
                width: entry.payload.width,
                height: entry.payload.height,
                visible: entry.visible,
                click_through: entry.click_through,
            }
        })
        .collect();
    out.sort_by(|a, b| b.id.cmp(&a.id));
    out
}

#[cfg(windows)]
mod win32_helper {
    use super::SnipWindowRect;
    use std::collections::HashSet;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, TreeScope_Descendants,
    };
    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Dwm::{
        DwmGetWindowAttribute, DwmSetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
        DWMWA_TRANSITIONS_FORCEDISABLED,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
    };
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
        SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::Shell::DragQueryFileW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumChildWindows, EnumWindows, GetClassNameW, GetCursorPos, GetWindowRect,
        GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    };

    const CF_UNICODETEXT: u32 = 13;
    const CF_DIB: u32 = 8;
    const CF_HDROP: u32 = 15;

    pub fn disable_window_transitions(hwnd_raw: isize) {
        let val: BOOL = 1;
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd_raw as HWND,
                DWMWA_TRANSITIONS_FORCEDISABLED as u32,
                &val as *const BOOL as *const _,
                std::mem::size_of::<BOOL>() as u32,
            );
        }
    }

    pub fn list_monitors() -> Vec<(usize, i32, i32, i32, i32)> {
        let mut monitors: Vec<(i32, i32, i32, i32)> = Vec::new();
        unsafe extern "system" fn cb(
            hmon: HMONITOR,
            _hdc: HDC,
            _rect: *mut RECT,
            data: LPARAM,
        ) -> BOOL {
            let list = unsafe { &mut *(data as *mut Vec<(i32, i32, i32, i32)>) };
            let mut info: MONITORINFOEXW = unsafe { std::mem::zeroed() };
            info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
            if unsafe { GetMonitorInfoW(hmon, &mut info as *mut MONITORINFOEXW as *mut _) } != 0 {
                let r = info.monitorInfo.rcMonitor;
                list.push((r.left, r.top, r.right - r.left, r.bottom - r.top));
            }
            1
        }
        let sink = &mut monitors as *mut Vec<(i32, i32, i32, i32)> as isize;
        unsafe {
            EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(cb), sink);
        }
        monitors
            .into_iter()
            .enumerate()
            .map(|(i, (x, y, w, h))| (i, x, y, w, h))
            .collect()
    }

    pub fn cursor_pos() -> (i32, i32) {
        let mut pt = POINT { x: 0, y: 0 };
        unsafe {
            GetCursorPos(&mut pt);
        }
        (pt.x, pt.y)
    }

    /// 枚举全桌面可见窗口 + Win32 子控件 + UI Automation 内部控件（按钮/输入框/标签页等）
    /// 返回屏幕全局物理坐标矩形，按面积从小到大排序（内层按钮优先吸附，Tab 逐级向外切换）。
    pub fn enumerate_all_ui_rects_global() -> Vec<SnipWindowRect> {
        struct TopWin {
            hwnd: HWND,
            rect: RECT,
            title: String,
        }
        struct Ctx {
            self_pid: u32,
            tops: Vec<TopWin>,
        }
        let mut ctx = Ctx {
            self_pid: unsafe { GetCurrentProcessId() },
            tops: Vec::new(),
        };

        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let ctx = unsafe { &mut *(lparam as *mut Ctx) };
            if unsafe { IsWindowVisible(hwnd) } == 0 || unsafe { IsIconic(hwnd) } != 0 {
                return 1;
            }
            let mut pid: u32 = 0;
            unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
            if pid == ctx.self_pid {
                return 1;
            }
            let mut cloaked: u32 = 0;
            let _ = unsafe {
                DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_CLOAKED as u32,
                    &mut cloaked as *mut u32 as *mut _,
                    std::mem::size_of::<u32>() as u32,
                )
            };
            if cloaked != 0 {
                return 1;
            }
            let mut cls_buf = [0u16; 64];
            let cls_len = unsafe { GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32) };
            if cls_len > 0 {
                let cls = String::from_utf16_lossy(&cls_buf[..cls_len as usize]);
                if cls == "Progman"
                    || cls == "WorkerW"
                    || cls == "Shell_TrayWnd"
                    || cls == "Windows.UI.Core.CoreWindow"
                {
                    return 1;
                }
            }
            let mut rect: RECT = unsafe { std::mem::zeroed() };
            let dwm_ok = unsafe {
                DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                    &mut rect as *mut RECT as *mut _,
                    std::mem::size_of::<RECT>() as u32,
                )
            };
            if dwm_ok != 0 && unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
                return 1;
            }
            if rect.right - rect.left < 12 || rect.bottom - rect.top < 12 {
                return 1;
            }
            let tlen = unsafe { GetWindowTextLengthW(hwnd) };
            let title = if tlen > 0 {
                let mut buf = vec![0u16; (tlen + 1) as usize];
                let got = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
                String::from_utf16_lossy(&buf[..got.max(0) as usize])
            } else {
                String::new()
            };
            ctx.tops.push(TopWin { hwnd, rect, title });
            1
        }

        unsafe {
            EnumWindows(Some(enum_cb), &mut ctx as *mut Ctx as LPARAM);
        }

        let mut all_rects: Vec<SnipWindowRect> = Vec::new();
        let mut seen: HashSet<(i32, i32, i32, i32)> = HashSet::new();

        let mut push_rect = |x: i32, y: i32, w: i32, h: i32, title: String| {
            if w < 8 || h < 8 {
                return;
            }
            if seen.insert((x, y, w, h)) {
                all_rects.push(SnipWindowRect {
                    x,
                    y,
                    width: w,
                    height: h,
                    title,
                });
            }
        };

        // 1) 顶层窗口与 Win32 子控件
        for tw in &ctx.tops {
            push_rect(
                tw.rect.left,
                tw.rect.top,
                tw.rect.right - tw.rect.left,
                tw.rect.bottom - tw.rect.top,
                tw.title.clone(),
            );

            let mut child_rects: Vec<RECT> = Vec::new();
            unsafe extern "system" fn child_cb(chwnd: HWND, lparam: LPARAM) -> BOOL {
                let list = unsafe { &mut *(lparam as *mut Vec<RECT>) };
                if list.len() >= 150 {
                    return 0;
                }
                if unsafe { IsWindowVisible(chwnd) } == 0 {
                    return 1;
                }
                let mut r: RECT = unsafe { std::mem::zeroed() };
                if unsafe { GetWindowRect(chwnd, &mut r) } != 0 {
                    list.push(r);
                }
                1
            }
            unsafe {
                EnumChildWindows(tw.hwnd, Some(child_cb), &mut child_rects as *mut Vec<RECT> as LPARAM);
            }
            for cr in child_rects {
                push_rect(
                    cr.left,
                    cr.top,
                    cr.right - cr.left,
                    cr.bottom - cr.top,
                    String::new(),
                );
            }
        }

        // 2) UI Automation 探测前 4 个前景窗口内部按钮/输入框/标签页等控件
        unsafe {
            let com_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            if let Ok(uia) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) {
                if let Ok(true_cond) = uia.CreateTrueCondition() {
                    for tw in ctx.tops.iter().take(4) {
                        let hwnd_win = windows::Win32::Foundation::HWND(tw.hwnd as _);
                        if let Ok(root_el) = uia.ElementFromHandle(hwnd_win) {
                            if let Ok(arr) = root_el.FindAll(TreeScope_Descendants, &true_cond) {
                                let len = arr.Length().unwrap_or(0).min(200);
                                for idx in 0..len {
                                    if let Ok(el) = arr.GetElement(idx) {
                                        if let Ok(br) = el.CurrentBoundingRectangle() {
                                            let w = br.right - br.left;
                                            let h = br.bottom - br.top;
                                            if w >= 8 && h >= 8 && w <= 4000 && h <= 3000 {
                                                push_rect(br.left, br.top, w, h, String::new());
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if com_ok {
                CoUninitialize();
            }
        }

        all_rects
    }

    pub fn clip_rects_to_monitor(
        global_rects: &[SnipWindowRect],
        mon_x: i32,
        mon_y: i32,
        mon_w: i32,
        mon_h: i32,
    ) -> Vec<SnipWindowRect> {
        let mut out: Vec<SnipWindowRect> = Vec::new();
        for r in global_rects {
            let left = r.x.max(mon_x);
            let top = r.y.max(mon_y);
            let right = (r.x + r.width).min(mon_x + mon_w);
            let bottom = (r.y + r.height).min(mon_y + mon_h);
            let w = right - left;
            let h = bottom - top;
            if w >= 8 && h >= 8 {
                out.push(SnipWindowRect {
                    x: left - mon_x,
                    y: top - mon_y,
                    width: w,
                    height: h,
                    title: r.title.clone(),
                });
            }
        }
        // 按面积从小到大排序，悬停按钮时优先选中最小控件，按 Tab 逐级扩大到父容器/整窗
        out.sort_by_key(|r| (r.width as i64) * (r.height as i64));
        out
    }

    pub fn write_clipboard_text(text: &str) -> Result<(), String> {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes_len = wide.len() * 2;
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return Err("无法打开系统剪贴板".into());
            }
            EmptyClipboard();
            let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes_len);
            if hmem.is_null() {
                CloseClipboard();
                return Err("剪贴板内存分配失败".into());
            }
            let ptr = GlobalLock(hmem) as *mut u16;
            if ptr.is_null() {
                CloseClipboard();
                return Err("剪贴板内存锁定失败".into());
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
            GlobalUnlock(hmem);
            let res = SetClipboardData(CF_UNICODETEXT, hmem);
            CloseClipboard();
            if res.is_null() {
                return Err("写入剪贴板文本失败".into());
            }
        }
        Ok(())
    }

    pub fn write_clipboard_rgba(rgba: &[u8], width: u32, height: u32) -> Result<(), String> {
        let expected = (width as usize) * (height as usize) * 4;
        if rgba.len() < expected || width == 0 || height == 0 {
            return Err("图像尺寸与像素数据不匹配".into());
        }
        let header_size = 40usize;
        let pixel_bytes = expected;
        let total_size = header_size + pixel_bytes;

        let mut dib = vec![0u8; total_size];
        dib[0..4].copy_from_slice(&(40u32).to_le_bytes());
        dib[4..8].copy_from_slice(&(width as i32).to_le_bytes());
        dib[8..12].copy_from_slice(&(height as i32).to_le_bytes());
        dib[12..14].copy_from_slice(&(1u16).to_le_bytes());
        dib[14..16].copy_from_slice(&(32u16).to_le_bytes());
        dib[16..20].copy_from_slice(&(0u32).to_le_bytes());
        dib[20..24].copy_from_slice(&(pixel_bytes as u32).to_le_bytes());

        let stride = (width as usize) * 4;
        for y in 0..(height as usize) {
            let src_row = &rgba[y * stride..(y + 1) * stride];
            let dst_y = (height as usize) - 1 - y;
            let dst_row = &mut dib[header_size + dst_y * stride..header_size + (dst_y + 1) * stride];
            for x in 0..(width as usize) {
                let si = x * 4;
                dst_row[si] = src_row[si + 2];
                dst_row[si + 1] = src_row[si + 1];
                dst_row[si + 2] = src_row[si];
                dst_row[si + 3] = src_row[si + 3];
            }
        }

        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return Err("无法打开系统剪贴板".into());
            }
            EmptyClipboard();
            let hmem = GlobalAlloc(GMEM_MOVEABLE, total_size);
            if hmem.is_null() {
                CloseClipboard();
                return Err("剪贴板内存分配失败".into());
            }
            let ptr = GlobalLock(hmem) as *mut u8;
            if ptr.is_null() {
                CloseClipboard();
                return Err("剪贴板内存锁定失败".into());
            }
            std::ptr::copy_nonoverlapping(dib.as_ptr(), ptr, total_size);
            GlobalUnlock(hmem);
            let res = SetClipboardData(CF_DIB, hmem);
            CloseClipboard();
            if res.is_null() {
                return Err("写入剪贴板图像失败".into());
            }
        }
        Ok(())
    }

    pub fn read_clipboard() -> Result<(String, String), String> {
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return Err("无法打开系统剪贴板".into());
            }
            if IsClipboardFormatAvailable(CF_DIB) != 0 {
                let handle = GetClipboardData(CF_DIB);
                if !handle.is_null() {
                    let size = GlobalSize(handle);
                    let ptr = GlobalLock(handle) as *const u8;
                    if !ptr.is_null() && size >= 40 {
                        let dib_slice = std::slice::from_raw_parts(ptr, size);
                        let header_len = u32::from_le_bytes([dib_slice[0], dib_slice[1], dib_slice[2], dib_slice[3]]);
                        let bpp = u16::from_le_bytes([dib_slice[14], dib_slice[15]]);
                        let clr_used = u32::from_le_bytes([dib_slice[32], dib_slice[33], dib_slice[34], dib_slice[35]]);
                        let palette_bytes = if bpp <= 8 {
                            let count = if clr_used > 0 { clr_used } else { 1u32 << bpp };
                            count * 4
                        } else {
                            0
                        };
                        let bf_off_bits = 14u32 + header_len + palette_bytes;
                        let bf_size = 14u32 + size as u32;
                        let mut bmp = Vec::with_capacity(14 + size);
                        bmp.extend_from_slice(b"BM");
                        bmp.extend_from_slice(&bf_size.to_le_bytes());
                        bmp.extend_from_slice(&[0u8; 4]);
                        bmp.extend_from_slice(&bf_off_bits.to_le_bytes());
                        bmp.extend_from_slice(dib_slice);
                        GlobalUnlock(handle);
                        CloseClipboard();
                        let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bmp);
                        return Ok(("image".into(), format!("data:image/bmp;base64,{b64}")));
                    }
                    if !ptr.is_null() {
                        GlobalUnlock(handle);
                    }
                }
            }

            if IsClipboardFormatAvailable(CF_HDROP) != 0 {
                let handle = GetClipboardData(CF_HDROP);
                if !handle.is_null() {
                    let count = DragQueryFileW(handle as _, u32::MAX, std::ptr::null_mut(), 0);
                    if count > 0 {
                        let len = DragQueryFileW(handle as _, 0, std::ptr::null_mut(), 0);
                        if len > 0 {
                            let mut buf = vec![0u16; (len + 1) as usize];
                            DragQueryFileW(handle as _, 0, buf.as_mut_ptr(), buf.len() as u32);
                            let path_str = String::from_utf16_lossy(&buf[..len as usize]);
                            let lower = path_str.to_lowercase();
                            let mime = if lower.ends_with(".png") {
                                Some("image/png")
                            } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
                                Some("image/jpeg")
                            } else if lower.ends_with(".gif") {
                                Some("image/gif")
                            } else if lower.ends_with(".bmp") {
                                Some("image/bmp")
                            } else if lower.ends_with(".webp") {
                                Some("image/webp")
                            } else {
                                None
                            };
                            if let Some(m) = mime {
                                if let Ok(bytes) = std::fs::read(&path_str) {
                                    CloseClipboard();
                                    let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &bytes);
                                    return Ok(("image".into(), format!("data:{m};base64,{b64}")));
                                }
                            }
                        }
                    }
                }
            }

            if IsClipboardFormatAvailable(CF_UNICODETEXT) != 0 {
                let handle = GetClipboardData(CF_UNICODETEXT);
                if !handle.is_null() {
                    let ptr = GlobalLock(handle) as *const u16;
                    if !ptr.is_null() {
                        let mut len = 0usize;
                        while *ptr.add(len) != 0 {
                            len += 1;
                        }
                        let slice = std::slice::from_raw_parts(ptr, len);
                        let text = String::from_utf16_lossy(slice);
                        GlobalUnlock(handle);
                        CloseClipboard();
                        let trimmed = text.trim();
                        let is_hex = (trimmed.starts_with('#') && (trimmed.len() == 7 || trimmed.len() == 4 || trimmed.len() == 9))
                            && trimmed[1..].chars().all(|c| c.is_ascii_hexdigit());
                        let is_rgb = trimmed.to_lowercase().starts_with("rgb(") && trimmed.ends_with(')');
                        let kind = if is_hex || is_rgb { "color" } else { "text" };
                        return Ok((kind.into(), text));
                    }
                }
            }

            CloseClipboard();
            Ok(("empty".into(), String::new()))
        }
    }

    fn is_cjk(c: char) -> bool {
        matches!(c as u32, 0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x3000..=0x303F | 0xFF00..=0xFFEF)
    }

    fn join_ocr_words(words: &[String]) -> String {
        let mut out = String::new();
        for w in words {
            if w.is_empty() {
                continue;
            }
            if !out.is_empty() {
                let prev_cjk = out.chars().last().map(is_cjk).unwrap_or(false);
                let next_cjk = w.chars().next().map(is_cjk).unwrap_or(false);
                if !(prev_cjk || next_cjk) {
                    out.push(' ');
                }
            }
            out.push_str(w);
        }
        out
    }

    pub fn recognize_image_bytes(bytes: &[u8]) -> Result<super::OcrResultPayload, String> {
        use windows::core::HSTRING;
        use windows::Globalization::Language;
        use windows::Graphics::Imaging::BitmapDecoder;
        use windows::Media::Ocr::OcrEngine;
        use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};

        let stream = InMemoryRandomAccessStream::new().map_err(|e| format!("OCR 流创建失败: {e}"))?;
        let writer = DataWriter::CreateDataWriter(&stream).map_err(|e| format!("DataWriter 失败: {e}"))?;
        writer.WriteBytes(bytes).map_err(|e| format!("写入图像字节失败: {e}"))?;
        writer.StoreAsync().map_err(|e| format!("StoreAsync 失败: {e}"))?.get().map_err(|e| format!("Store wait 失败: {e}"))?;
        writer.FlushAsync().map_err(|e| format!("FlushAsync 失败: {e}"))?.get().map_err(|e| format!("Flush wait 失败: {e}"))?;
        let _ = writer.DetachStream();
        stream.Seek(0).map_err(|e| format!("Seek 失败: {e}"))?;

        let decoder = BitmapDecoder::CreateAsync(&stream)
            .map_err(|e| format!("BitmapDecoder 失败: {e}"))?
            .get()
            .map_err(|e| format!("BitmapDecoder wait 失败: {e}"))?;
        let bitmap = decoder
            .GetSoftwareBitmapAsync()
            .map_err(|e| format!("GetSoftwareBitmap 失败: {e}"))?
            .get()
            .map_err(|e| format!("SoftwareBitmap wait 失败: {e}"))?;

        let image_width = bitmap.PixelWidth().unwrap_or(0) as u32;
        let image_height = bitmap.PixelHeight().unwrap_or(0) as u32;

        let engine = OcrEngine::TryCreateFromUserProfileLanguages()
            .or_else(|_| {
                let lang = Language::CreateLanguage(&HSTRING::from("zh-Hans-CN"))?;
                OcrEngine::TryCreateFromLanguage(&lang)
            })
            .or_else(|_| {
                let lang = Language::CreateLanguage(&HSTRING::from("en-US"))?;
                OcrEngine::TryCreateFromLanguage(&lang)
            })
            .map_err(|e| format!("初始化 Windows OCR 引擎失败: {e}"))?;

        let result = engine
            .RecognizeAsync(&bitmap)
            .map_err(|e| format!("OCR 识别启动失败: {e}"))?
            .get()
            .map_err(|e| format!("OCR 识别失败: {e}"))?;

        let mut lines_out = Vec::new();
        if let Ok(lines) = result.Lines() {
            for line in lines {
                let mut words_text = Vec::new();
                let mut min_x = f64::MAX;
                let mut min_y = f64::MAX;
                let mut max_r = f64::MIN;
                let mut max_b = f64::MIN;
                if let Ok(words) = line.Words() {
                    for word in words {
                        if let Ok(rect) = word.BoundingRect() {
                            min_x = min_x.min(rect.X as f64);
                            min_y = min_y.min(rect.Y as f64);
                            max_r = max_r.max((rect.X + rect.Width) as f64);
                            max_b = max_b.max((rect.Y + rect.Height) as f64);
                        }
                        if let Ok(t) = word.Text() {
                            words_text.push(t.to_string());
                        }
                    }
                }
                let text = join_ocr_words(&words_text);
                if !text.trim().is_empty() && max_r > min_x && max_b > min_y {
                    lines_out.push(super::OcrLineBox {
                        text,
                        x: min_x,
                        y: min_y,
                        width: max_r - min_x,
                        height: max_b - min_y,
                    });
                }
            }
        }

        Ok(super::OcrResultPayload {
            image_width,
            image_height,
            lines: lines_out,
        })
    }
}

#[cfg(not(windows))]
mod win32_helper {
    use super::SnipWindowRect;
    pub fn disable_window_transitions(_hwnd_raw: isize) {}

    pub fn list_monitors() -> Vec<(usize, i32, i32, i32, i32)> { vec![(0, 0, 0, 1920, 1080)] }
    pub fn cursor_pos() -> (i32, i32) { (0, 0) }
    pub fn enumerate_all_ui_rects_global() -> Vec<SnipWindowRect> { Vec::new() }
    pub fn clip_rects_to_monitor(_g: &[SnipWindowRect], _x: i32, _y: i32, _w: i32, _h: i32) -> Vec<SnipWindowRect> { Vec::new() }
    pub fn write_clipboard_text(_text: &str) -> Result<(), String> { Err("仅支持 Windows".into()) }
    pub fn write_clipboard_rgba(_rgba: &[u8], _w: u32, _h: u32) -> Result<(), String> { Err("仅支持 Windows".into()) }
    pub fn read_clipboard() -> Result<(String, String), String> { Ok(("empty".into(), String::new())) }
    pub fn recognize_image_bytes(_bytes: &[u8]) -> Result<super::OcrResultPayload, String> {
        Err("仅支持 Windows".into())
    }
}

pub(crate) fn enumerate_all_ui_rects_global() -> Vec<SnipWindowRect> {
    win32_helper::enumerate_all_ui_rects_global()
}

pub(crate) fn clip_rects_to_monitor(
    global_rects: &[SnipWindowRect],
    mon_x: i32,
    mon_y: i32,
    mon_w: i32,
    mon_h: i32,
) -> Vec<SnipWindowRect> {
    win32_helper::clip_rects_to_monitor(global_rects, mon_x, mon_y, mon_w, mon_h)
}

// ===== 自定义全局快捷键管理 =====

fn load_settings_file(app: &AppHandle) -> SnipSettingsFile {
    let path = settings_file(app, SHORTCUTS_FILE);
    if let Ok(text) = std::fs::read_to_string(path) {
        if let Ok(s) = serde_json::from_str::<SnipSettingsFile>(&text) {
            return s;
        }
    }
    SnipSettingsFile::default()
}

fn save_settings_file(app: &AppHandle, s: &SnipSettingsFile) {
    let path = settings_file(app, SHORTCUTS_FILE);
    if let Ok(json) = serde_json::to_string_pretty(s) {
        let _ = std::fs::write(path, json);
    }
}

fn load_shortcuts_from_disk(app: &AppHandle) -> SnipShortcuts {
    load_settings_file(app).shortcuts
}

fn save_shortcuts_to_disk(app: &AppHandle, s: &SnipShortcuts) {
    let mut file = load_settings_file(app);
    file.shortcuts = s.clone();
    save_settings_file(app, &file);
}

#[tauri::command]
pub fn snip_get_preferences(app: AppHandle) -> SnipPreferences {
    let file = load_settings_file(&app);
    SnipPreferences {
        double_click_close: file.double_click_close,
        save_mode: if file.save_mode == "default" {
            "default".to_string()
        } else {
            "ask".to_string()
        },
        save_dir: file.save_dir,
    }
}

#[tauri::command]
pub fn snip_set_preferences(app: AppHandle, mut prefs: SnipPreferences) -> SnipPreferences {
    prefs.save_mode = if prefs.save_mode == "default" {
        "default".to_string()
    } else {
        "ask".to_string()
    };
    prefs.save_dir = prefs.save_dir.trim().to_string();
    let mut file = load_settings_file(&app);
    file.double_click_close = prefs.double_click_close;
    file.save_mode = prefs.save_mode.clone();
    file.save_dir = prefs.save_dir.clone();
    save_settings_file(&app, &file);
    let _ = app.emit("snip-prefs-changed", &prefs);
    prefs
}

#[tauri::command]
pub async fn snip_pick_save_dir(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = tokio::task::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("选择截图默认保存位置")
            .blocking_pick_folder()
    })
    .await
    .map_err(|e| format!("打开文件夹选择器失败: {e}"))?;
    let Some(dir) = picked else {
        return Ok(None);
    };
    let path = dir
        .into_path()
        .map_err(|e| format!("解析文件夹路径失败: {e}"))?;
    Ok(Some(path.to_string_lossy().to_string()))
}

async fn handle_paste_shortcut(app: AppHandle) {
    let Ok((kind, content)) = win32_helper::read_clipboard() else {
        return;
    };
    if kind == "empty" || content.is_empty() {
        return;
    }
    let (cx, cy) = win32_helper::cursor_pos();
    let (w, h) = match kind.as_str() {
        "color" => (180, 120),
        "text" => (320, 180),
        _ => (420, 300),
    };
    let _ = snip_create_pin(app, kind, content, w, h, Some(cx), Some(cy)).await;
}

pub fn apply_snip_shortcuts(app: &AppHandle, s: &SnipShortcuts) -> Result<(), String> {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
    let gs = app.global_shortcut();

    // 先注销之前注册的 Snipaste 快捷键
    {
        let mut prev = SnipState::global().registered_shortcuts.lock().unwrap();
        for old in prev.drain(..) {
            let _ = gs.unregister(old.as_str());
        }
    }

    let mut newly_registered: Vec<String> = Vec::new();
    let entries: [(&str, &str); 4] = [
        ("capture", s.capture.trim()),
        ("paste", s.paste.trim()),
        ("togglePins", s.toggle_pins.trim()),
        ("disableThrough", s.disable_through.trim()),
    ];

    for (action, key) in entries {
        if key.is_empty() {
            continue;
        }
        let act_owned = action.to_string();
        if let Err(e) = gs.on_shortcut(key, move |app_h, _sc, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            let app_clone = app_h.clone();
            match act_owned.as_str() {
                "capture" => {
                    tauri::async_runtime::spawn(async move {
                        let _ = snip_start_capture(app_clone).await;
                    });
                }
                "paste" => {
                    tauri::async_runtime::spawn(async move {
                        handle_paste_shortcut(app_clone).await;
                    });
                }
                "togglePins" => {
                    let any_visible = SnipState::global()
                        .pins
                        .lock()
                        .unwrap()
                        .values()
                        .any(|p| p.visible);
                    snip_toggle_all_pins_visible(app_clone, !any_visible);
                }
                "disableThrough" => {
                    snip_disable_all_click_through(app_clone);
                }
                _ => {}
            }
        }) {
            // 回滚本次已注册的
            for k in newly_registered {
                let _ = gs.unregister(k.as_str());
            }
            return Err(format!("快捷键 \"{key}\" 注册失败（可能已被其他程序占用）: {e}"));
        }
        newly_registered.push(key.to_string());
    }

    *SnipState::global().registered_shortcuts.lock().unwrap() = newly_registered;
    Ok(())
}

pub fn init_shortcuts(app: &AppHandle) {
    let s = load_shortcuts_from_disk(app);
    if let Err(e) = apply_snip_shortcuts(app, &s) {
        log::warn!("Snipaste 默认快捷键注册异常: {e}");
    }
}

#[tauri::command]
pub fn snip_get_shortcuts(app: AppHandle) -> SnipShortcuts {
    load_shortcuts_from_disk(&app)
}

#[tauri::command]
pub fn snip_set_shortcuts(app: AppHandle, shortcuts: SnipShortcuts) -> Result<SnipShortcuts, String> {
    apply_snip_shortcuts(&app, &shortcuts)?;
    save_shortcuts_to_disk(&app, &shortcuts);
    Ok(shortcuts)
}

// ===== 多屏截图遮罩窗 =====

static SNIP_CAPTURING_GUARD: AtomicBool = AtomicBool::new(false);

struct CaptureGuard;
impl Drop for CaptureGuard {
    fn drop(&mut self) {
        SNIP_CAPTURING_GUARD.store(false, Ordering::SeqCst);
    }
}

fn close_all_overlays_sync(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("snip-overlay") {
        let _ = win.set_size(PhysicalSize::new(1, 1));
        let _ = win.hide();
        let _ = win.destroy();
    }
    *SnipState::global().current_session.lock().unwrap() = None;
}

async fn wait_overlays_destroyed(app: &AppHandle) {
    for _ in 0..40 {
        if app.get_webview_window("snip-overlay").is_none() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(15)).await;
    }
}

/// 启动全虚拟桌面 Snipaste 截图遮罩窗（支持跨屏自由框选）
#[tauri::command]
pub async fn snip_start_capture(app: AppHandle) -> Result<(), String> {
    if SNIP_CAPTURING_GUARD.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let _guard = CaptureGuard;

    close_all_overlays_sync(&app);
    wait_overlays_destroyed(&app).await;

    let monitors = win32_helper::list_monitors();
    if monitors.is_empty() {
        return Err("未检测到可用显示器".into());
    }

    let vx = monitors.iter().map(|m| m.1).min().unwrap_or(0);
    let vy = monitors.iter().map(|m| m.2).min().unwrap_or(0);
    let vr = monitors.iter().map(|m| m.1 + m.3).max().unwrap_or(1920);
    let vb = monitors.iter().map(|m| m.2 + m.4).max().unwrap_or(1080);
    let vw = (vr - vx).max(1);
    let vh = (vb - vy).max(1);

    let avail = app.available_monitors().unwrap_or_default();
    let scale_factor = app
        .primary_monitor()
        .ok()
        .flatten()
        .map(|m| m.scale_factor())
        .unwrap_or(1.0);
    let history = SnipState::global().history.lock().unwrap().clone();

    let payload = tokio::task::spawn_blocking(move || {
        // 并行抓取所有显示器底图 + 并行探测窗口/UIA 控件树，大幅缩短截图唤起延迟
        let (backdrops, global_rects) = std::thread::scope(|s| {
            let ui_handle = s.spawn(win32_helper::enumerate_all_ui_rects_global);
            let mon_handles: Vec<_> = monitors
                .into_iter()
                .map(|(mon_idx, mon_x, mon_y, mon_w, mon_h)| {
                    let mon_scale = avail
                        .iter()
                        .find(|m| m.position().x == mon_x && m.position().y == mon_y)
                        .map(|m| m.scale_factor())
                        .unwrap_or(scale_factor);
                    s.spawn(move || {
                        let data_url =
                            crate::modules::recording::grab::grab_data_url_awake(mon_idx).ok()?;
                        Some(MonitorBackdrop {
                            x: mon_x - vx,
                            y: mon_y - vy,
                            width: mon_w,
                            height: mon_h,
                            scale_factor: mon_scale,
                            data_url,
                        })
                    })
                })
                .collect();
            let mut bd = Vec::with_capacity(mon_handles.len());
            for h in mon_handles {
                if let Ok(Some(item)) = h.join() {
                    bd.push(item);
                }
            }
            let rects = ui_handle.join().unwrap_or_default();
            (bd, rects)
        });
        if backdrops.is_empty() {
            return Err("所有显示器抓图均失败".to_string());
        }
        let windows = win32_helper::clip_rects_to_monitor(&global_rects, vx, vy, vw, vh);
        Ok(SnipSessionPayload {
            virtual_x: vx,
            virtual_y: vy,
            virtual_w: vw,
            virtual_h: vh,
            scale_factor,
            monitors: backdrops,
            windows,
            history,
        })
    })
    .await
    .map_err(|e| format!("抓图任务失败: {e}"))??;

    *SnipState::global().current_session.lock().unwrap() = Some(payload);

    let url = if cfg!(dev) {
        WebviewUrl::External("http://127.0.0.1:21047/windows/snip-overlay.html".parse().unwrap())
    } else {
        WebviewUrl::App("windows/snip-overlay.html".into())
    };

    let logical_x = (vx as f64) / scale_factor;
    let logical_y = (vy as f64) / scale_factor;
    let logical_w = (vw as f64) / scale_factor;
    let logical_h = (vh as f64) / scale_factor;

    let win = WebviewWindowBuilder::new(&app, "snip-overlay", url)
        .title("Snipaste Capture")
        .position(logical_x, logical_y)
        .inner_size(logical_w, logical_h)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .visible(false)
        .build()
        .map_err(|e| format!("创建截图遮罩窗失败: {e}"))?;

    if let Ok(hwnd) = win.hwnd() {
        win32_helper::disable_window_transitions(hwnd.0 as isize);
    }
    let _ = win.set_position(PhysicalPosition::new(vx, vy));
    let _ = win.set_size(PhysicalSize::new(vw as u32, vh as u32));
    // 跨屏窗口再补一次定位与尺寸，防止主/副屏 DPI 切换重排
    let _ = win.set_position(PhysicalPosition::new(vx, vy));
    let _ = win.set_size(PhysicalSize::new(vw as u32, vh as u32));
    // 等页面完成底图解码与首帧渲染后由 snip_show_overlay 显示，消除白屏/黑帧闪跳；
    // 保留 1.5s 超时兜底确保异常情况也能显示。
    let app_fallback = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        if let Some(w) = app_fallback.get_webview_window("snip-overlay") {
            if !w.is_visible().unwrap_or(false) {
                let _ = w.show();
                let _ = w.set_focus();
            }
        }
    });
    Ok(())
}

#[tauri::command]
pub fn snip_show_overlay(app: AppHandle) {
    if let Some(win) = app.get_webview_window("snip-overlay") {
        let _ = win.show();
        crate::modules::windows::force_redraw(&win);
        let _ = win.set_focus();
    }
    // 遮罩页已拉取并解码绘制到底图画布，立即释放 Rust 侧全屏底图 Base64
    *SnipState::global().current_session.lock().unwrap() = None;
}

#[tauri::command]
pub fn snip_hide_overlay(app: AppHandle) {
    if let Some(win) = app.get_webview_window("snip-overlay") {
        let _ = win.hide();
    }
}

#[tauri::command]
pub fn snip_get_session() -> Option<SnipSessionPayload> {
    SnipState::global().current_session.lock().unwrap().clone()
}

#[tauri::command]
pub fn snip_focus_overlay(app: AppHandle) {
    if let Some(win) = app.get_webview_window("snip-overlay") {
        let _ = win.set_focus();
    }
}

#[tauri::command]
pub fn snip_close_overlay(app: AppHandle) {
    close_all_overlays_sync(&app);
}

#[tauri::command]
pub fn snip_copy_image(rgba_base64: String, width: u32, height: u32) -> Result<(), String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(rgba_base64.trim())
        .map_err(|e| format!("Base64 解码失败: {e}"))?;
    win32_helper::write_clipboard_rgba(&bytes, width, height)
}

pub(crate) fn copy_png_bytes_to_clipboard(png_bytes: &[u8]) -> Result<(), String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|e| format!("PNG 解析失败: {e}"))?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("PNG 解码失败: {e}"))?;
    let slice = &buf[..info.buffer_size()];
    match info.color_type {
        png::ColorType::Rgba => win32_helper::write_clipboard_rgba(slice, info.width, info.height),
        png::ColorType::Rgb => {
            let mut rgba = Vec::with_capacity((info.width * info.height * 4) as usize);
            for px in slice.chunks_exact(3) {
                rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            win32_helper::write_clipboard_rgba(&rgba, info.width, info.height)
        }
        _ => Err("不支持的 PNG 颜色格式".into()),
    }
}

#[tauri::command]
pub fn snip_copy_text(text: String) -> Result<(), String> {
    win32_helper::write_clipboard_text(&text)
}

#[tauri::command]
pub fn snip_read_clipboard() -> Result<ClipboardReadResult, String> {
    let (kind, content) = win32_helper::read_clipboard()?;
    Ok(ClipboardReadResult { kind, content })
}

#[tauri::command]
pub async fn snip_ocr_image(data_url: String) -> Result<OcrResultPayload, String> {
    let b64 = data_url
        .split_once(',')
        .map(|(_, right)| right)
        .unwrap_or(&data_url)
        .trim()
        .to_string();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|e| format!("图像解码失败: {e}"))?;
    tokio::task::spawn_blocking(move || win32_helper::recognize_image_bytes(&bytes))
        .await
        .map_err(|e| format!("OCR 任务失败: {e}"))?
}

#[tauri::command]
pub async fn snip_save_image(app: AppHandle, png_data_url: String) -> Result<String, String> {
    use tauri_plugin_dialog::DialogExt;
    let b64 = png_data_url
        .split_once(',')
        .map(|(_, right)| right)
        .unwrap_or(&png_data_url);
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .map_err(|e| format!("PNG 解码失败: {e}"))?;

    let file = load_settings_file(&app);
    let default_dir = {
        let trimmed = file.save_dir.trim();
        if !trimmed.is_empty() {
            std::path::PathBuf::from(trimmed)
        } else {
            app.path()
                .desktop_dir()
                .unwrap_or_else(|_| std::env::temp_dir())
        }
    };
    let file_name = format!("MUERZHI_{}.png", crate::modules::recording::grab::stamp_ymdhms_millis());

    let target_path = if file.save_mode == "ask" {
        if let Some(ov) = app.get_webview_window("snip-overlay") {
            let _ = ov.set_always_on_top(false);
        }
        let dlg_app = app.clone();
        let dlg_dir = default_dir.clone();
        let dlg_name = file_name.clone();
        let picked = tokio::task::spawn_blocking(move || {
            let mut builder = dlg_app
                .dialog()
                .file()
                .set_title("保存截图")
                .set_file_name(&dlg_name)
                .add_filter("PNG 图片", &["png"]);
            if dlg_dir.is_dir() {
                builder = builder.set_directory(&dlg_dir);
            }
            builder.blocking_save_file()
        })
        .await
        .map_err(|e| format!("打开保存对话框失败: {e}"))?;
        if let Some(ov) = app.get_webview_window("snip-overlay") {
            let _ = ov.set_always_on_top(true);
        }
        let Some(chosen) = picked else {
            return Err("已取消保存".into());
        };
        chosen
            .into_path()
            .map_err(|e| format!("解析保存路径失败: {e}"))?
    } else {
        let _ = std::fs::create_dir_all(&default_dir);
        default_dir.join(file_name)
    };

    std::fs::write(&target_path, &bytes).map_err(|e| format!("保存图片失败: {e}"))?;
    if let Err(e) = copy_png_bytes_to_clipboard(&bytes) {
        log::warn!("截图保存到剪贴板失败（文件已保存）: {e}");
    }
    Ok(target_path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn snip_push_history(app: AppHandle, data_url: String, width: u32, height: u32) {
    let id = SnipState::global().next_id.fetch_add(1, Ordering::SeqCst);
    let item = SnipHistoryItem {
        id,
        data_url,
        width,
        height,
        created_at: crate::modules::recording::grab::stamp_compact(),
    };
    {
        let mut hist = SnipState::global().history.lock().unwrap();
        hist.insert(0, item);
        if hist.len() > MAX_HISTORY {
            hist.truncate(MAX_HISTORY);
        }
    }
    emit_history_changed(&app);
}

#[tauri::command]
pub fn snip_get_history() -> Vec<SnipHistoryItem> {
    SnipState::global().history.lock().unwrap().clone()
}

#[tauri::command]
pub fn snip_clear_history(app: AppHandle) {
    SnipState::global().history.lock().unwrap().clear();
    emit_history_changed(&app);
}

#[tauri::command]
pub async fn snip_create_pin(
    app: AppHandle,
    kind: String,
    content: String,
    width: u32,
    height: u32,
    x: Option<i32>,
    y: Option<i32>,
) -> Result<String, String> {
    let num = SnipState::global().next_id.fetch_add(1, Ordering::SeqCst);
    let id = format!("pin-{num}");
    let win_label = format!("snip-pin-{num}");

    let w = width.clamp(60, 1400);
    let h = height.clamp(60, 1000);

    SnipState::global().pins.lock().unwrap().insert(
        id.clone(),
        PinEntry {
            payload: PinPayload {
                id: id.clone(),
                kind,
                content,
                width: w,
                height: h,
            },
            visible: true,
            click_through: false,
        },
    );

    let url = if cfg!(dev) {
        WebviewUrl::External(
            format!("http://127.0.0.1:21047/windows/snip-pin.html?id={id}")
                .parse()
                .unwrap(),
        )
    } else {
        WebviewUrl::App(format!("windows/snip-pin.html?id={id}").into())
    };

    let win_w = (w + 56) as f64;
    let win_h = (h + 56) as f64;

    let builder = WebviewWindowBuilder::new(&app, &win_label, url)
        .title("Snipaste Pin")
        .inner_size(win_w, win_h)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .visible(false);

    let win = builder.build().map_err(|e| format!("创建贴图窗失败: {e}"))?;
    if let Ok(hwnd) = win.hwnd() {
        win32_helper::disable_window_transitions(hwnd.0 as isize);
    }
    if let (Some(px), Some(py)) = (x, y) {
        let _ = win.set_position(PhysicalPosition::new(px - 28, py - 28));
    }
    let _ = win.set_always_on_top(true);

    // 兜底：若页面首帧回调超时，1.5s 后强制显示，避免隐身残留
    let app_fb = app.clone();
    let label_fb = win_label.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        if let Some(w) = app_fb.get_webview_window(&label_fb) {
            if !w.is_visible().unwrap_or(false) {
                let _ = w.show();
                let _ = w.set_always_on_top(true);
                close_all_overlays_sync(&app_fb);
            }
        }
    });

    let app_on_close = app.clone();
    let id_on_close = id.clone();
    win.on_window_event(move |ev| {
        if matches!(ev, tauri::WindowEvent::Destroyed) {
            SnipState::global().pins.lock().unwrap().remove(&id_on_close);
            emit_pins_changed(&app_on_close);
        }
    });

    emit_pins_changed(&app);
    Ok(id)
}

#[tauri::command]
pub fn snip_show_pin(app: AppHandle, id: String) {
    let label = pin_label_from_id(&id);
    if let Some(win) = app.get_webview_window(&label) {
        let _ = win.show();
        let _ = win.set_always_on_top(true);
    }
    // 贴图首帧已展示后，无缝关闭截图遮罩窗，避免中途“消失又出现”的空窗闪烁
    close_all_overlays_sync(&app);
}

#[tauri::command]
pub fn snip_get_pin_data(id: String) -> Option<PinPayload> {
    SnipState::global()
        .pins
        .lock()
        .unwrap()
        .get(&id)
        .map(|e| e.payload.clone())
}

#[tauri::command]
pub fn snip_list_pins() -> Vec<PinInfo> {
    list_pins_internal()
}

fn pin_label_from_id(id: &str) -> String {
    format!("snip-{id}")
}

#[tauri::command]
pub fn snip_set_pin_click_through(app: AppHandle, id: String, enabled: bool) -> Result<(), String> {
    let label = pin_label_from_id(&id);
    if let Some(win) = app.get_webview_window(&label) {
        win.set_ignore_cursor_events(enabled)
            .map_err(|e| format!("设置鼠标穿透失败: {e}"))?;
        let _ = win.eval(&format!(
            "if (window.onClickThroughChanged) window.onClickThroughChanged({enabled}); void 0;"
        ));
    }
    if let Some(entry) = SnipState::global().pins.lock().unwrap().get_mut(&id) {
        entry.click_through = enabled;
    }
    emit_pins_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn snip_set_pin_visible(app: AppHandle, id: String, visible: bool) {
    let label = pin_label_from_id(&id);
    if let Some(win) = app.get_webview_window(&label) {
        if visible {
            let _ = win.show();
            let _ = win.set_always_on_top(true);
        } else {
            let _ = win.hide();
            snip_hide_pin_toolbar(app.clone());
        }
    }
    if let Some(entry) = SnipState::global().pins.lock().unwrap().get_mut(&id) {
        entry.visible = visible;
    }
    emit_pins_changed(&app);
}

#[tauri::command]
pub fn snip_toggle_all_pins_visible(app: AppHandle, visible: bool) {
    if !visible {
        snip_hide_pin_toolbar(app.clone());
    }
    let ids: Vec<String> = SnipState::global().pins.lock().unwrap().keys().cloned().collect();
    for id in ids {
        let label = pin_label_from_id(&id);
        if let Some(win) = app.get_webview_window(&label) {
            if visible {
                let _ = win.show();
                let _ = win.set_always_on_top(true);
            } else {
                let _ = win.hide();
            }
        }
        if let Some(entry) = SnipState::global().pins.lock().unwrap().get_mut(&id) {
            entry.visible = visible;
        }
    }
    emit_pins_changed(&app);
}

#[tauri::command]
pub fn snip_disable_all_click_through(app: AppHandle) {
    let ids: Vec<String> = SnipState::global().pins.lock().unwrap().keys().cloned().collect();
    for id in ids {
        let label = pin_label_from_id(&id);
        if let Some(win) = app.get_webview_window(&label) {
            let _ = win.set_ignore_cursor_events(false);
            let _ = win.eval(
                "if (window.onClickThroughChanged) window.onClickThroughChanged(false); void 0;",
            );
        }
        if let Some(entry) = SnipState::global().pins.lock().unwrap().get_mut(&id) {
            entry.click_through = false;
        }
    }
    emit_pins_changed(&app);
}

fn cleanup_pin_aux_windows_if_empty(app: &AppHandle) {
    let empty = SnipState::global().pins.lock().unwrap().is_empty();
    if !empty {
        return;
    }
    *SnipState::global().pin_menu_state.lock().unwrap() = None;
    for label in ["snip-pin-menu", "snip-pin-toolbar"] {
        if let Some(win) = app.get_webview_window(label) {
            let _ = win.destroy();
        }
    }
}

#[tauri::command]
pub fn snip_close_pin(app: AppHandle, id: String) {
    let label = pin_label_from_id(&id);
    if let Some(win) = app.get_webview_window(&label) {
        let _ = win.close();
    }
    snip_hide_pin_toolbar(app.clone());
    SnipState::global().pins.lock().unwrap().remove(&id);
    emit_pins_changed(&app);
    cleanup_pin_aux_windows_if_empty(&app);
}

#[tauri::command]
pub fn snip_close_all_pins(app: AppHandle) {
    snip_hide_pin_toolbar(app.clone());
    let ids: Vec<String> = SnipState::global().pins.lock().unwrap().keys().cloned().collect();
    for id in ids {
        let label = pin_label_from_id(&id);
        if let Some(win) = app.get_webview_window(&label) {
            let _ = win.close();
        }
    }
    SnipState::global().pins.lock().unwrap().clear();
    emit_pins_changed(&app);
    cleanup_pin_aux_windows_if_empty(&app);
}

// ===== 独立贴图右键菜单窗口（避免小贴图裁剪菜单）=====

#[tauri::command]
pub async fn snip_show_pin_menu(
    app: AppHandle,
    id: String,
    annotating: bool,
    is_thumb: bool,
    is_text_or_color: bool,
    no_chrome: bool,
) -> Result<(), String> {
    let st = PinMenuState {
        id,
        annotating,
        is_thumb,
        is_text_or_color,
        no_chrome,
    };
    *SnipState::global().pin_menu_state.lock().unwrap() = Some(st.clone());

    let (cx, cy) = win32_helper::cursor_pos();
    let monitors = win32_helper::list_monitors();
    let (_, mx, my, mw, mh) = monitors
        .into_iter()
        .find(|&(_, x, y, w, h)| cx >= x && cx < x + w && cy >= y && cy < y + h)
        .unwrap_or((0, 0, 0, 1920, 1080));

    let scale = app
        .available_monitors()
        .ok()
        .and_then(|list| list.into_iter().find(|m| m.position().x == mx && m.position().y == my))
        .map(|m| m.scale_factor())
        .unwrap_or(1.0);

    let menu_w_log = 180.0;
    let menu_h_log = 314.0;
    let menu_w_phys = (menu_w_log * scale).round() as i32;
    let menu_h_phys = (menu_h_log * scale).round() as i32;

    let pos_x = if cx + menu_w_phys > mx + mw {
        (cx - menu_w_phys).max(mx)
    } else {
        cx.max(mx)
    };
    let pos_y = if cy + menu_h_phys > my + mh {
        (cy - menu_h_phys).max(my)
    } else {
        cy.max(my)
    };

    if let Some(win) = app.get_webview_window("snip-pin-menu") {
        let json = serde_json::to_string(&st).unwrap_or_else(|_| "null".into());
        let _ = win.eval(&format!(
            "if (window.updatePinMenuState) window.updatePinMenuState({json}); void 0;"
        ));
        let _ = win.set_position(PhysicalPosition::new(pos_x, pos_y));
        let _ = win.show();
        let _ = win.set_always_on_top(true);
        let _ = win.set_focus();
        return Ok(());
    }

    let url = if cfg!(dev) {
        WebviewUrl::External("http://127.0.0.1:21047/windows/snip-pin-menu.html".parse().unwrap())
    } else {
        WebviewUrl::App("windows/snip-pin-menu.html".into())
    };

    let win = WebviewWindowBuilder::new(&app, "snip-pin-menu", url)
        .title("Pin Menu")
        .inner_size(menu_w_log, menu_h_log)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .visible(false)
        .build()
        .map_err(|e| format!("创建右键菜单窗失败: {e}"))?;

    let _ = win.set_position(PhysicalPosition::new(pos_x, pos_y));
    let _ = win.show();
    let _ = win.set_always_on_top(true);
    let _ = win.set_focus();
    Ok(())
}

#[tauri::command]
pub fn snip_get_pin_menu_state() -> Option<PinMenuState> {
    SnipState::global().pin_menu_state.lock().unwrap().clone()
}

#[tauri::command]
pub fn snip_hide_pin_menu(app: AppHandle) {
    if let Some(win) = app.get_webview_window("snip-pin-menu") {
        let _ = win.hide();
    }
}

#[tauri::command]
pub fn snip_pin_menu_action(app: AppHandle, id: String, action: String) {
    snip_hide_pin_menu(app.clone());
    match action.as_str() {
        "through" => {
            let _ = snip_set_pin_click_through(app, id, true);
        }
        "hide" => {
            snip_set_pin_visible(app, id, false);
        }
        "close" => {
            snip_close_pin(app, id);
        }
        other => {
            let label = pin_label_from_id(&id);
            if let Some(win) = app.get_webview_window(&label) {
                let act_json = serde_json::to_string(other).unwrap_or_else(|_| "\"\"".into());
                let _ = win.eval(&format!(
                    "if (window.handlePinMenuAction) window.handlePinMenuAction({act_json}); void 0;"
                ));
                let _ = win.set_focus();
            }
        }
    }
}

// ===== 独立贴图完整标注工具栏窗口（与截图选区工具栏一致，不随小贴图裁剪）=====

#[tauri::command]
pub async fn snip_show_pin_toolbar(app: AppHandle, id: String) -> Result<(), String> {
    let pin_label = pin_label_from_id(&id);
    let Some(pin_win) = app.get_webview_window(&pin_label) else {
        return Ok(());
    };
    let pos = pin_win.outer_position().map_err(|e| e.to_string())?;
    let size = pin_win.outer_size().map_err(|e| e.to_string())?;
    let scale = pin_win.scale_factor().unwrap_or(1.0);

    let tb_w_log = 560.0;
    let tb_h_log = 104.0;
    let tb_w_phys = (tb_w_log * scale).round() as i32;
    let tb_h_phys = (tb_h_log * scale).round() as i32;

    // 计算贴图真实内容框下沿（去掉 28px 透明阴影边距）
    let pad_phys = (28.0 * scale).round() as i32;
    let content_left = pos.x + pad_phys;
    let content_bottom = pos.y + size.height as i32 - pad_phys;
    let content_top = pos.y + pad_phys;

    let monitors = win32_helper::list_monitors();
    let (_, mx, my, mw, mh) = monitors
        .into_iter()
        .find(|&(_, x, y, w, h)| content_left >= x && content_left < x + w && content_top >= y && content_top < y + h)
        .unwrap_or((0, 0, 0, 1920, 1080));

    let tx = content_left.max(mx).min((mx + mw - tb_w_phys).max(mx));
    let mut ty = content_bottom + (6.0 * scale).round() as i32;
    if ty + tb_h_phys > my + mh {
        ty = (content_top - tb_h_phys - (6.0 * scale).round() as i32).max(my);
    }

    if let Some(win) = app.get_webview_window("snip-pin-toolbar") {
        let id_json = serde_json::to_string(&id).unwrap_or_else(|_| "\"\"".into());
        let _ = win.eval(&format!("if (window.setToolbarPinId) window.setToolbarPinId({id_json}); void 0;"));
        let _ = win.set_position(PhysicalPosition::new(tx, ty));
        let _ = win.set_size(PhysicalSize::new(tb_w_phys as u32, tb_h_phys as u32));
        let _ = win.show();
        let _ = win.set_always_on_top(true);
        return Ok(());
    }

    let url = if cfg!(dev) {
        WebviewUrl::External(format!("http://127.0.0.1:21047/windows/snip-pin-toolbar.html?id={id}").parse().unwrap())
    } else {
        WebviewUrl::App(format!("windows/snip-pin-toolbar.html?id={id}").into())
    };

    let win = WebviewWindowBuilder::new(&app, "snip-pin-toolbar", url)
        .title("Pin Toolbar")
        .inner_size(tb_w_log, tb_h_log)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .visible(false)
        .build()
        .map_err(|e| format!("创建贴图工具栏失败: {e}"))?;

    let _ = win.set_position(PhysicalPosition::new(tx, ty));
    let _ = win.show();
    let _ = win.set_always_on_top(true);
    Ok(())
}

#[tauri::command]
pub fn snip_hide_pin_toolbar(app: AppHandle) {
    if let Some(win) = app.get_webview_window("snip-pin-toolbar") {
        let _ = win.hide();
    }
}

#[tauri::command]
pub fn snip_pin_toolbar_action(app: AppHandle, id: String, payload_json: String) {
    let label = pin_label_from_id(&id);
    if let Some(win) = app.get_webview_window(&label) {
        let _ = win.eval(&format!(
            "if (window.handlePinToolbarAction) window.handlePinToolbarAction({payload_json}); void 0;"
        ));
    }
}
