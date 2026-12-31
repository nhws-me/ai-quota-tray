//! System tray tooltip formatting and Unicode-safe truncation.

use crate::providers::{format_reset_time, UsageSnapshot};
use crate::theme::MAX_TOOLTIP_LEN;

/// Truncate tooltip text to Windows `NOTIFYICONDATA.szTip` limit (`MAX_TOOLTIP_LEN` Unicode chars).
pub fn truncate_tooltip(text: &str) -> String {
    if text.chars().count() <= MAX_TOOLTIP_LEN {
        return text.to_string();
    }
    let mut out: String = text.chars().take(MAX_TOOLTIP_LEN.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn brief_other_summary(snap: &UsageSnapshot) -> String {
    let mut parts: Vec<String> = Vec::new();
    for prov in &snap.providers {
        if prov.name == "GitHub Copilot" && prov.available {
            let mut c_parts = Vec::new();
            for item in &prov.items {
                let Some(pct) = item.pct else {
                    continue;
                };
                let short = match item.label.as_str() {
                    "Chat" => "Chat",
                    "Completions" => "Comp",
                    _ => "Prem",
                };
                c_parts.push(format!("{short} {pct}%"));
            }
            if !c_parts.is_empty() {
                let take_n = c_parts.len().min(2);
                parts.push(format!("Copilot: {}", c_parts[..take_n].join(" ")));
            }
        } else if prov.name == "OpenAI / Codex" && prov.available {
            if let Some(p0) = prov.items.first() {
                if let Some(pct) = p0.pct {
                    parts.push(format!("OAI: {pct}%"));
                }
            }
        } else if prov.name == "Claude / Claude Code" && prov.available {
            if let Some(p0) = prov.items.first() {
                if let Some(pct) = p0.pct {
                    parts.push(format!("Claude: {pct}%"));
                }
            }
        }
    }
    parts.join("\n")
}

/// Build combined multi-line Thai tray tooltip.
pub fn build_combined_tooltip(snap: &UsageSnapshot) -> String {
    if snap.agy_error.is_some() || (snap.agy_5h.pct.is_none() && snap.agy_wk.pct.is_none()) {
        return truncate_tooltip("agy: โหลดไม่ได้\nคลิกขวาเพื่อลองรีเฟรช");
    }
    let r5 = format_reset_time(snap.agy_5h.reset_time.as_deref(), true);
    let rw = format_reset_time(snap.agy_wk.reset_time.as_deref(), true);
    let p5 = match snap.agy_5h.pct {
        None => "--".to_string(),
        Some(p) => format!("{p}%"),
    };
    let pw = match snap.agy_wk.pct {
        None => "--".to_string(),
        Some(p) => format!("{p}%"),
    };
    let mut lines = vec![
        format!("5H (ตัวเลข): {p5} (รีเซ็ต {r5})"),
        format!("WK (กรอบ): {pw} (รีเซ็ต {rw})"),
    ];
    let summary = brief_other_summary(snap);
    if !summary.is_empty() {
        lines.push(summary);
    }
    if let Some(ts) = snap.updated_at {
        lines.push(format!("อัปเดต {}", ts.format("%H:%M")));
    }
    truncate_tooltip(&lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::{ProviderQuota, QuotaItem};
    use chrono::Local;

    #[test]
    fn truncate_tooltip_respects_max_len_with_thai_utf8() {
        let short = "5H: 80% อัปเดต 12:00";
        assert_eq!(truncate_tooltip(short), short);

        let exact: String = "ก".repeat(MAX_TOOLTIP_LEN);
        assert_eq!(truncate_tooltip(&exact), exact);

        let long_thai = format!("ทดสอบภาษาไทย_{}", "ข".repeat(200));
        let truncated = truncate_tooltip(&long_thai);
        assert_eq!(truncated.chars().count(), MAX_TOOLTIP_LEN);
        assert!(truncated.ends_with('…'));
    }

    #[test]
    fn build_combined_tooltip_normal_and_error() {
        let err_snap = UsageSnapshot {
            agy_5h: QuotaItem::new("Gemini 5H"),
            agy_wk: QuotaItem::new("Gemini WK"),
            providers: Vec::new(),
            updated_at: None,
            agy_error: Some("boom".to_string()),
        };
        let err_tip = build_combined_tooltip(&err_snap);
        assert_eq!(err_tip, "agy: โหลดไม่ได้\nคลิกขวาเพื่อลองรีเฟรช");

        let ok_snap = UsageSnapshot {
            agy_5h: QuotaItem {
                label: "Gemini 5H".to_string(),
                pct: Some(84),
                detail: String::new(),
                reset_time: Some("2026-12-30T15:00:00Z".to_string()),
                status_text: "N/A".to_string(),
            },
            agy_wk: QuotaItem {
                label: "Gemini WK".to_string(),
                pct: Some(42),
                detail: String::new(),
                reset_time: Some("2027-01-03T00:00:00Z".to_string()),
                status_text: "N/A".to_string(),
            },
            providers: vec![
                ProviderQuota {
                    name: "GitHub Copilot".to_string(),
                    items: vec![
                        QuotaItem {
                            label: "Chat".to_string(),
                            pct: Some(100),
                            detail: String::new(),
                            reset_time: None,
                            status_text: "ไม่จำกัด".to_string(),
                        },
                        QuotaItem {
                            label: "Completions".to_string(),
                            pct: Some(74),
                            detail: "736/1000".to_string(),
                            reset_time: None,
                            status_text: "N/A".to_string(),
                        },
                    ],
                    note: String::new(),
                    available: true,
                },
                ProviderQuota {
                    name: "OpenAI / Codex".to_string(),
                    items: vec![QuotaItem {
                        label: "5H Limit".to_string(),
                        pct: Some(65),
                        detail: String::new(),
                        reset_time: None,
                        status_text: "N/A".to_string(),
                    }],
                    note: String::new(),
                    available: true,
                },
                ProviderQuota {
                    name: "Claude / Claude Code".to_string(),
                    items: vec![QuotaItem {
                        label: "5H Limit".to_string(),
                        pct: Some(55),
                        detail: String::new(),
                        reset_time: None,
                        status_text: "N/A".to_string(),
                    }],
                    note: String::new(),
                    available: true,
                },
            ],
            updated_at: Some(Local::now()),
            agy_error: None,
        };
        let tip = build_combined_tooltip(&ok_snap);
        assert!(tip.chars().count() <= MAX_TOOLTIP_LEN);
        assert!(tip.contains("5H (ตัวเลข): 84%"));
        assert!(tip.contains("WK (กรอบ): 42%"));
        assert!(tip.contains("Copilot: Chat 100% Comp 74%"));
        assert!(tip.contains("OAI: 65%"));
        assert!(tip.contains("Claude: 55%"));
        // With all 3 providers + full date resets, tooltip exceeds 127 chars and truncates cleanly
        assert!(tip.ends_with('…'));

        // Shorter normal snapshot fits completely and includes the updated timestamp
        let short_snap = UsageSnapshot {
            agy_5h: QuotaItem {
                label: "Gemini 5H".to_string(),
                pct: Some(84),
                detail: String::new(),
                reset_time: None,
                status_text: "N/A".to_string(),
            },
            agy_wk: QuotaItem {
                label: "Gemini WK".to_string(),
                pct: Some(42),
                detail: String::new(),
                reset_time: None,
                status_text: "N/A".to_string(),
            },
            providers: vec![ok_snap.providers[0].clone()],
            updated_at: Some(Local::now()),
            agy_error: None,
        };
        let short_tip = build_combined_tooltip(&short_snap);
        assert!(short_tip.chars().count() <= MAX_TOOLTIP_LEN);
        assert!(short_tip.contains("Copilot: Chat 100% Comp 74%"));
        assert!(short_tip.contains("อัปเดต "));
    }
}
