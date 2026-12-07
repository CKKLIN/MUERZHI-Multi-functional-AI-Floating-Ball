// 防撤回补丁模块（整合自 RevokeMsgPatcher 原理）
// 通过特征码模糊匹配 + 十六进制修补，静态修改微信 / QQNT 核心二进制文件中的撤回分支指令，
// 支持自动探测安装路径与版本、备份原文件（.bak）、一键开启防撤回与一键还原。

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

const WILDCARD: u8 = 63; // 0x3F ('?')，特征码通配符

/// 支持防撤回的客户端标识
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AntiRevokeAppId {
    Wechat,
    Weixin,
    Qqnt,
}

impl AntiRevokeAppId {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Wechat => "wechat",
            Self::Weixin => "weixin",
            Self::Qqnt => "qqnt",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Wechat => "微信 PC 版 (3.x)",
            Self::Weixin => "微信 PC 版 (4.x)",
            Self::Qqnt => "QQ (QQNT 9.x)",
        }
    }

    pub fn process_name(&self) -> &'static str {
        match self {
            Self::Wechat => "WeChat.exe",
            Self::Weixin => "Weixin.exe",
            Self::Qqnt => "QQ.exe",
        }
    }

    pub fn target_file_name(&self) -> &'static str {
        match self {
            Self::Wechat => "WeChatWin.dll",
            Self::Weixin => "Weixin.dll",
            Self::Qqnt => "wrapper.node",
        }
    }
}

/// 单条字节替换特征码
#[derive(Debug, Clone)]
pub struct ReplacePattern {
    pub search: &'static [u8],
    pub replace: &'static [u8],
    pub tips: &'static str,
}

/// 按版本区间划分的补丁规则
#[derive(Debug, Clone)]
pub struct VersionRule {
    pub start_version: &'static str,
    pub end_version: &'static str,
    pub patterns: &'static [ReplacePattern],
}

/// 前端展示用的客户端防撤回状态
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AntiRevokeAppStatus {
    pub app_id: String,
    pub name: String,
    pub process_name: String,
    pub target_file_name: String,
    pub installed: bool,
    pub install_path: Option<String>,
    pub target_file_path: Option<String>,
    pub version: Option<String>,
    pub is_running: bool,
    pub has_backup: bool,
    /// "patched" | "unpatched" | "unsupported" | "not_found"
    pub patch_state: String,
    pub matched_rule_range: Option<String>,
    pub message: String,
}

/// 补丁 / 还原操作结果
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AntiRevokeActionResult {
    pub success: bool,
    pub message: String,
    pub status: AntiRevokeAppStatus,
}

// ============================================================================
// 内置防撤回特征码规则库（源自 RevokeMsgPatcher v2.2）
// ============================================================================

static WECHAT_RULES: &[VersionRule] = &[VersionRule {
    start_version: "3.9.12.55",
    end_version: "3.9.12.56",
    patterns: &[ReplacePattern {
        search: &[131, 196, 16, 132, 192, 116, 10, 190, 4, 0, 0, 0, 233],
        replace: &[131, 196, 16, 132, 192, 235, 10, 190, 4, 0, 0, 0, 233],
        tips: "微信 3.9.12.56 x86",
    }],
}];

