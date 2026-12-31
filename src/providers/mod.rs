//! Quota provider fetchers and data models for ai-quota-tray.

#![allow(dead_code)]

mod agy;
mod copilot;
mod external;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use chrono::{DateTime, Local};
use serde_json::Value;

use crate::theme::SUBPROCESS_TIMEOUT_SECONDS;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
use crate::theme::CREATE_NO_WINDOW;

pub use agy::fetch_agy_provider;
pub use copilot::fetch_copilot_provider;
pub use external::{fetch_claude_provider, fetch_openai_provider};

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

pub(super) fn home_dir() -> Option<PathBuf> {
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

pub(super) fn clamp_pct(val: f64) -> i32 {
    val.round().clamp(0.0, 100.0) as i32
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
    use chrono::{Duration as ChronoDuration, Utc};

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
        let future_day = (Utc::now()
            + ChronoDuration::days(3)
            + ChronoDuration::hours(4)
            + ChronoDuration::minutes(10))
        .to_rfc3339();
        assert!(format_reset_short(Some(&future_day)).starts_with("3d"));
        let future_min = (Utc::now()
            + ChronoDuration::minutes(12)
            + ChronoDuration::seconds(30))
        .to_rfc3339();
        assert_eq!(format_reset_short(Some(&future_min)), "12m");
    }
}
