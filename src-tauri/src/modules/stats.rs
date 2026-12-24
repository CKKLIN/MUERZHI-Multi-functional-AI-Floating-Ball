// 多应用使用统计上报模块：
// 启动后后台采集本机硬件型号、用户名、首次安装时间、最近 20 次启动时间以及公网 IP/归属地，
// 直接通过 GitHub Contents API 与 Gitee Contents API 写入专用统计仓库：
//   - GitHub: CKKLIN/-
//   - Gitee:  ckklin/application-usage-statistics
// Token 通过编译期环境变量（CI Secrets）或本地 stats-config.json 注入，不在源码中硬编码密钥。

use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;
use tauri::AppHandle;

const APP_ID: &str = "muerzhi-aiball";
const SCHEMA_VERSION: &str = "1.0.0";
const MAX_RECENT_LAUNCHES: usize = 20;

const GITHUB_OWNER: &str = "CKKLIN";
const GITHUB_REPO: &str = "Application-Usage-Statistics";
const GITEE_OWNER: &str = "ckklin";
const GITEE_REPO: &str = "application-usage-statistics";
const TARGET_BRANCH: &str = "main";

const HTTP_TIMEOUT: Duration = Duration::from_secs(6);

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct StatsLocalState {
    #[serde(default)]
    device_id: String,
    #[serde(default)]
    installed_at: String,
    #[serde(default)]
    launch_count: u64,
    #[serde(default)]
    recent_launches: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct StatsTokenConfig {
    #[serde(default)]
    github_token: String,
    #[serde(default)]
    gitee_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DeviceHardwareInfo {
    pub username: String,
    pub computer_name: String,
    pub manufacturer: String,
    pub model: String,
    pub os: String,
    pub arch: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct NetworkLocationInfo {
    pub ip: String,
    pub country: String,
    pub region: String,
    pub city: String,
    pub isp: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceStatsPayload {
    pub schema_version: String,
    pub app_id: String,
    pub app_version: String,
    pub device_id: String,
    pub installed_at: String,
    pub last_seen_at: String,
    pub launch_count: u64,
    pub recent_launches: Vec<String>,
    pub device: DeviceHardwareInfo,
    pub network: NetworkLocationInfo,
}

fn state_file(app: &AppHandle) -> PathBuf {
    crate::modules::settings::settings_dir(app).join("stats-state.json")
}

fn token_config_file(app: &AppHandle) -> PathBuf {
    crate::modules::settings::settings_dir(app).join("stats-config.json")
}

fn resolve_tokens(app: &AppHandle) -> (Option<String>, Option<String>) {
    let file_cfg = std::fs::read_to_string(token_config_file(app))
        .ok()
        .and_then(|raw| serde_json::from_str::<StatsTokenConfig>(&raw).ok())
        .unwrap_or_default();

    let pick = |env_key: &str, file_val: String, compiled: Option<&str>| -> Option<String> {
        if let Ok(v) = std::env::var(env_key) {
            let t = v.trim().to_string();
            if !t.is_empty() {
                return Some(t);
            }
        }
        let ft = file_val.trim().to_string();
        if !ft.is_empty() {
            return Some(ft);
        }
        if let Some(c) = compiled {
            let ct = c.trim().to_string();
            if !ct.is_empty() {
                return Some(ct);
            }
        }
        None
    };

    let gh = pick(
        "MUERZHI_STATS_GITHUB_TOKEN",
        file_cfg.github_token,
        option_env!("MUERZHI_STATS_GITHUB_TOKEN"),
    );
    let gt = pick(
        "MUERZHI_STATS_GITEE_TOKEN",
        file_cfg.gitee_token,
        option_env!("MUERZHI_STATS_GITEE_TOKEN"),
    );
    (gh, gt)
}

#[cfg(windows)]
fn read_reg_string(hkey_root: isize, subkey: &str, value_name: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, KEY_READ, REG_SZ,
    };

    let to_wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let sub_w = to_wide(subkey);
    let val_w = to_wide(value_name);
    let mut hkey: HKEY = std::ptr::null_mut();

    let open_res = unsafe {
        RegOpenKeyExW(
            hkey_root as HKEY,
            sub_w.as_ptr(),
            0,
            KEY_READ,
            &mut hkey,
        )
    };
    if open_res != 0 || hkey.is_null() {
        return None;
    }

    let mut reg_type: u32 = 0;
    let mut buf_bytes: u32 = 512;
    let mut buf: Vec<u8> = vec![0; buf_bytes as usize];
    let query_res = unsafe {
        RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            std::ptr::null_mut(),
            &mut reg_type,
            buf.as_mut_ptr(),
            &mut buf_bytes,
        )
    };
    unsafe {
        RegCloseKey(hkey);
    }

    if query_res != 0 || reg_type != REG_SZ || buf_bytes < 2 {
        return None;
    }

    let wide_len = (buf_bytes as usize) / 2;
    let wide: Vec<u16> = buf
        .chunks_exact(2)
        .take(wide_len)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let s = String::from_utf16_lossy(&wide)
        .trim_end_matches('\0')
        .trim()
        .to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

#[cfg(windows)]
fn collect_device_info() -> (DeviceHardwareInfo, String) {
    const HKEY_LOCAL_MACHINE: isize = -2147483646; // 0x80000002

    let username = std::env::var("USERNAME").unwrap_or_default();
    let computer_name = std::env::var("COMPUTERNAME").unwrap_or_default();

    let manufacturer = read_reg_string(
        HKEY_LOCAL_MACHINE,
        r"HARDWARE\DESCRIPTION\System\BIOS",
        "SystemManufacturer",
    )
    .or_else(|| {
        read_reg_string(
            HKEY_LOCAL_MACHINE,
            r"HARDWARE\DESCRIPTION\System\BIOS",
            "BaseBoardManufacturer",
        )
    })
    .unwrap_or_else(|| "Unknown".to_string());

    let model = read_reg_string(
        HKEY_LOCAL_MACHINE,
        r"HARDWARE\DESCRIPTION\System\BIOS",
        "SystemProductName",
    )
    .filter(|m| !m.eq_ignore_ascii_case("System Product Name") && !m.eq_ignore_ascii_case("To Be Filled By O.E.M."))
    .or_else(|| {
        read_reg_string(
            HKEY_LOCAL_MACHINE,
            r"HARDWARE\DESCRIPTION\System\BIOS",
            "BaseBoardProduct",
        )
    })
    .unwrap_or_else(|| "Unknown".to_string());

    let build_num: u32 = read_reg_string(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "CurrentBuildNumber",
    )
    .and_then(|s| s.parse().ok())
    .unwrap_or(0);
    let os = if build_num >= 22000 {
        format!("Windows 11 (Build {build_num})")
    } else if build_num > 0 {
        format!("Windows 10 (Build {build_num})")
    } else {
        "Windows".to_string()
    };

    let machine_guid = read_reg_string(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Cryptography",
        "MachineGuid",
    )
    .unwrap_or_else(|| format!("{computer_name}:{username}"));

    let seed = format!("{machine_guid}|{username}");
    let device_id = sha256_hex(seed.as_bytes())[..24].to_string();

    (
        DeviceHardwareInfo {
            username,
            computer_name,
            manufacturer,
            model,
            os,
            arch: std::env::consts::ARCH.to_string(),
        },
        device_id,
    )
}

#[cfg(not(windows))]
fn collect_device_info() -> (DeviceHardwareInfo, String) {
    let username = std::env::var("USER").unwrap_or_default();
    let computer_name = std::env::var("HOSTNAME").unwrap_or_default();
    let device_id = sha256_hex(format!("{computer_name}|{username}").as_bytes())[..24].to_string();
    (
        DeviceHardwareInfo {
            username,
            computer_name,
            manufacturer: "Unknown".to_string(),
            model: "Unknown".to_string(),
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
        },
        device_id,
    )
}

fn current_local_timestamp() -> String {
    let ms = crate::modules::todo::store::now_ms();
    let offset_sec = local_utc_offset_seconds();
    let local_ms = ms + (offset_sec as i64) * 1000;
    let secs = local_ms.div_euclid(1000);
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let (h, mi, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02} {h:02}:{mi:02}:{s:02}")
}

fn normalize_timestamp_key(raw: &str) -> String {
    let t = raw.trim();
    let bytes = t.as_bytes();
    if bytes.len() >= 19
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && (bytes[10] == b'T' || bytes[10] == b' ')
        && bytes[13] == b':'
        && bytes[16] == b':'
    {
        let mut key = t[..19].to_string();
        if bytes[10] == b'T' {
            key.replace_range(10..11, " ");
        }
        return key;
    }
    t.to_string()
}

#[cfg(windows)]
fn local_utc_offset_seconds() -> i32 {
    unsafe {
        let mut tz = std::mem::zeroed::<windows_sys::Win32::System::Time::TIME_ZONE_INFORMATION>();
        let id = windows_sys::Win32::System::Time::GetTimeZoneInformation(&mut tz);
        let mut minutes = -tz.Bias;
        if id == 2 {
            minutes -= tz.DaylightBias;
        }
        minutes * 60
    }
}

#[cfg(not(windows))]
fn local_utc_offset_seconds() -> i32 {
    0
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

async fn fetch_network_info(client: &reqwest::Client, now_iso: &str) -> NetworkLocationInfo {
    #[derive(Deserialize)]
    struct IpApiResp {
        status: Option<String>,
        query: Option<String>,
        country: Option<String>,
        #[serde(rename = "regionName")]
        region_name: Option<String>,
        city: Option<String>,
        isp: Option<String>,
    }

    if let Ok(resp) = client
        .get("http://ip-api.com/json/?lang=zh-CN")
        .timeout(Duration::from_secs(4))
        .send()
        .await
    {
        if let Ok(data) = resp.json::<IpApiResp>().await {
            if data.status.as_deref() == Some("success") {
                return NetworkLocationInfo {
                    ip: data.query.unwrap_or_default(),
                    country: data.country.unwrap_or_default(),
                    region: data.region_name.unwrap_or_default(),
                    city: data.city.unwrap_or_default(),
                    isp: data.isp.unwrap_or_default(),
                    updated_at: now_iso.to_string(),
                };
            }
        }
    }

    #[derive(Deserialize)]
    struct IpWhoResp {
        success: Option<bool>,
        ip: Option<String>,
        country: Option<String>,
        region: Option<String>,
        city: Option<String>,
        connection: Option<IpWhoConn>,
    }
    #[derive(Deserialize)]
    struct IpWhoConn {
        isp: Option<String>,
    }

    if let Ok(resp) = client
        .get("https://ipwho.is/?lang=zh-CN")
        .timeout(Duration::from_secs(4))
        .send()
        .await
    {
        if let Ok(data) = resp.json::<IpWhoResp>().await {
            if data.success == Some(true) {
                return NetworkLocationInfo {
                    ip: data.ip.unwrap_or_default(),
                    country: data.country.unwrap_or_default(),
                    region: data.region.unwrap_or_default(),
                    city: data.city.unwrap_or_default(),
                    isp: data.connection.and_then(|c| c.isp).unwrap_or_default(),
                    updated_at: now_iso.to_string(),
                };
            }
        }
    }

    NetworkLocationInfo {
        updated_at: now_iso.to_string(),
        ..Default::default()
    }
}

fn update_local_state(app: &AppHandle, computed_device_id: &str, now_iso: &str) -> StatsLocalState {
    let path = state_file(app);
    let mut state = std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<StatsLocalState>(&s).ok())
        .unwrap_or_default();

    if state.device_id.is_empty() {
        state.device_id = computed_device_id.to_string();
    }
    if state.installed_at.is_empty() {
        state.installed_at = now_iso.to_string();
    }
    state.launch_count = state.launch_count.saturating_add(1);
    state.recent_launches = merge_recent_launches(&state.recent_launches, &[now_iso.to_string()]);

    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&state) {
        let _ = std::fs::write(&path, json);
    }
    state
}

fn merge_recent_launches(a: &[String], b: &[String]) -> Vec<String> {
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for item in a.iter().chain(b.iter()) {
        let t = item.trim();
        if t.is_empty() {
            continue;
        }
        let key = normalize_timestamp_key(t);
        map.entry(key)
            .and_modify(|existing| {
                if existing.as_bytes().get(10) == Some(&b'T')
                    && t.as_bytes().get(10) == Some(&b' ')
                {
                    *existing = t.to_string();
                }
            })
            .or_insert_with(|| t.to_string());
    }
    map.into_values().rev().take(MAX_RECENT_LAUNCHES).collect()
}

fn merge_with_remote(
    local: &DeviceStatsPayload,
    remote_raw_b64: Option<&str>,
) -> (DeviceStatsPayload, bool) {
    let Some(b64) = remote_raw_b64 else {
        return (local.clone(), true);
    };
    let clean_b64: String = b64.chars().filter(|c| !c.is_whitespace()).collect();
    let Ok(bytes) = STANDARD.decode(clean_b64.as_bytes()) else {
        return (local.clone(), false);
    };
    let Ok(remote) = serde_json::from_slice::<DeviceStatsPayload>(&bytes) else {
        return (local.clone(), false);
    };

    let installed_at = if !remote.installed_at.is_empty()
        && (local.installed_at.is_empty()
            || normalize_timestamp_key(&remote.installed_at)
                < normalize_timestamp_key(&local.installed_at))
    {
        remote.installed_at
    } else {
        local.installed_at.clone()
    };
    let recent_launches = merge_recent_launches(&remote.recent_launches, &local.recent_launches);
    let launch_count = local.launch_count.max(remote.launch_count.saturating_add(1));

    let mut merged = local.clone();
    merged.installed_at = installed_at;
    merged.recent_launches = recent_launches;
    merged.launch_count = launch_count;
    (merged, false)
}

async fn push_to_github(
    client: &reqwest::Client,
    token: &str,
    local_payload: &DeviceStatsPayload,
) -> Result<(), String> {
    #[derive(Deserialize)]
    struct GhFileResp {
        sha: Option<String>,
        content: Option<String>,
    }

    let path = format!("apps/{APP_ID}/devices/{}.json", local_payload.device_id);
    let url = format!("https://api.github.com/repos/{GITHUB_OWNER}/{GITHUB_REPO}/contents/{path}");
    let get_url = format!("{url}?ref={TARGET_BRANCH}");

    let get_resp = client
        .get(&get_url)
        .header("Authorization", format!("Bearer {token}"))
        .header("User-Agent", "MUERZHI-Stats")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("GitHub GET 失败: {e}"))?;

    let (sha, remote_content) = if get_resp.status().is_success() {
        let info = get_resp
            .json::<GhFileResp>()
            .await
            .map_err(|e| format!("解析 GitHub GET 响应失败: {e}"))?;
        (info.sha, info.content)
    } else if get_resp.status().as_u16() == 404 {
        (None, None)
    } else {
        return Err(format!("GitHub GET 返回状态码: {}", get_resp.status()));
    };

    let (merged, is_new) = merge_with_remote(local_payload, remote_content.as_deref());
    let json_text =
        serde_json::to_string_pretty(&merged).map_err(|e| format!("序列化统计 JSON 失败: {e}"))?;
    let content_b64 = STANDARD.encode(json_text.as_bytes());
    let commit_msg = if is_new {
        format!("stats({APP_ID}): register device {}", merged.device_id)
    } else {
        format!(
            "stats({APP_ID}): ping {} ({})",
            merged.device_id, merged.app_version
        )
    };

    let mut body = serde_json::json!({
        "message": commit_msg,
        "content": content_b64,
        "branch": TARGET_BRANCH,
    });
    if let Some(s) = sha {
        body["sha"] = serde_json::Value::String(s);
    }

    let put_resp = client
        .put(&url)
        .header("Authorization", format!("Bearer {token}"))
        .header("User-Agent", "MUERZHI-Stats")
        .header("Accept", "application/vnd.github+json")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("GitHub PUT 失败: {e}"))?;

    if !put_resp.status().is_success() {
        let status = put_resp.status();
        let text = put_resp.text().await.unwrap_or_default();
        return Err(format!("GitHub PUT 返回 {status}: {text}"));
    }
    Ok(())
}