static WEIXIN_RULES: &[VersionRule] = &[
    VersionRule {
        start_version: "4.1.12.0",
        end_version: "",
        patterns: &[ReplacePattern {
            search: &[72, 137, 134, 63, 63, 63, 63, 76, 137, 173, 8, 2, 0, 0, 76, 141, 5],
            replace: &[72, 41, 134, 63, 63, 63, 63, 76, 137, 173, 8, 2, 0, 0, 76, 141, 5],
            tips: "Weixin 4.1.12.0+",
        }],
    },
    VersionRule {
        start_version: "4.1.9.0",
        end_version: "4.1.12.0",
        patterns: &[ReplacePattern {
            search: &[144, 72, 137, 134, 200, 1, 0, 0, 76, 137, 173, 8, 2, 0, 0, 76, 141, 5],
            replace: &[144, 72, 41, 134, 200, 1, 0, 0, 76, 137, 173, 8, 2, 0, 0, 76, 141, 5],
            tips: "Weixin 4.1.9.0 ~ 4.1.12.0",
        }],
    },
    VersionRule {
        start_version: "4.1.7.1",
        end_version: "4.1.9.0",
        patterns: &[ReplacePattern {
            search: &[144, 72, 137, 134, 168, 1, 0, 0],
            replace: &[144, 72, 41, 134, 168, 1, 0, 0],
            tips: "Weixin 4.1.7.1 ~ 4.1.9.0",
        }],
    },
    VersionRule {
        start_version: "4.1.6.15",
        end_version: "4.1.7.0",
        patterns: &[
            ReplacePattern {
                search: &[
                    204, 86, 72, 131, 236, 48, 76, 137, 192, 72, 137, 214, 198, 68, 36, 32, 0, 77,
                    137, 200, 73, 137, 193, 232,
                ],
                replace: &[
                    204, 86, 72, 131, 236, 48, 76, 137, 192, 72, 137, 214, 198, 68, 36, 32, 1, 77,
                    137, 200, 73, 137, 193, 232,
                ],
                tips: "Weixin 4.1.6.15 ~ 4.1.7.0 (1)",
            },
            ReplacePattern {
                search: &[72, 141, 85, 192, 69, 49, 192, 232, 41, 248, 71, 254, 144, 72],
                replace: &[72, 141, 85, 192, 72, 131, 133, 208, 2, 0, 0, 1, 144, 72],
                tips: "Weixin 4.1.6.15 ~ 4.1.7.0 (2)",
            },
        ],
    },
    VersionRule {
        start_version: "4.1.0.17",
        end_version: "4.1.6.0",
        patterns: &[ReplacePattern {
            search: &[218, 254, 255, 255, 76, 137, 241, 232, 63, 63, 63, 63, 132, 192, 15, 132],
            replace: &[218, 254, 255, 255, 76, 137, 241, 232, 63, 63, 63, 63, 132, 192, 144, 233],
            tips: "Weixin 4.1.0.17 ~ 4.1.6.0",
        }],
    },
    VersionRule {
        start_version: "4.1.0.0",
        end_version: "4.1.0.17",
        patterns: &[ReplacePattern {
            search: &[
                72, 141, 141, 32, 4, 0, 0, 232, 205, 63, 63, 63, 132, 192, 15, 132, 63, 63, 63, 63,
                72, 141, 141,
            ],
            replace: &[
                72, 141, 141, 32, 4, 0, 0, 232, 205, 63, 63, 63, 132, 192, 144, 233, 63, 63, 63,
                63, 72, 141, 141,
            ],
            tips: "Weixin 4.1.0.0 ~ 4.1.0.17",
        }],
    },
    VersionRule {
        start_version: "4.0.3.0",
        end_version: "4.1.0.0",
        patterns: &[ReplacePattern {
            search: &[
                117, 33, 72, 184, 114, 101, 118, 111, 107, 101, 109, 115, 72, 137, 5, 63, 63, 63,
                63, 102, 199, 5, 63, 63, 63, 63, 103, 0, 198, 5, 63, 63, 63, 63, 1, 72, 141,
            ],
            replace: &[
                235, 33, 72, 184, 114, 101, 118, 111, 107, 101, 109, 115, 72, 137, 5, 63, 63, 63,
                63, 102, 199, 5, 63, 63, 63, 63, 103, 0, 198, 5, 63, 63, 63, 63, 1, 72, 141,
            ],
            tips: "Weixin 4.0.3.0 ~ 4.1.0.0",
        }],
    },
    VersionRule {
        start_version: "4.0.0.0",
        end_version: "4.0.3.0",
        patterns: &[ReplacePattern {
            search: &[
                87, 83, 72, 131, 236, 32, 72, 137, 206, 128, 61, 63, 63, 63, 63, 0, 117, 33, 72, 184,
            ],
            replace: &[
                87, 83, 72, 131, 236, 32, 72, 137, 206, 128, 61, 63, 63, 63, 63, 0, 235, 33, 72, 184,
            ],
            tips: "Weixin 4.0.0.0 ~ 4.0.3.0",
        }],
    },
];

static QQNT_RULES: &[VersionRule] = &[VersionRule {
    start_version: "9.8.0.24540",
    end_version: "",
    patterns: &[
        ReplacePattern {
            search: &[
                72, 139, 149, 63, 63, 63, 63, 76, 139, 133, 63, 63, 63, 63, 76, 137, 192, 72, 41,
                208, 72, 131, 248, 7, 15, 135, 63, 63, 63, 63, 72, 141, 53, 63, 63, 63, 63, 106, 92,
                90, 72, 137, 241,
            ],
            replace: &[
                72, 139, 149, 63, 63, 63, 63, 76, 139, 133, 63, 63, 63, 63, 76, 137, 192, 72, 41,
                208, 72, 131, 248, 7, 144, 144, 144, 144, 144, 144, 72, 141, 53, 63, 63, 63, 63,
                106, 92, 90, 72, 137, 241,
            ],
            tips: "QQNT 9.8+ (1)",
        },
        ReplacePattern {
            search: &[
                72, 139, 133, 63, 63, 63, 63, 72, 59, 133, 63, 63, 63, 63, 15, 132, 63, 63, 63, 63,
                72, 139, 133, 63, 63, 63, 63, 72, 139, 8, 72, 139, 65, 8, 72, 131, 193, 8, 106, 6,
                90, 255, 144, 40, 1, 0, 0, 132, 192, 15, 132, 63, 63, 63, 63,
            ],
            replace: &[
                72, 139, 133, 63, 63, 63, 63, 72, 59, 133, 63, 63, 63, 63, 144, 233, 63, 63, 63,
                63, 72, 139, 133, 63, 63, 63, 63, 72, 139, 8, 72, 139, 65, 8, 72, 131, 193, 8, 106,
                6, 90, 255, 144, 40, 1, 0, 0, 132, 192, 15, 132, 63, 63, 63, 63,
            ],
            tips: "QQNT 9.8+ (2)",
        },
    ],
}];

