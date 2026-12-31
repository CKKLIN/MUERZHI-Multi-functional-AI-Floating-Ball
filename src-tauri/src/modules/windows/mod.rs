// 窗口体系模块索引：P1 主/AI/设置/关于；P2 悬浮球 + 后续（区域选择/AI岛/便签/提醒/散热面板）
pub mod ai_island;
pub mod floating_ball;
pub mod phone_mirror;
pub mod region;
pub mod todo_windows;
pub mod tray_menu;

// 内部共享符号（命令经 generate_handler 的完整路径 modules::windows::floating_ball::xxx 注册）
#[allow(unused_imports)]
pub use floating_ball::{
    animate_snap_to_edge, ball_center_for_overlay, clear_ball_position, clear_snap, hide_ball,
    load_ball_position, restore_snap_if_needed, show_ball, BallState, SnapSide, BALL_SIZE,
};

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl};

/// 强制窗口重绘一遍（show 之后补一次 INVALIDATE + 立即更新）
///
/// ⚠️ 这**不是**「窗口空白」的修复，那类问题的真因是 dev server 只监听 IPv6、
/// WebView2 走 localhost 先撞 IPv4 超时（见 vite.config.ts server.host 注释）——
/// 页面根本没加载完，窗口自然空白，与重绘无关。
/// 这里保留 RedrawWindow 是另一类场景的兜底：隐藏创建的 WebView 窗口 show 后
/// 偶发停在背景色，重绘能把它拉回来。成本极低（一次同步 INVALIDATE），留着无害。
///
/// RedrawWindow(RDW_INVALIDATE|RDW_UPDATENOW) 走 INVALIDATE 后立刻 UpdateWindow，
/// 同步等到重绘完成再返回；非 Windows / 取不到 HWND 时静默跳过。
#[cfg(windows)]
pub fn force_redraw(win: &tauri::WebviewWindow) {
    use windows_sys::Win32::Graphics::Gdi::{
        RedrawWindow, RDW_ALLCHILDREN, RDW_INVALIDATE, RDW_UPDATENOW,
    };

    // Tauri 的 HWND（windows crate，NewType）→ windows_sys 0.61 的 HWND（裸指针别名）
    let Ok(hwnd) = win.hwnd() else {
        return;
    };
    let hwnd = hwnd.0 as *mut std::ffi::c_void;
    // 空 HWND 传进 Win32 只会得到一个无意义的失败返回，直接跳过
    if hwnd.is_null() {
        return;
    }
    unsafe {
        RedrawWindow(
            hwnd,
            std::ptr::null(),
            std::ptr::null_mut(),
            RDW_INVALIDATE | RDW_UPDATENOW | RDW_ALLCHILDREN,
        );
    }
}

/// 非 Windows 平台无此问题，空实现保持调用点不写 cfg 分支
#[cfg(not(windows))]
pub fn force_redraw(_win: &tauri::WebviewWindow) {}

/// 刷新 WebView2 合成表面与子窗口几何（防止隐藏/遮挡/多窗创建后透明窗体画面或输入停滞）
#[cfg(windows)]
pub fn refresh_webview_surface(win: &tauri::WebviewWindow) {
    if !win.is_visible().unwrap_or(false) || win.is_minimized().unwrap_or(false) {
        return;
    }
    let Ok(hwnd) = win.hwnd() else {
        return;
    };
    let parent_raw = hwnd.0 as isize;
    let _ = win.with_webview(move |webview| unsafe {
        use windows_sys::Win32::Foundation::{HWND, RECT};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetClientRect, SetWindowPos, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOZORDER,
        };
        let controller = webview.controller();
        let _ = controller.SetIsVisible(true);
        let _ = controller.NotifyParentWindowPositionChanged();

        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetClientRect(parent_raw as HWND, &mut rect) != 0 {
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            if w > 0 && h > 0 {
                let _ = controller.SetBounds(windows::Win32::Foundation::RECT {
                    left: 0,
                    top: 0,
                    right: w,
                    bottom: h,
                });
                let mut child_hwnd = windows::Win32::Foundation::HWND::default();
                if controller.ParentWindow(&mut child_hwnd).is_ok() && !child_hwnd.0.is_null() {
                    SetWindowPos(
                        child_hwnd.0 as HWND,
                        std::ptr::null_mut(),
                        0,
                        0,
                        w,
                        h,
                        SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                }
            }
        }
    });
    force_redraw(win);
}

