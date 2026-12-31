//! OpenAI / Codex and Claude / Claude Code quota providers.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{TimeZone, Utc};
use serde_json::Value;

use super::{clamp_pct, find_exe, home_dir, ProviderQuota, QuotaItem};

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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