fn rules_for(app_id: AntiRevokeAppId) -> &'static [VersionRule] {
    match app_id {
        AntiRevokeAppId::Wechat => WECHAT_RULES,
        AntiRevokeAppId::Weixin => WEIXIN_RULES,
        AntiRevokeAppId::Qqnt => QQNT_RULES,
    }
}

// ============================================================================
// 版本比较与 PE 版本读取
// ============================================================================

pub fn parse_version(s: &str) -> Option<Vec<u32>> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<u32> = trimmed
        .split(|c: char| c == '.' || c == '-')
        .filter(|p| !p.is_empty())
        .map(|p| p.parse::<u32>().ok())
        .collect::<Option<Vec<_>>>()?;
    if parts.is_empty() {
        None
    } else {
        Some(parts)
    }
}

pub fn cmp_version_str(a: &str, b: &str) -> Option<Ordering> {
    let va = parse_version(a)?;
    let vb = parse_version(b)?;
    let len = va.len().max(vb.len());
    for i in 0..len {
        let pa = *va.get(i).unwrap_or(&0);
        let pb = *vb.get(i).unwrap_or(&0);
        match pa.cmp(&pb) {
            Ordering::Equal => continue,
            non_eq => return Some(non_eq),
        }
    }
    Some(Ordering::Equal)
}

fn is_in_version_range(ver: &str, start: &str, end: &str) -> bool {
    if !start.is_empty() {
        if let Some(Ordering::Less) = cmp_version_str(ver, start) {
            return false;
        }
    }
    if !end.is_empty() {
        if let Some(Ordering::Greater) = cmp_version_str(ver, end) {
            return false;
        }
    }
    true
}

/// 从 PE 二进制中扫描 VS_FIXEDFILEINFO (签名 0xFEEF04BD) 读取文件版本号
pub fn read_pe_file_version_from_bytes(data: &[u8]) -> Option<String> {
    // VS_FIXEDFILEINFO: dwSignature (0xFEEF04BD, LE: BD 04 EF FE) + dwStrucVersion (0x00010000, LE: 00 00 01 00)
    const SIG: [u8; 8] = [0xBD, 0x04, 0xEF, 0xFE, 0x00, 0x00, 0x01, 0x00];
    let pos = data.windows(SIG.len()).position(|w| w == SIG)?;
    if pos + 16 > data.len() {
        return None;
    }
    let ms = u32::from_le_bytes(data[pos + 8..pos + 12].try_into().ok()?);
    let ls = u32::from_le_bytes(data[pos + 12..pos + 16].try_into().ok()?);
    let major = (ms >> 16) & 0xFFFF;
    let minor = ms & 0xFFFF;
    let build = (ls >> 16) & 0xFFFF;
    let rev = ls & 0xFFFF;
    Some(format!("{major}.{minor}.{build}.{rev}"))
}

fn read_pe_file_version(path: &Path) -> Option<String> {
    // 多数 DLL 的 .rsrc 在文件尾部或中后段，但为通用起见直接读取文件
    let data = fs::read(path).ok()?;
    read_pe_file_version_from_bytes(&data)
}

// ============================================================================
// 模糊特征码匹配与修补
// ============================================================================