#[cfg(not(windows))]
pub fn refresh_webview_surface(_win: &tauri::WebviewWindow) {}

/// 为 tool-runner 系列多窗口挂载聚焦表面刷新钩子，避免多窗遮挡切换后透明表面冻结
pub fn attach_tool_runner_surface_guard(app: &tauri::AppHandle, win: &tauri::WebviewWindow) {
    let app_focus = app.clone();
    let label_focus = win.label().to_string();
    win.on_window_event(move |ev| {
        if matches!(ev, tauri::WindowEvent::Focused(true)) {
            let app_inner = app_focus.clone();
            let label_inner = label_focus.clone();
            let _ = app_focus.run_on_main_thread(move || {
                if let Some(w) = app_inner.get_webview_window(&label_inner) {
                    refresh_webview_surface(&w);
                }
            });
        }
    });
}

/// 为无边框透明窗口移除系统非客户区边框（解决聚焦/失焦时顶部出现直角边框问题）
#[cfg(windows)]
pub fn apply_window_corners(win: &tauri::WebviewWindow) {
    let Ok(hwnd) = win.hwnd() else {
        return;
    };
    let hwnd = hwnd.0 as *mut std::ffi::c_void;
    if hwnd.is_null() {
        return;
    }

    // 0. 子类化窗口过程：拦截 WM_NCPAINT 与 WM_NCACTIVATE，防止窗口失焦时
    //    DefWindowProc 在圆角上方重绘非客户区直角边框（lParam = -1 禁止重绘 NC 区）。
    install_nc_guard(hwnd as isize);

    // 1. 清除 WS_CAPTION | WS_THICKFRAME 并启用 WS_POPUP：
    //    Windows 11 DWM 会给非 WS_POPUP 的透明窗口在失焦时绘制矩形/8px背板，
    //    加上 WS_POPUP 后 DWM 走纯 Alpha 合成，聚焦/失焦圆角下方都不会露出直角或小圆角。
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetWindowLongW, SetWindowLongW, SetWindowPos, GWL_STYLE, SWP_FRAMECHANGED,
            SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, WS_CAPTION,
            WS_POPUP, WS_THICKFRAME,
        };
        let style = GetWindowLongW(hwnd as _, GWL_STYLE) as u32;
        if style != 0 {
            let desired = (style & !(WS_CAPTION | WS_THICKFRAME)) | WS_POPUP;
            if desired != style {
                SetWindowLongW(hwnd as _, GWL_STYLE, desired as i32);
                SetWindowPos(
                    hwnd as _,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED
                        | SWP_NOMOVE
                        | SWP_NOSIZE
                        | SWP_NOZORDER
                        | SWP_NOOWNERZORDER
                        | SWP_NOACTIVATE,
                );
            }
        }
    }

    // 2. Windows 11 DWMWA_WINDOW_CORNER_PREFERENCE (33) & DWMWA_BORDER_COLOR (34)
    type DwmSetWindowAttributeFn = unsafe extern "system" fn(
        hwnd: *mut std::ffi::c_void,
        dw_attribute: u32,
        pv_attribute: *const std::ffi::c_void,
        cb_attribute: u32,
    ) -> i32;

    static DWM_SET_ATTR: OnceLock<Option<DwmSetWindowAttributeFn>> = OnceLock::new();
    let func = *DWM_SET_ATTR.get_or_init(|| unsafe {
        use windows_sys::Win32::Foundation::FreeLibrary;
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
        let dwmapi = LoadLibraryA(b"dwmapi.dll\0".as_ptr());
        if dwmapi.is_null() {
            return None;
        }
        match GetProcAddress(dwmapi, b"DwmSetWindowAttribute\0".as_ptr()) {
            Some(f) => Some(std::mem::transmute::<_, DwmSetWindowAttributeFn>(f)),
            None => {
                let _ = FreeLibrary(dwmapi);
                None
            }
        }
    });
    if let Some(func) = func {
        // 透明无边框窗口由 WebView2 CSS 自己渲染圆角，禁用 DWM 强制圆角裁切与系统 1px 边框。
        const DWMWCP_DONOTROUND: u32 = 1;
        const DWMWA_BORDER_COLOR: u32 = 34;
        const DWMWA_COLOR_NONE: u32 = 0xFFFFFFFE;
        unsafe {
            let _ = func(
                hwnd,
                33, // DWMWA_WINDOW_CORNER_PREFERENCE
                &DWMWCP_DONOTROUND as *const _ as *const _,
                std::mem::size_of::<u32>() as u32,
            );
            let _ = func(
                hwnd,
                DWMWA_BORDER_COLOR,
                &DWMWA_COLOR_NONE as *const _ as *const _,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
}

#[cfg(windows)]
fn install_nc_guard(hwnd_val: isize) {
    use std::collections::HashMap;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, SetWindowLongPtrW, GWLP_WNDPROC, WM_NCACTIVATE, WM_NCDESTROY, WM_NCPAINT,
        WNDPROC,
    };

    static ORIG_PROCS: OnceLock<Mutex<HashMap<isize, isize>>> = OnceLock::new();

    unsafe extern "system" fn nc_guard_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let map = ORIG_PROCS.get_or_init(|| Mutex::new(HashMap::new()));
        let orig = map.lock().ok().and_then(|m| m.get(&(hwnd as isize)).copied());
        if msg == WM_NCPAINT {
            return 0;
        }
        if msg == WM_NCDESTROY {
            if let Ok(mut m) = map.lock() {
                m.remove(&(hwnd as isize));
            }
        }
        let next_lparam = if msg == WM_NCACTIVATE { -1 } else { lparam };
        if let Some(prev) = orig {
            let proc_fn: WNDPROC = Some(std::mem::transmute(prev));
            return CallWindowProcW(proc_fn, hwnd, msg, wparam, next_lparam);
        }
        0
    }

    let map = ORIG_PROCS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = match map.lock() {
        Ok(g) => g,
        Err(_) => return,
    };
    if guard.contains_key(&hwnd_val) {
        return;
    }
    unsafe {
        let prev = SetWindowLongPtrW(
            hwnd_val as HWND,
            GWLP_WNDPROC,
            nc_guard_proc as *const () as isize,
        );
        if prev != 0 {
            guard.insert(hwnd_val, prev);
        }
    }
}

