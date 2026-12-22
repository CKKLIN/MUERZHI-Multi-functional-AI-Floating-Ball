// 自动更新模块（方案二：GitHub Releases 全自动更新为主 + Gitee API 检测兜底）
//
// 1. 启动后延迟 3 秒异步检查：先走 tauri-plugin-updater 请求 GitHub Releases 的 latest.json；
//    若有新版，后台静默下载并校验 Ed25519 签名，就绪后直接安装并重启应用（不弹对话框询问）。
// 2. 若 GitHub 请求超时/失败（例如国内网络受限），自动降级请求 Gitee 公开 API v5 获取最新 Release，
//    比对版本号后记录日志（不弹对话框；用户可在「关于」页手动检查并前往 Gitee 下载）。
// 3. 提供 check_for_updates / install_github_update 命令供前端「关于」页手动触发。

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

static UPDATING: AtomicBool = AtomicBool::new(false);

struct UpdatingGuard;

impl UpdatingGuard {
    fn try_acquire() -> Option<Self> {
        if UPDATING
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            Some(Self)
        } else {
            None
        }
    }
}

impl Drop for UpdatingGuard {
    fn drop(&mut self) {
        UPDATING.store(false, Ordering::SeqCst);
    }
}

const GITEE_LATEST_API: &str =
    "https://gitee.com/api/v5/repos/CKKLIN/MUERZHI-Multi-functional-AI-Floating-Ball/releases/latest";
const GITEE_RELEASES_PAGE: &str =
    "https://gitee.com/CKKLIN/MUERZHI-Multi-functional-AI-Floating-Ball/releases";
const CHECK_TIMEOUT: Duration = Duration::from_secs(8);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    /// "up_to_date" | "github_available" | "gitee_available" | "error"
    pub status: String,
    /// "github" | "gitee" | "none"
    pub source: String,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub notes: Option<String>,
    pub download_url: Option<String>,
    pub message: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GiteeRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    html_url: Option<String>,
}

/// 解析语义化版本号为 (major, minor, patch)，忽略前导 `v`/`V` 与 `-prerelease`/`+build` 后缀。
pub fn parse_semver_triplet(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

/// 判断远程版本是否严格大于当前版本。
pub fn is_newer_version(remote: &str, current: &str) -> bool {
    match (parse_semver_triplet(remote), parse_semver_triplet(current)) {
        (Some(r), Some(c)) => r > c,
        _ => false,
    }
}

async fn fetch_gitee_latest() -> Result<GiteeRelease, String> {
    let client = reqwest::Client::builder()
        .timeout(CHECK_TIMEOUT)
        .user_agent(format!("MUERZHI/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败: {e}"))?;

    let resp = client
        .get(GITEE_LATEST_API)
        .send()
        .await
        .map_err(|e| format!("请求 Gitee API 失败: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Gitee API 返回状态码: {}", resp.status()));
    }

    resp.json::<GiteeRelease>()
        .await
        .map_err(|e| format!("解析 Gitee Release 响应失败: {e}"))
}

#[cfg_attr(debug_assertions, allow(dead_code))]
fn show_updating_toast(app: &AppHandle) {
    use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};
    if let Some(win) = app.get_webview_window("update-toast") {
        let _ = win.show();
        return;
    }
    let url = if cfg!(dev) {
        WebviewUrl::External(
            "http://127.0.0.1:21047/windows/update-toast.html"
                .parse()
                .expect("valid url"),
        )
    } else {
        WebviewUrl::App("windows/update-toast.html".into())
    };
    let w = 180.0;
    let h = 56.0;
    let mut builder = WebviewWindowBuilder::new(app, "update-toast", url)
        .title("Updating")
        .inner_size(w, h)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .focused(false);
    if let Ok(Some(mon)) = app.primary_monitor() {
        let sf = mon.scale_factor();
        let mw = mon.size().width as f64 / sf;
        let mx = mon.position().x as f64 / sf;
        let my = mon.position().y as f64 / sf;
        builder = builder.position(mx + (mw - w) / 2.0, my + 24.0);
    }
    if let Ok(win) = builder.build() {
        let _ = win.set_ignore_cursor_events(true);
    }
}