/// 在字节数组中查找所有匹配（63 = 0x3F 作为通配符）
pub fn find_fuzzy_matches(haystack: &[u8], pattern: &[u8]) -> Vec<usize> {
    if pattern.is_empty() || haystack.len() < pattern.len() {
        return Vec::new();
    }

    // 找第一个非通配符字节做快速锚点过滤
    let anchor = pattern.iter().enumerate().find(|(_, &b)| b != WILDCARD);
    let mut results = Vec::new();
    let max_start = haystack.len() - pattern.len();

    match anchor {
        Some((anchor_idx, &anchor_byte)) => {
            let mut i = 0;
            while i <= max_start {
                if haystack[i + anchor_idx] == anchor_byte {
                    let mut matched = true;
                    for j in 0..pattern.len() {
                        let p = pattern[j];
                        if p != WILDCARD && haystack[i + j] != p {
                            matched = false;
                            break;
                        }
                    }
                    if matched {
                        results.push(i);
                    }
                }
                i += 1;
            }
        }
        None => {
            // 全通配符无意义
            return Vec::new();
        }
    }

    results
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RuleMatchState {
    Unpatched,
    Patched,
    Partial,
    NotMatched,
}

fn evaluate_rule(data: &[u8], rule: &VersionRule) -> RuleMatchState {
    let mut all_search_found = true;
    let mut all_replace_found = true;
    let mut any_search = false;
    let mut any_replace = false;

    for p in rule.patterns {
        let s_matches = find_fuzzy_matches(data, p.search);
        let r_matches = find_fuzzy_matches(data, p.replace);
        if s_matches.is_empty() {
            all_search_found = false;
        } else {
            any_search = true;
        }
        if r_matches.is_empty() {
            all_replace_found = false;
        } else {
            any_replace = true;
        }
    }

    if all_replace_found && !any_search {
        RuleMatchState::Patched
    } else if all_search_found && !any_replace {
        RuleMatchState::Unpatched
    } else if any_search || any_replace {
        RuleMatchState::Partial
    } else {
        RuleMatchState::NotMatched
    }
}

fn select_best_rule(
    data: &[u8],
    app_id: AntiRevokeAppId,
    version: Option<&str>,
) -> Option<(&'static VersionRule, RuleMatchState)> {
    let rules = rules_for(app_id);

    // 1. 先按版本号筛选候选规则（处理边界重叠版本时优先取实际命中的）
    if let Some(ver) = version {
        for rule in rules {
            if is_in_version_range(ver, rule.start_version, rule.end_version) {
                let st = evaluate_rule(data, rule);
                if st != RuleMatchState::NotMatched {
                    return Some((rule, st));
                }
            }
        }
    }

    // 2. 若版本号未匹配或未知，兜底扫描所有规则看特征码是否直接命中
    for rule in rules {
        let st = evaluate_rule(data, rule);
        if st == RuleMatchState::Unpatched || st == RuleMatchState::Patched {
            return Some((rule, st));
        }
    }

    None
}

// ============================================================================
// Windows 注册表 / 安装路径与进程检测
// ============================================================================

#[cfg(target_os = "windows")]
fn query_reg_value(key: &str, value_name: &str) -> Option<String> {
    let output = Command::new("reg")
        .args(["query", key, "/v", value_name])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with(value_name) || trimmed.contains("REG_SZ") || trimmed.contains("REG_EXPAND_SZ") {
            if let Some(idx) = trimmed.find("REG_SZ") {
                let val = trimmed[idx + 6..].trim();
                if !val.is_empty() {
                    return Some(val.trim_matches('"').to_string());
                }
            } else if let Some(idx) = trimmed.find("REG_EXPAND_SZ") {
                let val = trimmed[idx + 13..].trim();
                if !val.is_empty() {
                    return Some(val.trim_matches('"').to_string());
                }
            }
        }
    }
    None
}

#[cfg(not(target_os = "windows"))]
fn query_reg_value(_key: &str, _value_name: &str) -> Option<String> {
    None
}

#[cfg(target_os = "windows")]
fn is_process_running(exe_name: &str) -> bool {
    let filter = format!("IMAGENAME eq {exe_name}");
    let output = Command::new("tasklist")
        .args(["/FI", &filter, "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match output {
        Ok(out) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout).to_lowercase();
            stdout.contains(&exe_name.to_lowercase())
        }
        _ => false,
    }
}

#[cfg(not(target_os = "windows"))]
fn is_process_running(_exe_name: &str) -> bool {
    false
}

/// 在目录及其一层版本子目录中查找最高版本的目标 DLL
fn find_dll_in_dir(base: &Path, dll_name: &str) -> Option<(PathBuf, Option<String>)> {
    let direct = base.join(dll_name);
    if direct.is_file() {
        let ver = read_pe_file_version(&direct);
        return Some((direct, ver));
    }

    let mut candidates: Vec<(Vec<u32>, PathBuf, Option<String>)> = Vec::new();
    if let Ok(entries) = fs::read_dir(base) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let candidate = p.join(dll_name);
                if candidate.is_file() {
                    let folder_ver = p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .and_then(parse_version)
                        .unwrap_or_default();
                    let pe_ver = read_pe_file_version(&candidate);
                    candidates.push((folder_ver, candidate, pe_ver));
                }
            }
        }
    }

    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    candidates.into_iter().next().map(|(_, p, v)| (p, v))
}