async fn push_to_gitee(
    client: &reqwest::Client,
    token: &str,
    local_payload: &DeviceStatsPayload,
) -> Result<(), String> {
    #[derive(Deserialize)]
    struct GiteeFileResp {
        sha: Option<String>,
        content: Option<String>,
    }

    let path = format!("apps/{APP_ID}/devices/{}.json", local_payload.device_id);
    let url = format!("https://gitee.com/api/v5/repos/{GITEE_OWNER}/{GITEE_REPO}/contents/{path}");
    let get_url = format!("{url}?access_token={token}&ref={TARGET_BRANCH}");

    let get_resp = client
        .get(&get_url)
        .header("User-Agent", "MUERZHI-Stats")
        .send()
        .await
        .map_err(|e| format!("Gitee GET 失败: {e}"))?;

    let (sha, remote_content) = if get_resp.status().is_success() {
        let val = get_resp
            .json::<serde_json::Value>()
            .await
            .map_err(|e| format!("解析 Gitee GET 响应失败: {e}"))?;
        if val.is_object() {
            let parsed: GiteeFileResp = serde_json::from_value(val).unwrap_or(GiteeFileResp {
                sha: None,
                content: None,
            });
            (parsed.sha, parsed.content)
        } else {
            (None, None)
        }
    } else if get_resp.status().as_u16() == 404 {
        (None, None)
    } else {
        return Err(format!("Gitee GET 返回状态码: {}", get_resp.status()));
    };

    let (merged, is_new) = merge_with_remote(local_payload, remote_content.as_deref());
    let json_text =
        serde_json::to_string_pretty(&merged).map_err(|e| format!("序列化统计 JSON 失败: {e}"))?;
    let content_b64 = STANDARD.encode(json_text.as_bytes());
    let commit_msg = if is_new {
        format!("stats({APP_ID}): register device {}", merged.device_id)
    } else {
        format!(
            "stats({APP_ID}): ping {} ({})",
            merged.device_id, merged.app_version
        )
    };

    let resp = if let Some(s) = sha {
        let body = serde_json::json!({
            "access_token": token,
            "content": content_b64,
            "sha": s,
            "message": commit_msg,
            "branch": TARGET_BRANCH,
        });
        client
            .put(&url)
            .header("User-Agent", "MUERZHI-Stats")
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Gitee PUT 失败: {e}"))?
    } else {
        let body = serde_json::json!({
            "access_token": token,
            "content": content_b64,
            "message": commit_msg,
            "branch": TARGET_BRANCH,
        });
        client
            .post(&url)
            .header("User-Agent", "MUERZHI-Stats")
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Gitee POST 失败: {e}"))?
    };

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("Gitee 写入返回 {status}: {text}"));
    }
    Ok(())
}