#[cfg_attr(debug_assertions, allow(dead_code))]
fn hide_updating_toast(app: &AppHandle) {
    use tauri::Manager;
    if let Some(win) = app.get_webview_window("update-toast") {
        let _ = win.close();
    }
}

/// 启动后异步检查更新：GitHub 全自动更新为主（下载校验后直接安装重启），失败时降级为 Gitee API 检测。
#[cfg_attr(debug_assertions, allow(dead_code))]
pub async fn check_on_startup(app: AppHandle) {
    tokio::time::sleep(Duration::from_secs(3)).await;
    let Some(_guard) = UpdatingGuard::try_acquire() else {
        log::info!("已有更新任务在进行中，跳过启动自动检查");
        return;
    };
    let current = env!("CARGO_PKG_VERSION");

    let github_result = match app.updater_builder().timeout(CHECK_TIMEOUT).build() {
        Ok(updater) => updater.check().await,
        Err(e) => {
            log::warn!("构建 GitHub updater 失败: {}", e);
            return;
        }
    };

    match github_result {
        Ok(Some(found)) => {
            let new_ver = found.version.clone();
            log::info!("GitHub 发现新版本 v{}（当前 v{}），开始下载...", new_ver, current);
            show_updating_toast(&app);
            // 下载安装包使用长超时（含 ffmpeg 的 NSIS 包约数十 MB，8s 检查超时不够下载）
            let dl_update = match app.updater_builder().timeout(DOWNLOAD_TIMEOUT).build() {
                Ok(dl_updater) => match dl_updater.check().await {
                    Ok(Some(u)) => u,
                    _ => found,
                },
                Err(_) => found,
            };
            match dl_update.download(|_chunk, _total| {}, || {}).await {
                Ok(bytes) => {
                    log::info!(
                        "GitHub 新版本 v{} 下载完成（{} bytes），准备安装并重启...",
                        new_ver,
                        bytes.len()
                    );
                    if crate::modules::recording::SessionState::global().phase() != 0 {
                        log::info!("当前正在录制或处理视频，等待完成后再安装更新 v{}...", new_ver);
                        while crate::modules::recording::SessionState::global().phase() != 0 {
                            tokio::time::sleep(Duration::from_secs(5)).await;
                        }
                    }
                    match tokio::task::spawn_blocking(move || dl_update.install(bytes)).await {
                        Ok(Ok(())) => {
                            log::info!("更新 v{} 安装完成，即将重启", new_ver);
                            app.restart();
                        }
                        Ok(Err(e)) => {
                            hide_updating_toast(&app);
                            log::error!("安装更新 v{} 失败: {}", new_ver, e);
                        }
                        Err(e) => {
                            hide_updating_toast(&app);
                            log::error!("安装更新 v{} 任务异常: {}", new_ver, e);
                        }
                    }
                    return;
                }
                Err(e) => {
                    hide_updating_toast(&app);
                    log::warn!("GitHub 下载更新失败（{}），降级检测 Gitee...", e);
                }
            }
        }
        Ok(None) => {
            log::info!("GitHub 检查更新：当前已是最新版本 v{}", current);
            return;
        }
        Err(e) => {
            log::warn!("GitHub 检查更新失败（{}），降级检测 Gitee...", e);
        }
    }

    // 降级：Gitee API 检测
    match fetch_gitee_latest().await {
        Ok(rel) => {
            if is_newer_version(&rel.tag_name, current) {
                log::info!(
                    "Gitee 检测到新版本 {}（当前 v{}），可通过「关于」页前往下载",
                    rel.tag_name,
                    current
                );
            } else {
                log::info!(
                    "Gitee 检查更新：当前已是最新版本（当前 v{}，远端 {}）",
                    current,
                    rel.tag_name
                );
            }
        }
        Err(e) => {
            log::warn!("Gitee 兜底检查更新也失败（忽略继续运行）: {}", e);
        }
    }
}