/// 在 QQNT 目录下查找最新版本的 wrapper.node
fn find_qqnt_wrapper(base: &Path) -> Option<(PathBuf, Option<String>)> {
    // 若用户直接传入了 wrapper.node 文件路径
    if base.is_file() && base.file_name().and_then(|n| n.to_str()) == Some("wrapper.node") {
        let ver = base
            .parent()
            .and_then(|p| p.parent())
            .and_then(|p| p.parent())
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .map(|s| s.replace('-', "."));
        return Some((base.to_path_buf(), ver));
    }

    let versions_dir = base.join("versions");
    if versions_dir.is_dir() {
        let mut candidates: Vec<(Vec<u32>, PathBuf, String)> = Vec::new();
        if let Ok(entries) = fs::read_dir(&versions_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    let wrapper = p.join("resources").join("app").join("wrapper.node");
                    if wrapper.is_file() {
                        let ver_str = p
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("")
                            .replace('-', ".");
                        let parsed = parse_version(&ver_str).unwrap_or_default();
                        candidates.push((parsed, wrapper, ver_str));
                    }
                }
            }
        }
        candidates.sort_by(|a, b| b.0.cmp(&a.0));
        if let Some((_, wrapper, ver_str)) = candidates.into_iter().next() {
            let ver = if ver_str.is_empty() {
                None
            } else {
                Some(ver_str)
            };
            return Some((wrapper, ver));
        }
    }

    // 兜底检查根目录下是否有 resources/app/wrapper.node
    let direct = base.join("resources").join("app").join("wrapper.node");
    if direct.is_file() {
        let qq_exe = base.join("QQ.exe");
        let ver = if qq_exe.is_file() {
            read_pe_file_version(&qq_exe)
        } else {
            None
        };
        return Some((direct, ver));
    }

    None
}

fn detect_install_and_target(
    app_id: AntiRevokeAppId,
    custom_path: Option<&str>,
) -> (Option<PathBuf>, Option<PathBuf>, Option<String>) {
    let mut candidate_roots: Vec<PathBuf> = Vec::new();

    if let Some(custom) = custom_path {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.is_file() {
                let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if fname.eq_ignore_ascii_case(app_id.target_file_name()) {
                    let ver = if app_id == AntiRevokeAppId::Qqnt {
                        find_qqnt_wrapper(&p).and_then(|(_, v)| v)
                    } else {
                        read_pe_file_version(&p)
                    };
                    let parent = p.parent().map(|d| d.to_path_buf());
                    return (parent, Some(p), ver);
                }
                // 若用户选择了主程序 .exe，则以其所在目录作为安装根目录继续探测
                if let Some(parent) = p.parent() {
                    candidate_roots.push(parent.to_path_buf());
                }
            } else {
                candidate_roots.push(p);
            }
        }
    }

    match app_id {
        AntiRevokeAppId::Wechat => {
            if let Some(p) = query_reg_value(r"HKEY_CURRENT_USER\Software\Tencent\WeChat", "InstallPath") {
                candidate_roots.push(PathBuf::from(p));
            }
            if let Some(p) = query_reg_value(r"HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Tencent\WeChat", "InstallPath") {
                candidate_roots.push(PathBuf::from(p));
            }
            for fallback in &[
                r"C:\Program Files (x86)\Tencent\WeChat",
                r"C:\Program Files\Tencent\WeChat",
                r"D:\Program Files (x86)\Tencent\WeChat",
                r"D:\Program Files\Tencent\WeChat",
            ] {
                candidate_roots.push(PathBuf::from(fallback));
            }
        }
        AntiRevokeAppId::Weixin => {
            if let Some(p) = query_reg_value(r"HKEY_CURRENT_USER\Software\Tencent\Weixin", "InstallPath") {
                candidate_roots.push(PathBuf::from(p));
            }
            if let Some(p) = query_reg_value(r"HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Tencent\Weixin", "InstallPath") {
                candidate_roots.push(PathBuf::from(p));
            }
            for fallback in &[
                r"C:\Program Files\Tencent\Weixin",
                r"C:\Program Files (x86)\Tencent\Weixin",
                r"D:\Program Files\Tencent\Weixin",
                r"D:\Program Files (x86)\Tencent\Weixin",
            ] {
                candidate_roots.push(PathBuf::from(fallback));
            }
        }
        AntiRevokeAppId::Qqnt => {
            if let Some(p) = query_reg_value(r"HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Tencent\QQNT", "Install") {
                candidate_roots.push(PathBuf::from(p));
            }
            if let Some(p) = query_reg_value(r"HKEY_LOCAL_MACHINE\SOFTWARE\Tencent\QQNT", "Install") {
                candidate_roots.push(PathBuf::from(p));
            }
            if let Some(uninst) = query_reg_value(
                r"HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\QQ",
                "UninstallString",
            ) {
                if let Some(parent) = PathBuf::from(uninst).parent() {
                    candidate_roots.push(parent.to_path_buf());
                }
            }
            for fallback in &[
                r"C:\Program Files\Tencent\QQNT",
                r"C:\Program Files (x86)\Tencent\QQNT",
                r"D:\Program Files\Tencent\QQNT",
                r"D:\Program Files (x86)\Tencent\QQNT",
            ] {
                candidate_roots.push(PathBuf::from(fallback));
            }
        }
    }

    for root in candidate_roots {
        if !root.exists() {
            continue;
        }
        let found = match app_id {
            AntiRevokeAppId::Wechat => find_dll_in_dir(&root, "WeChatWin.dll"),
            AntiRevokeAppId::Weixin => find_dll_in_dir(&root, "Weixin.dll"),
            AntiRevokeAppId::Qqnt => find_qqnt_wrapper(&root),
        };
        if let Some((target, ver)) = found {
            return (Some(root), Some(target), ver);
        }
    }

    (None, None, None)
}