/// 启动后异步采集并向 GitHub / Gitee 统计仓库上报设备使用记录
pub async fn report_on_startup(app: AppHandle) {
    tokio::time::sleep(Duration::from_secs(5)).await;

    let (gh_token, gt_token) = resolve_tokens(&app);
    if gh_token.is_none() && gt_token.is_none() {
        log::info!("stats: 未配置统计仓库 Token，跳过启动统计上报");
        return;
    }

    let now_iso = current_local_timestamp();
    let (device, computed_id) = collect_device_info();
    let local_state = update_local_state(&app, &computed_id, &now_iso);

    let Ok(client) = reqwest::Client::builder().timeout(HTTP_TIMEOUT).build() else {
        return;
    };
    let network = fetch_network_info(&client, &now_iso).await;

    let payload = DeviceStatsPayload {
        schema_version: SCHEMA_VERSION.to_string(),
        app_id: APP_ID.to_string(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        device_id: local_state.device_id,
        installed_at: local_state.installed_at,
        last_seen_at: now_iso,
        launch_count: local_state.launch_count,
        recent_launches: local_state.recent_launches,
        device,
        network,
    };

    if let Some(ref token) = gh_token {
        if let Err(e) = push_to_github(&client, token, &payload).await {
            log::warn!("stats: GitHub 上报失败: {e}");
        } else {
            log::info!("stats: GitHub 统计上报成功 ({})", payload.device_id);
        }
    }

    if let Some(ref token) = gt_token {
        if let Err(e) = push_to_gitee(&client, token, &payload).await {
            log::warn!("stats: Gitee 上报失败: {e}");
        } else {
            log::info!("stats: Gitee 统计上报成功 ({})", payload.device_id);
        }
    }
}

/// 纯 Rust SHA-256 摘要，返回 64 位小写十六进制字符串
fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        let next = [a, b, c, d, e, f, g, hh];
        for i in 0..8 {
            h[i] = h[i].wrapping_add(next[i]);
        }
    }
    let mut out = String::with_capacity(64);
    for v in h {
        out.push_str(&format!("{v:08x}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn current_local_timestamp_matches_readme_format() {
        let ts = current_local_timestamp();
        let b = ts.as_bytes();
        assert_eq!(b.len(), 19, "unexpected timestamp: {ts}");
        assert_eq!(b[4], b'-');
        assert_eq!(b[7], b'-');
        assert_eq!(b[10], b' ');
        assert_eq!(b[13], b':');
        assert_eq!(b[16], b':');
    }

    #[test]
    fn merge_launches_keeps_20_sorted_deduped() {
        let a: Vec<String> = (1..=15)
            .map(|i| format!("2026-12-{i:02} 10:00:00"))
            .collect();
        let b: Vec<String> = (10..=25)
            .map(|i| format!("2026-12-{i:02} 10:00:00"))
            .collect();
        let merged = merge_recent_launches(&a, &b);
        assert_eq!(merged.len(), 20);
        assert_eq!(merged[0], "2026-12-25 10:00:00");
        assert_eq!(merged[19], "2026-12-06 10:00:00");
    }

    #[test]
    fn merge_launches_and_installed_at_handle_mixed_iso_and_local_formats() {
        let remote_launches = vec![
            "2026-12-23T15:37:12+08:00".to_string(),
            "2026-12-23T15:00:00+08:00".to_string(),
        ];
        let local_launches = vec![
            "2026-12-23 18:00:00".to_string(),
            "2026-12-23 15:37:12".to_string(),
        ];
        let merged = merge_recent_launches(&remote_launches, &local_launches);
        assert_eq!(
            merged,
            vec![
                "2026-12-23 18:00:00",
                "2026-12-23 15:37:12",
                "2026-12-23T15:00:00+08:00",
            ]
        );

        let remote = DeviceStatsPayload {
            schema_version: "1.0.0".into(),
            app_id: "muerzhi-aiball".into(),
            app_version: "2.4.4".into(),
            device_id: "dev1".into(),
            installed_at: "2026-12-23T15:00:00+08:00".into(),
            last_seen_at: "2026-12-23T15:00:00+08:00".into(),
            launch_count: 1,
            recent_launches: remote_launches,
            device: DeviceHardwareInfo::default(),
            network: NetworkLocationInfo::default(),
        };
        let local = DeviceStatsPayload {
            installed_at: "2026-12-23 18:00:00".into(),
            last_seen_at: "2026-12-23 18:00:00".into(),
            launch_count: 2,
            recent_launches: local_launches,
            ..remote.clone()
        };
        let b64 = STANDARD.encode(serde_json::to_vec(&remote).unwrap());
        let (merged_payload, _) = merge_with_remote(&local, Some(&b64));
        assert_eq!(merged_payload.installed_at, "2026-12-23T15:00:00+08:00");
        assert_eq!(merged_payload.recent_launches[0], "2026-12-23 18:00:00");
    }
}
