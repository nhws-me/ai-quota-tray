//! Antigravity (`agy`) quota parser and fetcher.

use serde_json::Value;

use crate::theme::log_error;

use super::{clamp_pct, find_agy_exe, run_json_cmd, ProviderQuota, QuotaItem};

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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
}