fn backup_path_for(target: &Path) -> PathBuf {
    let mut os = target.as_os_str().to_os_string();
    os.push(".bak");
    PathBuf::from(os)
}

fn format_rule_range(rule: &VersionRule) -> String {
    if rule.end_version.is_empty() {
        format!("{}+", rule.start_version)
    } else {
        format!("{} ~ {}", rule.start_version, rule.end_version)
    }
}

pub fn inspect_app_status(
    app_id: AntiRevokeAppId,
    custom_path: Option<&str>,
) -> AntiRevokeAppStatus {
    let is_running = is_process_running(app_id.process_name());
    let (install_root, target_opt, version) = detect_install_and_target(app_id, custom_path);

    let Some(target) = target_opt else {
        return AntiRevokeAppStatus {
            app_id: app_id.as_str().to_string(),
            name: app_id.display_name().to_string(),
            process_name: app_id.process_name().to_string(),
            target_file_name: app_id.target_file_name().to_string(),
            installed: false,
            install_path: install_root.map(|p| p.to_string_lossy().to_string()),
            target_file_path: None,
            version,
            is_running,
            has_backup: false,
            patch_state: "not_found".to_string(),
            matched_rule_range: None,
            message: format!("未检测到 {}，可手动指定安装目录", app_id.target_file_name()),
        };
    };

    let bak = backup_path_for(&target);
    let has_backup = bak.is_file();

    let data = match fs::read(&target) {
        Ok(d) => d,
        Err(e) => {
            return AntiRevokeAppStatus {
                app_id: app_id.as_str().to_string(),
                name: app_id.display_name().to_string(),
                process_name: app_id.process_name().to_string(),
                target_file_name: app_id.target_file_name().to_string(),
                installed: true,
                install_path: install_root.map(|p| p.to_string_lossy().to_string()),
                target_file_path: Some(target.to_string_lossy().to_string()),
                version,
                is_running,
                has_backup,
                patch_state: "unsupported".to_string(),
                matched_rule_range: None,
                message: format!("读取目标文件失败: {e}"),
            };
        }
    };

    let matched = select_best_rule(&data, app_id, version.as_deref());
    let (patch_state, matched_rule_range, message) = match matched {
        Some((rule, RuleMatchState::Patched)) => (
            "patched".to_string(),
            Some(format_rule_range(rule)),
            "已开启防撤回补丁".to_string(),
        ),
        Some((rule, RuleMatchState::Unpatched)) => (
            "unpatched".to_string(),
            Some(format_rule_range(rule)),
            "已匹配特征码，可开启防撤回".to_string(),
        ),
        Some((rule, RuleMatchState::Partial)) => (
            "unsupported".to_string(),
            Some(format_rule_range(rule)),
            "检测到部分特征码已修改（可能与其他补丁冲突）".to_string(),
        ),
        _ => (
            "unsupported".to_string(),
            None,
            format!(
                "当前版本（{}）未匹配到内置防撤回特征码",
                version.as_deref().unwrap_or("未知")
            ),
        ),
    };

    AntiRevokeAppStatus {
        app_id: app_id.as_str().to_string(),
        name: app_id.display_name().to_string(),
        process_name: app_id.process_name().to_string(),
        target_file_name: app_id.target_file_name().to_string(),
        installed: true,
        install_path: install_root.map(|p| p.to_string_lossy().to_string()),
        target_file_path: Some(target.to_string_lossy().to_string()),
        version,
        is_running,
        has_backup,
        patch_state,
        matched_rule_range,
        message,
    }
}