/// 前端手动检查更新（先查 GitHub，失败则降级查 Gitee）
#[tauri::command]
pub async fn check_for_updates(app: AppHandle) -> Result<UpdateCheckResult, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();

    if let Ok(updater) = app.updater_builder().timeout(CHECK_TIMEOUT).build() {
        match updater.check().await {
            Ok(Some(update)) => {
                return Ok(UpdateCheckResult {
                    status: "github_available".to_string(),
                    source: "github".to_string(),
                    current_version: current,
                    latest_version: Some(update.version.clone()),
                    notes: update.body.clone(),
                    download_url: None,
                    message: None,
                });
            }
            Ok(None) => {
                return Ok(UpdateCheckResult {
                    status: "up_to_date".to_string(),
                    source: "github".to_string(),
                    current_version: current,
                    latest_version: None,
                    notes: None,
                    download_url: None,
                    message: None,
                });
            }
            Err(e) => {
                log::warn!("手动检查 GitHub 更新失败（{}），降级查询 Gitee", e);
            }
        }
    }

    match fetch_gitee_latest().await {
        Ok(rel) => {
            if is_newer_version(&rel.tag_name, &current) {
                let ver = rel.tag_name.trim().trim_start_matches(['v', 'V']).to_string();
                let url = rel
                    .html_url
                    .filter(|u| !u.trim().is_empty())
                    .unwrap_or_else(|| GITEE_RELEASES_PAGE.to_string());
                Ok(UpdateCheckResult {
                    status: "gitee_available".to_string(),
                    source: "gitee".to_string(),
                    current_version: current,
                    latest_version: Some(ver),
                    notes: rel.body.or(rel.name),
                    download_url: Some(url),
                    message: None,
                })
            } else {
                Ok(UpdateCheckResult {
                    status: "up_to_date".to_string(),
                    source: "gitee".to_string(),
                    current_version: current,
                    latest_version: Some(
                        rel.tag_name.trim().trim_start_matches(['v', 'V']).to_string(),
                    ),
                    notes: None,
                    download_url: None,
                    message: None,
                })
            }
        }
        Err(e) => Ok(UpdateCheckResult {
            status: "error".to_string(),
            source: "none".to_string(),
            current_version: current,
            latest_version: None,
            notes: None,
            download_url: None,
            message: Some(e),
        }),
    }
}

/// 从 GitHub 下载并安装更新，随后重启应用
#[tauri::command]
pub async fn install_github_update(app: AppHandle) -> Result<(), String> {
    let Some(_guard) = UpdatingGuard::try_acquire() else {
        return Err("正在后台检查或安装更新，请稍后再试".to_string());
    };

    let updater = app
        .updater_builder()
        .timeout(DOWNLOAD_TIMEOUT)
        .build()
        .map_err(|e| format!("初始化更新器失败: {e}"))?;

    let update = updater
        .check()
        .await
        .map_err(|e| format!("检查更新失败: {e}"))?
        .ok_or_else(|| "当前已是最新版本".to_string())?;

    let ver = update.version.clone();
    log::info!("手动触发下载并安装 GitHub 更新 v{}", ver);
    update
        .download_and_install(|_chunk, _total| {}, || {})
        .await
        .map_err(|e| format!("下载或安装更新失败: {e}"))?;

    log::info!("更新 v{} 安装完成，即将重启", ver);
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_prefixes_and_suffixes() {
        assert_eq!(parse_semver_triplet("v2.3.1"), Some((2, 3, 1)));
        assert_eq!(parse_semver_triplet("V2.4.0-beta.1+build"), Some((2, 4, 0)));
        assert_eq!(parse_semver_triplet("2.3"), Some((2, 3, 0)));
        assert_eq!(parse_semver_triplet("invalid"), None);

        assert!(is_newer_version("v2.3.2", "2.3.1"));
        assert!(is_newer_version("2.4.0", "2.3.9"));
        assert!(!is_newer_version("v2.3.1", "2.3.1"));
        assert!(!is_newer_version("v1.1.2", "2.3.1"));
    }
}