#[cfg(not(windows))]
pub fn apply_window_corners(_win: &tauri::WebviewWindow) {}


/// 显示 + 聚焦（所有「把隐藏窗口拉出来给用户看」的路径统一走这里）
///
/// 两点都要有：① SW_SHOW 对**最小化**窗口无效（得 SW_RESTORE），少了 unminimize
/// 用户看到的是「点了没反应」——录制结束恢复主窗口、open_or_focus 复用已有窗口
/// 都踩过这个；② 隐藏创建的 WebView 窗口 show 后偶发停在背景色，补一次重绘。
pub fn show_and_refresh(win: &tauri::WebviewWindow) {
    // SW_SHOW 对**最小化**窗口无效（得 SW_RESTORE），少了 unminimize 用户看到的是
    // 「点了没反应」—— 录制结束恢复主窗口、open_or_focus 复用已有窗口都踩过这个。
    let _ = win.unminimize();
    let _ = win.show();
    // 重绘必须排在 show 之后：show 前重绘会被随后的 SW_SHOW 覆盖掉
    force_redraw(win);
    apply_window_corners(win);
    let _ = win.set_focus();
}

/// 打开或聚焦 Vue hash 路由窗口（对齐 index.ts showAiWindow/showSettingsWindow）
///
/// ai/settings/todo/about **不再在 tauri.conf.json 预定义**：启动时每个窗口是一个
/// WebView2 进程（内存几十 MB），主用户路径是「开箱只看悬浮球」，这四窗大多一次
/// 都不开 —— 全部改为首次 open_or_focus 时按需创建（本函数同时承担重建：窗口被
/// close 销毁后走同一分支）。visible(false) 建出，**等页面加载完（on_page_load Finished，
/// 3s 超时兜底）再 show+focus**，避免用户看到背景色空窗后才等 Vue 挂载。
static BUILDING_LABELS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

struct LabelBuildGuard(String);
impl Drop for LabelBuildGuard {
    fn drop(&mut self) {
        if let Some(set) = BUILDING_LABELS.get() {
            set.lock().unwrap().remove(&self.0);
        }
    }
}

