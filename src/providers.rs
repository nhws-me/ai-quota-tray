//! Quota provider fetchers and data models for ai-quota-tray.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use chrono::{DateTime, Local, TimeZone, Utc};
use serde_json::Value;

use crate::theme::{log_error, SUBPROCESS_TIMEOUT_SECONDS};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
use crate::theme::CREATE_NO_WINDOW;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuotaItem {
    pub label: String,
    pub pct: Option<i32>,
    pub detail: String,
    pub reset_time: Option<String>,
    pub status_text: String,
}

impl QuotaItem {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            pct: None,
            detail: String::new(),
            reset_time: None,
            status_text: "N/A".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderQuota {
    pub name: String,
    pub items: Vec<QuotaItem>,
    pub note: String,
    pub available: bool,
}

impl ProviderQuota {
    pub fn unavailable(name: impl Into<String>, note: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            items: Vec::new(),
            note: note.into(),
            available: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct UsageSnapshot {
    pub agy_5h: QuotaItem,
    pub agy_wk: QuotaItem,
    pub providers: Vec<ProviderQuota>,
    pub updated_at: Option<DateTime<Local>>,
    pub agy_error: Option<String>,
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

pub fn find_exe(name: &str, extra_paths: &[PathBuf]) -> Option<PathBuf> {
    for path in extra_paths {
        if path.is_file() {
            return Some(path.clone());
        }
    }
    let path_var = std::env::var_os("PATH")?;
    let exts: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat", ""]
    } else {
        &[""]
    };
    for dir in std::env::split_paths(&path_var) {
        for ext in exts {
            let candidate = dir.join(format!("{name}{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn find_agy_exe() -> Option<PathBuf> {
    let mut extras = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        extras.push(PathBuf::from(local).join("agy").join("bin").join("agy.exe"));
    }
    if let Some(home) = home_dir() {
        extras.push(home.join(".gemini").join("bin").join("agy.exe"));
    }
    find_exe("agy", &extras)
}

pub fn find_gh_exe() -> Option<PathBuf> {
    let extras = [PathBuf::from(r"C:\Program Files\GitHub CLI\gh.exe")];
    find_exe("gh", &extras)
}

pub fn format_reset_time(iso_str: Option<&str>, compact: bool) -> String {
    let raw = match iso_str {
        Some(s) if !s.trim().is_empty() => s.trim(),
        _ => return "ไม่ระบุ".to_string(),
    };
    let parsed = match DateTime::parse_from_rfc3339(raw) {
        Ok(dt) => dt,
        Err(_) => return raw.to_string(),
    };
    let local_dt = parsed.with_timezone(&Local);
    let now = Local::now();
    let total_sec = (local_dt - now).num_seconds();
    let time_str = if local_dt.date_naive() != now.date_naive() {
        local_dt.format("%d/%m %H:%M").to_string()
    } else {
        local_dt.format("%H:%M").to_string()
    };
    if compact {
        return time_str;
    }
    if total_sec <= 0 {
        return format!("{time_str} (กำลังรีเซ็ต)");
    }
    let days = total_sec / 86_400;
    let hours = (total_sec % 86_400) / 3_600;
    let minutes = (total_sec % 3_600) / 60;
    if days > 0 {
        format!("{time_str} (อีก {days}d {hours}h)")
    } else if hours > 0 {
        format!("{time_str} (อีก {hours}h {minutes}m)")
    } else {
        format!("{time_str} (อีก {minutes}m)")
    }
}

/// Compact relative reset duration for single-row popup table (e.g. "2h15m", "3d4h", "45m").
pub fn format_reset_short(iso_str: Option<&str>) -> String {
    let raw = match iso_str {
        Some(s) if !s.trim().is_empty() => s.trim(),
        _ => return String::new(),
    };
    let parsed = match DateTime::parse_from_rfc3339(raw) {
        Ok(dt) => dt,
        Err(_) => return raw.to_string(),
    };
    let local_dt = parsed.with_timezone(&Local);
    let now = Local::now();
    let total_sec = (local_dt - now).num_seconds();
    if total_sec <= 0 {
        return "รีเซ็ต".to_string();
    }
    let days = total_sec / 86_400;
    let hours = (total_sec % 86_400) / 3_600;
    let minutes = (total_sec % 3_600) / 60;
    if days > 0 {
        if hours > 0 {
            format!("{days}d{hours}h")
        } else {
            format!("{days}d")
        }
    } else if hours > 0 {
        if minutes > 0 {
            format!("{hours}h{minutes:02}m")
        } else {
            format!("{hours}h")
        }
    } else {
        format!("{minutes}m")
    }
}

pub fn run_json_cmd(exe: &Path, args: &[&str]) -> Result<Value, String> {
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd.spawn().map_err(|e| format!("spawn failed: {e}"))?;
    let timeout = Duration::from_secs(SUBPROCESS_TIMEOUT_SECONDS);
    let start = Instant::now();

    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("timeout after {SUBPROCESS_TIMEOUT_SECONDS}s"));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(format!("wait failed: {e}")),
        }
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("output read failed: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        let code = output.status.code().unwrap_or(-1);
        let msg = if !stderr.trim().is_empty() {
            stderr.trim()
        } else {
            stdout.trim()
        };
        return Err(format!("exit {code}: {msg}"));
    }
    let raw = stdout.trim();
    if raw.is_empty() {
        return Err("empty output".to_string());
    }
    serde_json::from_str(raw).map_err(|e| format!("invalid json: {e}"))
}

fn clamp_pct(val: f64) -> i32 {
    val.round().clamp(0.0, 100.0) as i32
}

pub fn parse_agy_payload(payload: &Value) -> (ProviderQuota, QuotaItem, QuotaItem) {
    let groups = payload
        .get("command")
        .and_then(|v| v.get("data"))
        .and_then(|v| v.get("groups"))
        .and_then(|v| v.as_array());

    let mut agy_5h = QuotaItem::new("Gemini 5H");
    let mut agy_wk = QuotaItem::new("Gemini WK");
    let mut other_5h: Option<(Option<i32>, Option<String>)> = None;
    let mut other_wk: Option<(Option<i32>, Option<String>)> = None;

    if let Some(groups) = groups {
        for group in groups {
            let gname = group.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let is_gemini = gname.to_lowercase().contains("gemini");
            let Some(buckets) = group.get("buckets").and_then(|v| v.as_array()) else {
                continue;
            };
            for bucket in buckets {
                let window = bucket
                    .get("window")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_lowercase();
                let bid = bucket
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_lowercase();
                let pct = bucket
                    .get("remaining_fraction")
                    .and_then(|v| v.as_f64())
                    .map(|f| clamp_pct(f * 100.0));
                let reset_time = bucket
                    .get("reset_time")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                let is_5h = window == "5h" || bid.ends_with("-5h");
                let is_wk = window == "weekly" || bid.ends_with("-weekly");

                if is_gemini {
                    if is_5h {
                        agy_5h = QuotaItem {
                            label: "Gemini 5H".to_string(),
                            pct,
                            detail: String::new(),
                            reset_time,
                            status_text: "N/A".to_string(),
                        };
                    } else if is_wk {
                        agy_wk = QuotaItem {
                            label: "Gemini WK".to_string(),
                            pct,
                            detail: String::new(),
                            reset_time,
                            status_text: "N/A".to_string(),
                        };
                    }
                } else if is_5h {
                    other_5h = Some((pct, reset_time));
                } else if is_wk {
                    other_wk = Some((pct, reset_time));
                }
            }
        }
    }

    let mut items = vec![agy_5h.clone(), agy_wk.clone()];
    if let Some((Some(pct), reset_time)) = other_5h {
        items.push(QuotaItem {
            label: "Claude/GPT 5H".to_string(),
            pct: Some(pct),
            detail: String::new(),
            reset_time,
            status_text: "N/A".to_string(),
        });
    }
    if let Some((Some(pct), reset_time)) = other_wk {
        items.push(QuotaItem {
            label: "Claude/GPT WK".to_string(),
            pct: Some(pct),
            detail: String::new(),
            reset_time,
            status_text: "N/A".to_string(),
        });
    }

    let provider = ProviderQuota {
        name: "Antigravity (agy)".to_string(),
        items,
        note: String::new(),
        available: true,
    };
    (provider, agy_5h, agy_wk)
}

pub fn fetch_agy_provider() -> (ProviderQuota, QuotaItem, QuotaItem, Option<String>) {
    let Some(agy_exe) = find_agy_exe() else {
        let msg = "ไม่พบ agy CLI".to_string();
        return (
            ProviderQuota::unavailable("Antigravity (agy)", msg.clone()),
            QuotaItem::new("Gemini 5H"),
            QuotaItem::new("Gemini WK"),
            Some(msg),
        );
    };

    let attempts: [&[&str]; 2] = [
        &["usage", "--json"],
        &["-p", "/usage", "--output-format", "json"],
    ];
    let mut errors = Vec::new();
    let mut payload = None;
    for args in attempts {
        match run_json_cmd(&agy_exe, args) {
            Ok(data) => {
                payload = Some(data);
                break;
            }
            Err(err) => errors.push(format!("{} -> {err}", args.join(" "))),
        }
    }

    let Some(data) = payload else {
        let err_msg = errors.join(" | ");
        log_error(&format!("Failed to fetch agy usage: {err_msg}"));
        return (
            ProviderQuota::unavailable("Antigravity (agy)", "โหลดข้อมูลไม่ได้"),
            QuotaItem::new("Gemini 5H"),
            QuotaItem::new("Gemini WK"),
            Some(err_msg),
        );
    };

    let (provider, agy_5h, agy_wk) = parse_agy_payload(&data);
    (provider, agy_5h, agy_wk, None)
}

pub fn parse_copilot_payload(data: &Value) -> ProviderQuota {
    let snapshots = data.get("quota_snapshots").and_then(|v| v.as_object());
    let reset_date = data
        .get("quota_reset_date_utc")
        .or_else(|| data.get("quota_reset_date"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let mut items = Vec::new();
    if let Some(snapshots) = snapshots {
        for (key, label) in [
            ("chat", "Chat"),
            ("completions", "Completions"),
            ("premium_interactions", "Premium"),
        ] {
            let Some(snap) = snapshots.get(key).and_then(|v| v.as_object()) else {
                continue;
            };
            if snap.get("unlimited").and_then(|v| v.as_bool()).unwrap_or(false) {
                items.push(QuotaItem {
                    label: label.to_string(),
                    pct: Some(100),
                    detail: String::new(),
                    reset_time: reset_date.clone(),
                    status_text: "ไม่จำกัด".to_string(),
                });
                continue;
            }
            if !snap.get("has_quota").and_then(|v| v.as_bool()).unwrap_or(false) {
                continue;
            }
            let pct = snap
                .get("percent_remaining")
                .and_then(|v| v.as_f64())
                .map(clamp_pct);
            let rem = snap.get("remaining").and_then(|v| v.as_i64());
            let ent = snap.get("entitlement").and_then(|v| v.as_i64());
            let detail = match (rem, ent) {
                (Some(r), Some(e)) if e != 0 => format!("{r}/{e}"),
                _ => String::new(),
            };
            items.push(QuotaItem {
                label: label.to_string(),
                pct,
                detail,
                reset_time: reset_date.clone(),
                status_text: "N/A".to_string(),
            });
        }
    }

    if items.is_empty() {
        return ProviderQuota::unavailable("GitHub Copilot", "ไม่มีข้อมูลโควต้า");
    }

    ProviderQuota {
        name: "GitHub Copilot".to_string(),
        items,
        note: String::new(),
        available: true,
    }
}

pub fn fetch_copilot_provider() -> ProviderQuota {
    let Some(gh_exe) = find_gh_exe() else {
        return ProviderQuota::unavailable("GitHub Copilot", "ไม่พบ gh CLI");
    };
    match run_json_cmd(&gh_exe, &["api", "/copilot_internal/user"]) {
        Ok(data) => parse_copilot_payload(&data),
        Err(err) => {
            log_error(&format!("Copilot quota unavailable: {err}"));
            ProviderQuota::unavailable("GitHub Copilot", "ไม่ได้ล็อกอิน / โหลดไม่ได้")
        }
    }
}

pub fn parse_openai_rate_limits(obj: &Value) -> Option<ProviderQuota> {
    let rl = obj
        .get("payload")
        .and_then(|p| p.get("rate_limits"))
        .or_else(|| obj.get("rate_limits"))
        .and_then(|v| v.as_object())?;

    let mut items = Vec::new();
    for (key, label) in [("primary", "5H Limit"), ("secondary", "Weekly")] {
        let Some(window) = rl.get(key).and_then(|v| v.as_object()) else {
            continue;
        };
        let Some(used) = window.get("used_percent").and_then(|v| v.as_f64()) else {
            continue;
        };
        let pct = clamp_pct(100.0 - used);
        let reset_time = window
            .get("resets_at")
            .and_then(|v| v.as_i64())
            .and_then(|ts| Utc.timestamp_opt(ts, 0).single())
            .map(|dt| dt.to_rfc3339());
        items.push(QuotaItem {
            label: label.to_string(),
            pct: Some(pct),
            detail: String::new(),
            reset_time,
            status_text: "N/A".to_string(),
        });
    }

    if items.is_empty() {
        None
    } else {
        Some(ProviderQuota {
            name: "OpenAI / Codex".to_string(),
            items,
            note: String::new(),
            available: true,
        })
    }
}

fn collect_jsonl_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_jsonl_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("jsonl") {
            out.push(path);
        }
    }
}

pub fn fetch_openai_provider() -> ProviderQuota {
    let Some(home) = home_dir() else {
        return ProviderQuota::unavailable("OpenAI / Codex", "N/A (ไม่ได้ติดตั้ง/ล็อกอิน)");
    };
    let codex_dir = home.join(".codex");
    let auth_file = codex_dir.join("auth.json");
    let sessions_dir = codex_dir.join("sessions");

    if !codex_dir.exists() && std::env::var_os("OPENAI_API_KEY").is_none() {
        return ProviderQuota::unavailable("OpenAI / Codex", "N/A (ไม่ได้ติดตั้ง/ล็อกอิน)");
    }

    // Read latest local Codex session rate_limits if present (never reads/prints secrets)
    if sessions_dir.exists() {
        let mut files = Vec::new();
        collect_jsonl_files(&sessions_dir, &mut files);
        files.sort_by_key(|p| {
            std::cmp::Reverse(fs::metadata(p).and_then(|m| m.modified()).ok())
        });
        for fpath in files.into_iter().take(5) {
            let Ok(content) = fs::read_to_string(&fpath) else {
                continue;
            };
            for line in content.lines().rev() {
                if !line.contains("rate_limits") {
                    continue;
                }
                if let Ok(obj) = serde_json::from_str::<Value>(line) {
                    if let Some(provider) = parse_openai_rate_limits(&obj) {
                        return provider;
                    }
                }
            }
        }
    }

    if auth_file.exists() {
        ProviderQuota::unavailable("OpenAI / Codex", "N/A (ล็อกอินแล้ว ไม่มีข้อมูลโควต้า)")
    } else {
        ProviderQuota::unavailable("OpenAI / Codex", "N/A (ไม่มีข้อมูลโควต้า)")
    }
}

pub fn fetch_claude_provider() -> ProviderQuota {
    let claude_dir_exists = home_dir()
        .map(|h| h.join(".claude").exists())
        .unwrap_or(false);
    let claude_exe_exists = find_exe("claude", &[]).is_some();
    if !claude_dir_exists
        && !claude_exe_exists
        && std::env::var_os("ANTHROPIC_API_KEY").is_none()
    {
        return ProviderQuota::unavailable("Claude / Claude Code", "N/A (ไม่ได้ติดตั้ง/ล็อกอิน)");
    }
    ProviderQuota::unavailable("Claude / Claude Code", "N/A (ไม่มีข้อมูลโควต้า)")
}

pub fn fetch_all_usage() -> UsageSnapshot {
    let (agy_prov, agy_5h, agy_wk, agy_err) = fetch_agy_provider();
    let copilot_prov = fetch_copilot_provider();
    let openai_prov = fetch_openai_provider();
    let claude_prov = fetch_claude_provider();

    UsageSnapshot {
        agy_5h,
        agy_wk,
        providers: vec![agy_prov, copilot_prov, openai_prov, claude_prov],
        updated_at: Some(Local::now()),
        agy_error: agy_err,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration as ChronoDuration;
    use serde_json::json;

    #[test]
    fn format_reset_time_none_empty_invalid() {
        assert_eq!(format_reset_time(None, false), "ไม่ระบุ");
        assert_eq!(format_reset_time(Some(""), false), "ไม่ระบุ");
        assert_eq!(
            format_reset_time(Some("not-a-timestamp"), false),
            "not-a-timestamp"
        );
    }

    #[test]
    fn format_reset_time_past_shows_resetting() {
        let past = (Utc::now() - ChronoDuration::minutes(5)).to_rfc3339();
        let res = format_reset_time(Some(&past), false);
        assert!(res.contains("กำลังรีเซ็ต"), "unexpected: {res}");
    }

    #[test]
    fn format_reset_time_future_normal_and_compact() {
        let future_min = (Utc::now() + ChronoDuration::minutes(45)).to_rfc3339();
        let normal_min = format_reset_time(Some(&future_min), false);
        assert!(normal_min.contains("อีก "), "unexpected: {normal_min}");
        let compact_min = format_reset_time(Some(&future_min), true);
        assert!(!compact_min.contains("อีก"));
        assert!(compact_min.contains(':'));

        let future_day = (Utc::now() + ChronoDuration::days(2) + ChronoDuration::hours(3))
            .to_rfc3339();
        let normal_day = format_reset_time(Some(&future_day), false);
        assert!(normal_day.contains("d "), "unexpected: {normal_day}");
        let compact_day = format_reset_time(Some(&future_day), true);
        assert!(compact_day.contains('/'));
        assert!(!compact_day.contains("อีก"));
    }

    #[test]
    fn format_reset_short_cases() {
        assert_eq!(format_reset_short(None), "");
        let past = (Utc::now() - ChronoDuration::seconds(30)).to_rfc3339();
        assert_eq!(format_reset_short(Some(&past)), "รีเซ็ต");
        let future_day = (Utc::now() + ChronoDuration::days(3) + ChronoDuration::hours(4) + ChronoDuration::minutes(10)).to_rfc3339();
        assert!(format_reset_short(Some(&future_day)).starts_with("3d"));
        let future_min = (Utc::now() + ChronoDuration::minutes(12) + ChronoDuration::seconds(30)).to_rfc3339();
        assert_eq!(format_reset_short(Some(&future_min)), "12m");
    }

    #[test]
    fn parse_agy_payload_success() {
        let mock = json!({
            "command": {
                "data": {
                    "groups": [
                        {
                            "name": "Gemini Models",
                            "buckets": [
                                {"id": "gem-5h", "window": "5h", "remaining_fraction": 0.84, "reset_time": "2026-12-30T15:00:00Z"},
                                {"id": "gem-weekly", "window": "weekly", "remaining_fraction": 0.42, "reset_time": "2027-01-03T00:00:00Z"}
                            ]
                        },
                        {
                            "name": "Claude and GPT",
                            "buckets": [
                                {"id": "other-5h", "window": "5h", "remaining_fraction": 0.6},
                                {"id": "other-weekly", "window": "weekly", "remaining_fraction": 0.1}
                            ]
                        }
                    ]
                }
            }
        });
        let (prov, agy_5h, agy_wk) = parse_agy_payload(&mock);
        assert!(prov.available);
        assert_eq!(agy_5h.pct, Some(84));
        assert_eq!(agy_wk.pct, Some(42));
        assert_eq!(prov.items.len(), 4);
        assert_eq!(prov.items[2].label, "Claude/GPT 5H");
        assert_eq!(prov.items[2].pct, Some(60));
        assert_eq!(prov.items[3].label, "Claude/GPT WK");
        assert_eq!(prov.items[3].pct, Some(10));
    }

    #[test]
    fn parse_copilot_payload_success() {
        let mock = json!({
            "quota_reset_date_utc": "2027-01-01T00:00:00Z",
            "quota_snapshots": {
                "chat": {"unlimited": true},
                "completions": {"has_quota": true, "percent_remaining": 73.6, "remaining": 736, "entitlement": 1000},
                "premium_interactions": {"has_quota": true, "percent_remaining": 24.2, "remaining": 12, "entitlement": 50}
            }
        });
        let prov = parse_copilot_payload(&mock);
        assert!(prov.available);
        assert_eq!(prov.items.len(), 3);
        assert_eq!(prov.items[0].status_text, "ไม่จำกัด");
        assert_eq!(prov.items[1].pct, Some(74));
        assert_eq!(prov.items[1].detail, "736/1000");
        assert_eq!(prov.items[2].pct, Some(24));
        assert_eq!(prov.items[2].detail, "12/50");
    }

    #[test]
    fn parse_openai_rate_limits_success() {
        let mock = json!({
            "payload": {
                "rate_limits": {
                    "primary": {"used_percent": 35.0, "resets_at": 1800000000},
                    "secondary": {"used_percent": 80.2, "resets_at": 1800500000}
                }
            }
        });
        let prov = parse_openai_rate_limits(&mock).expect("should parse rate_limits");
        assert!(prov.available);
        assert_eq!(prov.items.len(), 2);
        assert_eq!(prov.items[0].pct, Some(65));
        assert_eq!(prov.items[1].pct, Some(20));
    }
}
