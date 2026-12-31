//! GitHub Copilot (`gh`) quota parser and fetcher.

use serde_json::Value;

use crate::theme::log_error;

use super::{clamp_pct, find_gh_exe, run_json_cmd, ProviderQuota, QuotaItem};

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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
}