pub fn open_or_focus(app: &tauri::AppHandle, label: &str, hash_route: &str) {
    if let Some(win) = app.get_webview_window(label) {
        log::info!("open_or_focus: {label} 已存在 → unminimize + show + 重绘 + focus");
        show_and_refresh(&win);
        return;
    }
    let set = BUILDING_LABELS.get_or_init(|| Mutex::new(HashSet::new()));
    if !set.lock().unwrap().insert(label.to_string()) {
        log::info!("open_or_focus: {label} 已有建窗在途，跳过重复请求");
        return;
    }
    let _build_guard = LabelBuildGuard(label.to_string());
    log::info!("open_or_focus: {label} 不存在 → 按需创建（route={hash_route}）");
    let (title, size, resizable, skip_taskbar) = match label {
        "ai" => ("AI 助手", (480.0, 540.0), true, false),
        "snipaste" => ("截图贴图", (540.0, 580.0), true, false),
        "settings" => ("设置", (420.0, 480.0), true, false),
        "todo" => ("待办便签", (420.0, 520.0), true, false),
        "tools" => ("工具箱", (540.0, 480.0), true, false),
        "tool-runner" => ("自定义工具", (800.0, 560.0), true, false),
        "about" => ("关于", (360.0, 400.0), false, true),
        _ => ("窗口", (480.0, 480.0), true, false),
    };
    // hash 直接写进 URL，dev/prod 同构（hash_route 自带前导 "/"）。
    // ⚠️ 原先 prod 走 WebviewUrl::App("index.html") 再 build() 后 eval
    // window.location.hash —— 但 eval 早于页面加载完成，打在加载中的文档上，
    // 路由根本没设上（首屏空白/停在 /）。App URL 支持 "index.html#/route" 形态。
    let url = if cfg!(dev) {
        // 用 127.0.0.1 而非 localhost：Windows 上 localhost 先解析 IPv4，
        // 不通则回退 IPv6、每次都要等满连接超时（见 vite.config.ts server.host 注释）
        WebviewUrl::External(
            format!("http://127.0.0.1:21047/#{hash_route}")
                .parse()
                .expect("valid url"),
        )
    } else {
        WebviewUrl::App(format!("index.html#{hash_route}").into())
    };
    match tauri::WebviewWindowBuilder::new(app, label, url)
        .title(title)
        .inner_size(size.0, size.1)
        .decorations(false)
        .resizable(resizable)
        .maximizable(resizable)
        .minimizable(resizable)
        .skip_taskbar(skip_taskbar)
        .visible(false)
        .transparent(true)
        .shadow(false)
        // 等 Vue 完成 i18n/theme 拉取并挂载渲染首帧后再由 app_window_ready 显示，
        // 彻底避免 PageLoadEvent::Finished 时 #app 仍空白导致的开窗闪屏；
        // 保留 1.8s 超时兜底确保异常情况也能显示。
        .build()
    {
        Ok(win) => {
            apply_window_corners(&win);
            if label == "tool-runner" {
                attach_tool_runner_surface_guard(app, &win);
            }
            let app = app.clone();
            let label_owned = label.to_string();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(1800)).await;
                if let Some(w) = app.get_webview_window(&label_owned) {
                    if !w.is_visible().unwrap_or(false) {
                        log::warn!("open_or_focus({label_owned}): 首帧就绪超时，兜底显示窗口");
                        show_and_refresh(&w);
                    }
                }
            });
        }
        Err(e) => log::error!("open_or_focus({label}) failed: {e}"),
    }
}

#[tauri::command]
pub fn app_window_ready(window: tauri::WebviewWindow, app: tauri::AppHandle) {
    // "main" 窗口启动时故意保持隐藏（仅从悬浮球/托盘主动打开时显示），不自动 show
    if window.label() == "main" {
        return;
    }
    if !window.is_visible().unwrap_or(true) {
        show_and_refresh(&window);
        if window.label().starts_with("tool-runner-") {
            if let Some(main_runner) = app.get_webview_window("tool-runner") {
                refresh_webview_surface(&main_runner);
            }
        }
    }
}

/// 关于窗口（对齐 ipc-handlers.ts L301-336：小窗 360x400、skipTaskbar）
/// 走与 ai/settings 相同的 Vue hash 路由路径（窗口在 tauri.conf.json 预定义）
pub fn open_about_window(app: &tauri::AppHandle) {
    open_or_focus(app, "about", "/about");
}