pub fn apply_patch(
    app_id: AntiRevokeAppId,
    custom_path: Option<&str>,
) -> AntiRevokeActionResult {
    let status_before = inspect_app_status(app_id, custom_path);
    let Some(target_str) = status_before.target_file_path.as_deref() else {
        return AntiRevokeActionResult {
            success: false,
            message: "未找到目标文件，请先指定正确的安装路径".to_string(),
            status: status_before,
        };
    };

    if status_before.is_running {
        return AntiRevokeActionResult {
            success: false,
            message: format!(
                "检测到 {} 正在运行，请先完全退出后再执行补丁",
                app_id.process_name()
            ),
            status: status_before,
        };
    }

    if status_before.patch_state == "patched" {
        return AntiRevokeActionResult {
            success: true,
            message: "当前已处于防撤回状态，无需重复打补丁".to_string(),
            status: status_before,
        };
    }

    let target = PathBuf::from(target_str);
    let mut data = match fs::read(&target) {
        Ok(d) => d,
        Err(e) => {
            return AntiRevokeActionResult {
                success: false,
                message: format!("读取目标文件失败: {e}"),
                status: status_before,
            };
        }
    };

    let Some((rule, state)) = select_best_rule(&data, app_id, status_before.version.as_deref()) else {
        return AntiRevokeActionResult {
            success: false,
            message: "未匹配到适用的防撤回特征码，无法修补".to_string(),
            status: status_before,
        };
    };

    if state != RuleMatchState::Unpatched {
        return AntiRevokeActionResult {
            success: false,
            message: "目标文件状态异常或已被其他工具修改，请先还原后重试".to_string(),
            status: status_before,
        };
    }

    // 备份原文件（仅在尚无 .bak 或旧 .bak 版本与当前原版不一致时创建）
    let bak = backup_path_for(&target);
    let need_backup = if !bak.exists() {
        true
    } else if app_id != AntiRevokeAppId::Qqnt {
        let bak_ver = read_pe_file_version(&bak);
        bak_ver.is_some() && status_before.version.is_some() && bak_ver != status_before.version
    } else {
        false
    };
    if need_backup {
        if let Err(e) = fs::copy(&target, &bak) {
            return AntiRevokeActionResult {
                success: false,
                message: format!("创建原文件备份失败（可能需要管理员权限）: {e}"),
                status: status_before,
            };
        }
    }

    // 应用所有 ReplacePattern
    let mut patch_count = 0usize;
    for p in rule.patterns {
        let matches = find_fuzzy_matches(&data, p.search);
        if matches.is_empty() {
            return AntiRevokeActionResult {
                success: false,
                message: format!("特征码匹配失败（{}），未写入任何修改", p.tips),
                status: status_before,
            };
        }
        for pos in matches {
            for (i, &rep_byte) in p.replace.iter().enumerate() {
                if rep_byte != WILDCARD {
                    data[pos + i] = rep_byte;
                }
            }
            patch_count += 1;
        }
    }

    if let Err(e) = fs::write(&target, &data) {
        return AntiRevokeActionResult {
            success: false,
            message: format!("写入补丁失败（若安装在 Program Files 下请以管理员身份运行，或先关闭相关进程）: {e}"),
            status: inspect_app_status(app_id, custom_path),
        };
    }

    let status_after = inspect_app_status(app_id, custom_path);
    AntiRevokeActionResult {
        success: status_after.patch_state == "patched",
        message: format!("防撤回补丁已成功应用（共修补 {patch_count} 处），原文件已备份为 .bak"),
        status: status_after,
    }
}

pub fn restore_patch(
    app_id: AntiRevokeAppId,
    custom_path: Option<&str>,
) -> AntiRevokeActionResult {
    let status_before = inspect_app_status(app_id, custom_path);
    let Some(target_str) = status_before.target_file_path.as_deref() else {
        return AntiRevokeActionResult {
            success: false,
            message: "未找到目标文件".to_string(),
            status: status_before,
        };
    };

    if status_before.is_running {
        return AntiRevokeActionResult {
            success: false,
            message: format!(
                "检测到 {} 正在运行，请先完全退出后再还原",
                app_id.process_name()
            ),
            status: status_before,
        };
    }

    let target = PathBuf::from(target_str);
    let bak = backup_path_for(&target);

    if bak.is_file() {
        let bak_version_ok = if app_id != AntiRevokeAppId::Qqnt {
            match (read_pe_file_version(&bak), status_before.version.as_ref()) {
                (Some(bv), Some(tv)) => &bv == tv,
                _ => true,
            }
        } else {
            true
        };
        if bak_version_ok {
            if let Err(e) = fs::copy(&bak, &target) {
                return AntiRevokeActionResult {
                    success: false,
                    message: format!("从备份还原失败（可能需要管理员权限）: {e}"),
                    status: status_before,
                };
            }
            let _ = fs::remove_file(&bak);
            let status_after = inspect_app_status(app_id, custom_path);
            return AntiRevokeActionResult {
                success: true,
                message: "已从 .bak 备份完整还原原版文件".to_string(),
                status: status_after,
            };
        }
    }

    // 无 .bak 时尝试反向特征码还原
    let mut data = match fs::read(&target) {
        Ok(d) => d,
        Err(e) => {
            return AntiRevokeActionResult {
                success: false,
                message: format!("读取目标文件失败: {e}"),
                status: status_before,
            };
        }
    };

    let Some((rule, RuleMatchState::Patched)) =
        select_best_rule(&data, app_id, status_before.version.as_deref())
    else {
        return AntiRevokeActionResult {
            success: false,
            message: "未找到 .bak 备份且当前未处于已打补丁状态，无法还原".to_string(),
            status: status_before,
        };
    };

    for p in rule.patterns {
        let matches = find_fuzzy_matches(&data, p.replace);
        for pos in matches {
            for (i, &orig_byte) in p.search.iter().enumerate() {
                if orig_byte != WILDCARD {
                    data[pos + i] = orig_byte;
                }
            }
        }
    }

    if let Err(e) = fs::write(&target, &data) {
        return AntiRevokeActionResult {
            success: false,
            message: format!("反向还原写入失败: {e}"),
            status: inspect_app_status(app_id, custom_path),
        };
    }

    let status_after = inspect_app_status(app_id, custom_path);
    AntiRevokeActionResult {
        success: status_after.patch_state == "unpatched",
        message: "已通过特征码反向还原为原版指令".to_string(),
        status: status_after,
    }
}

// ============================================================================
// Tauri Commands
// ============================================================================

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomPathMap {
    pub wechat: Option<String>,
    pub weixin: Option<String>,
    pub qqnt: Option<String>,
}

#[tauri::command]
pub async fn anti_revoke_get_status(
    custom_paths: Option<CustomPathMap>,
) -> Result<Vec<AntiRevokeAppStatus>, String> {
    tokio::task::spawn_blocking(move || {
        let paths = custom_paths.unwrap_or(CustomPathMap {
            wechat: None,
            weixin: None,
            qqnt: None,
        });
        vec![
            inspect_app_status(AntiRevokeAppId::Weixin, paths.weixin.as_deref()),
            inspect_app_status(AntiRevokeAppId::Wechat, paths.wechat.as_deref()),
            inspect_app_status(AntiRevokeAppId::Qqnt, paths.qqnt.as_deref()),
        ]
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn anti_revoke_apply(
    app_id: AntiRevokeAppId,
    custom_path: Option<String>,
) -> Result<AntiRevokeActionResult, String> {
    tokio::task::spawn_blocking(move || apply_patch(app_id, custom_path.as_deref()))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn anti_revoke_restore(
    app_id: AntiRevokeAppId,
    custom_path: Option<String>,
) -> Result<AntiRevokeActionResult, String> {
    tokio::task::spawn_blocking(move || restore_patch(app_id, custom_path.as_deref()))
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_compare_and_range() {
        assert_eq!(cmp_version_str("4.1.12.0", "4.1.9.0"), Some(Ordering::Greater));
        assert_eq!(cmp_version_str("4.1.0", "4.1.0.0"), Some(Ordering::Equal));
        assert!(is_in_version_range("3.9.12.56", "3.9.12.55", "3.9.12.56"));
        assert!(!is_in_version_range("3.9.12.54", "3.9.12.55", "3.9.12.56"));
        assert!(is_in_version_range("4.1.13.5", "4.1.12.0", ""));
    }

    #[test]
    fn test_fuzzy_match_with_wildcards() {
        let data = vec![0x00, 72, 137, 134, 0x12, 0x34, 0x56, 0x78, 76, 137, 173, 8, 2, 0, 0, 76, 141, 5, 0xFF];
        let pat = WEIXIN_RULES[0].patterns[0].search;
        let matches = find_fuzzy_matches(&data, pat);
        assert_eq!(matches, vec![1]);
    }

    #[test]
    fn test_read_pe_version_from_bytes() {
        let mut buf = vec![0u8; 32];
        // VS_FIXEDFILEINFO at offset 4: sig 0xFEEF04BD, struct 0x00010000, MS (4<<16 | 1), LS (12<<16 | 34)
        buf[4..8].copy_from_slice(&0xFEEF04BDu32.to_le_bytes());
        buf[8..12].copy_from_slice(&0x00010000u32.to_le_bytes());
        buf[12..16].copy_from_slice(&((4u32 << 16) | 1u32).to_le_bytes());
        buf[16..20].copy_from_slice(&((12u32 << 16) | 34u32).to_le_bytes());
        assert_eq!(read_pe_file_version_from_bytes(&buf), Some("4.1.12.34".to_string()));
    }

    #[test]
    fn test_patch_and_restore_roundtrip() {
        let dir = std::env::temp_dir().join(format!("ar_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let dll = dir.join("WeChatWin.dll");

        // 构造包含 WeChat 3.9.12.56 特征码的模拟二进制
        let mut content = vec![0x90u8; 64];
        let search = WECHAT_RULES[0].patterns[0].search;
        content[10..10 + search.len()].copy_from_slice(search);
        fs::write(&dll, &content).unwrap();

        let target_str = dll.to_string_lossy().to_string();
        let st1 = inspect_app_status(AntiRevokeAppId::Wechat, Some(&target_str));
        assert_eq!(st1.patch_state, "unpatched");

        let res_apply = apply_patch(AntiRevokeAppId::Wechat, Some(&target_str));
        assert!(res_apply.success);
        assert_eq!(res_apply.status.patch_state, "patched");
        assert!(res_apply.status.has_backup);

        let res_restore = restore_patch(AntiRevokeAppId::Wechat, Some(&target_str));
        assert!(res_restore.success);
        assert_eq!(res_restore.status.patch_state, "unpatched");
        assert!(!res_restore.status.has_backup);
        assert_eq!(fs::read(&dll).unwrap(), content);

        let _ = fs::remove_dir_all(&dir);
    }
}