pub fn open_tools_window(app: &tauri::AppHandle) {
    open_or_focus(app, "tools", "/tools");
}

#[tauri::command]
pub async fn show_tools_window(app: AppHandle) {
    open_tools_window(&app);
}

#[tauri::command]
pub async fn show_about_window(app: AppHandle) {
    open_about_window(&app);
}

#[tauri::command]
pub fn close_about_window(app: AppHandle) {
    if let Some(win) = app.get_webview_window("about") {
        let _ = win.close();
    }
}

/// 关于窗「检查更新」按钮：打开 GitHub releases 页
#[tauri::command]
pub async fn open_external(app: AppHandle, url: String) {
    use tauri_plugin_opener::OpenerExt;
    let target = url.clone();
    if let Err(e) = app.opener().open_url(target, None::<&str>) {
        log::error!("open_external({url}) failed: {e}");
    }
}

/// 用系统默认程序打开本地文件（录制历史点击 → 系统视频播放器）
///
/// 为什么不在前端直接用 plugin-opener 的 `openPath`：那是 JS 命令，受 capabilities 的
/// opener scope 约束 —— `opener:default` 只含 allow-open-url / allow-reveal-item-in-dir，
/// 不含 allow-open-path；而 open_path 的命令作用域没配条目时**一律拒绝**
/// （插件侧 `Error::ForbiddenPath`），表现就是「点历史列表毫无反应」（前端 catch 里静默）。
/// 走 Rust 侧调用不受 JS 命令作用域限制，也省得为开自己的录制文件放开一大片路径权限。
#[tauri::command]
pub async fn open_local_path(app: AppHandle, path: String) {
    use tauri_plugin_opener::OpenerExt;
    let target = path.clone();
    if let Err(e) = app.opener().open_path(target, None::<&str>) {
        log::error!("open_local_path({path}) failed: {e}");
    }
}

/// 在文件管理器里打开日志目录并选中日志文件（设置页「打开日志目录」入口）
///
/// 与 open_local_path 同理走 Rust 侧 opener：reveal_item_in_dir 不受 JS 命令作用域限制。
/// 文件不存在（首次启动还没写过日志）就退化为打开目录本身。
#[tauri::command]
pub async fn open_log_dir(app: AppHandle) {
    use tauri_plugin_opener::OpenerExt;
    let dir = match app.path().app_log_dir() {
        Ok(d) => d,
        Err(e) => {
            log::error!("open_log_dir: 日志目录解析失败: {e}");
            return;
        }
    };
    let file = dir.join("muerzhi.log");
    if file.exists() {
        let target = file.to_string_lossy().to_string();
        if let Err(e) = app.opener().reveal_item_in_dir(&target) {
            log::error!("open_log_dir: reveal({target}) failed: {e}");
        }
    } else {
        let target = dir.to_string_lossy().to_string();
        if let Err(e) = app.opener().open_path(target, None::<&str>) {
            log::error!("open_log_dir: open({}) failed: {e}", dir.display());
        }
    }
    log::info!("open_log_dir: {}", dir.display());
}

/// 主窗口关闭语义（对齐 index.ts L95-103）：通知渲染层释放录制资源 → 隐藏不销毁。
pub fn setup_main_window_close_guard(app: &tauri::AppHandle) {
    let Some(main) = app.get_webview_window("main") else {
        return;
    };
    apply_window_corners(&main);
    let app = app.clone();
    main.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = app.emit("app-main-window-close", ());
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.hide();
            }
        }
    });
}

// ===== 主窗口显示 =====

/// 显示主窗口
///
/// 刻意**不做**「等页面加载完再显示」：实测冷启动主窗口页面要 87~113 秒才加载完
/// （Vite 编译依赖），压着不显示的话用户点了菜单要干等一分多钟，比空白更像卡死。
/// 现在的做法是立即显示，靠 index.html 里的加载占位兜住这段空窗期 —— HTML 本身
/// 1 秒内就到，用户看到的是「加载中…」而不是一片背景色（见 index.html 注释）。
/// 那道占位同时让「空白」的观感消失，这才是这个 bug 该有的修法。
pub fn show_main_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        show_and_refresh(&win);
    }
}
