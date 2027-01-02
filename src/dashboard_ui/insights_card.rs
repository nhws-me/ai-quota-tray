//! Actionable Insights card displayed above the KPI cards row.
//!
//! Shows up to 3 data-driven recommendations:
//! 1. Bloated conversation (+ clickable "View chat ↗" jump button)
//! 2. Low prompt cache-hit ratio (< 60%) with estimated missed `$` savings
//! 3. Top cost-share model or project

use egui::{Align, CornerRadius, Frame, Layout, Margin, RichText, Sense, Stroke, Ui, Vec2};

use crate::analytics::insights::BloatReason;
use crate::analytics::AnalyticsReport;
use crate::theme::{HEX_GREEN, HEX_MUTED, HEX_ORANGE, HEX_TEXT, HEX_YELLOW};

use super::export::{chat_display_label, project_display_label};
use super::i18n::{strings, DashboardLang};
use super::widgets::{
    card_frame, format_tokens_compact, format_usd, hex_color, HEX_CARD_ELEVATED,
    HEX_PRIVACY_ON_BG, HEX_PRIVACY_ON_BORDER, HEX_SAVINGS_BG, HEX_SAVINGS_BORDER,
};

const MAX_DISPLAY_INSIGHTS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsightKind {
    BloatedChat,
    LowCacheHit,
    TopSpend,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InsightItem {
    pub kind: InsightKind,
    pub badge: &'static str,
    pub message: String,
    pub jump_search_query: Option<String>,
}

/// Build up to 3 localized, privacy-aware actionable insight items from `report.insights`.
pub fn build_insight_items(
    report: &AnalyticsReport,
    lang: DashboardLang,
    privacy_mode: bool,
) -> Vec<InsightItem> {
    let t = strings(lang);
    let mut items = Vec::with_capacity(MAX_DISPLAY_INSIGHTS);

    // 1. Bloated chat with direct jump-to-explorer query.
    if let Some(bloated) = report.insights.bloated_conversations.first() {
        let orig_idx = report
            .conversations
            .iter()
            .position(|c| c.conversation_id == bloated.conversation_id)
            .unwrap_or(0);
        let display_chat = chat_display_label(&bloated.title, privacy_mode, orig_idx);
        let display_proj = project_display_label(&bloated.project, report, privacy_mode);
        let tokens = format_tokens_compact(bloated.total_tokens);
        let msg = match (lang, bloated.reason) {
            (DashboardLang::Th, BloatReason::Both) => format!(
                "\"{display_chat}\" ({display_proj}) ใช้ {tokens} tokens ({:.1}x ค่าเฉลี่ย, {} ครั้ง) — ลองแตกเป็นแชทใหม่",
                bloated.ratio_vs_avg, bloated.request_count
            ),
            (DashboardLang::Th, BloatReason::HighTokens) => format!(
                "\"{display_chat}\" ({display_proj}) ใช้ {tokens} tokens ({:.1}x ค่าเฉลี่ย) — ลองเปิดแชทใหม่เมื่อจบ 1 Phase",
                bloated.ratio_vs_avg
            ),
            (DashboardLang::Th, BloatReason::HighRequests) => format!(
                "\"{display_chat}\" ({display_proj}) ยิงยาว {} ครั้ง ({tokens} tokens) — ลองสรุปแล้วเริ่มแชทใหม่",
                bloated.request_count
            ),
            (DashboardLang::En, BloatReason::Both) => format!(
                "\"{display_chat}\" ({display_proj}) used {tokens} tokens ({:.1}x avg, {} calls) — consider splitting it",
                bloated.ratio_vs_avg, bloated.request_count
            ),
            (DashboardLang::En, BloatReason::HighTokens) => format!(
                "\"{display_chat}\" ({display_proj}) used {tokens} tokens ({:.1}x avg) — start a new chat per phase",
                bloated.ratio_vs_avg
            ),
            (DashboardLang::En, BloatReason::HighRequests) => format!(
                "\"{display_chat}\" ({display_proj}) ran {} calls ({tokens} tokens) — summarize and open a new chat",
                bloated.request_count
            ),
        };
        items.push(InsightItem {
            kind: InsightKind::BloatedChat,
            badge: t.insights_badge_bloat,
            message: msg,
            jump_search_query: Some(display_chat),
        });
    }

    // 2. Low prompt cache-hit ratio (< 60%).
    if let Some(cache) = &report.insights.low_cache_hit {
        let missed = format_usd(cache.missed_savings_usd);
        let msg = match lang {
            DashboardLang::Th => format!(
                "Cache-Hit อยู่ที่ {:.1}% (ต่ำกว่า {:.0}%) — อาจพลาดโอกาสประหยัดราว {missed} หากลดการเปลี่ยน context บ่อยๆ",
                cache.cache_hit_pct, cache.threshold_pct
            ),
            DashboardLang::En => format!(
                "Cache-Hit is {:.1}% (below {:.0}%) — estimated {missed} missed savings from shifting context frequently",
                cache.cache_hit_pct, cache.threshold_pct
            ),
        };
        items.push(InsightItem {
            kind: InsightKind::LowCacheHit,
            badge: t.insights_badge_cache,
            message: msg,
            jump_search_query: None,
        });
    }

    // 3. Top cost-share model (and project if still under 3 items).
    if let Some(top_model) = &report.insights.top_model {
        let cost = format_usd(top_model.estimated_cost_usd);
        let msg = match lang {
            DashboardLang::Th => format!(
                "{} \"{}\" คิดเป็น {:.0}% ของงบประมาณ ({cost}) — พิจารณาสลับโมเดลเบาสำหรับงานง่าย",
                t.insights_model_tag, top_model.label, top_model.share_pct
            ),
            DashboardLang::En => format!(
                "{} \"{}\" accounts for {:.0}% of spend ({cost}) — consider a lighter model for simple tasks",
                t.insights_model_tag, top_model.label, top_model.share_pct
            ),
        };
        items.push(InsightItem {
            kind: InsightKind::TopSpend,
            badge: t.insights_badge_spend,
            message: msg,
            jump_search_query: None,
        });
    }

    if items.len() < MAX_DISPLAY_INSIGHTS {
        if let Some(top_proj) = &report.insights.top_project {
            let proj_label = project_display_label(&top_proj.key, report, privacy_mode);
            let cost = format_usd(top_proj.estimated_cost_usd);
            let msg = match lang {
                DashboardLang::Th => format!(
                    "{} \"{proj_label}\" คิดเป็น {:.0}% ของงบประมาณ ({cost}) จาก {} แชท",
                    t.insights_project_tag, top_proj.share_pct, top_proj.conversation_count
                ),
                DashboardLang::En => format!(
                    "{} \"{proj_label}\" accounts for {:.0}% of spend ({cost}) across {} chats",
                    t.insights_project_tag, top_proj.share_pct, top_proj.conversation_count
                ),
            };
            items.push(InsightItem {
                kind: InsightKind::TopSpend,
                badge: t.insights_badge_spend,
                message: msg,
                jump_search_query: None,
            });
        }
    }

    items.truncate(MAX_DISPLAY_INSIGHTS);
    items
}

/// Render the Actionable Insights card above the KPI row.
/// Returns `Some(search_query)` when the user clicks "ดูแชท ↗" / "View chat ↗".
pub(crate) fn render_insights_card(
    ui: &mut Ui,
    report: &AnalyticsReport,
    lang: DashboardLang,
    privacy_mode: bool,
) -> Option<String> {
    let t = strings(lang);
    let items = build_insight_items(report, lang, privacy_mode);
    let mut jump_query: Option<String> = None;

    if items.is_empty() {
        Frame::NONE
            .fill(hex_color(HEX_SAVINGS_BG))
            .stroke(Stroke::new(1.0_f32, hex_color(HEX_SAVINGS_BORDER)))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (dot, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
                    ui.painter().circle_filled(dot.center(), 4.0, hex_color(HEX_GREEN));
                    ui.label(
                        RichText::new(t.insights_title)
                            .size(13.0)
                            .strong()
                            .color(hex_color(HEX_GREEN)),
                    );
                    ui.label(
                        RichText::new("·")
                            .size(12.0)
                            .color(hex_color(HEX_MUTED)),
                    );
                    ui.label(
                        RichText::new(t.insights_empty_ok)
                            .size(12.0)
                            .color(hex_color(HEX_TEXT)),
                    );
                });
            });
        return None;
    }

    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(t.insights_title)
                    .size(13.5)
                    .strong()
                    .color(hex_color(HEX_TEXT)),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(t.insights_subtitle)
                        .size(11.0)
                        .color(hex_color(HEX_MUTED)),
                );
            });
        });
        ui.add_space(6.0);

        for item in &items {
            let accent = match item.kind {
                InsightKind::BloatedChat => hex_color(HEX_ORANGE),
                InsightKind::LowCacheHit => hex_color(HEX_YELLOW),
                InsightKind::TopSpend => hex_color("#38BDF8"),
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;

                Frame::NONE
                    .fill(hex_color(HEX_PRIVACY_ON_BG))
                    .stroke(Stroke::new(1.0_f32, accent))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.label(RichText::new(item.badge).size(10.5).strong().color(accent));
                    });

                ui.label(
                    RichText::new(&item.message)
                        .size(12.0)
                        .color(hex_color(HEX_TEXT)),
                );

                if let Some(query) = &item.jump_search_query {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let btn = egui::Button::new(
                            RichText::new(t.insights_view_chat)
                                .size(11.0)
                                .strong()
                                .color(hex_color(HEX_ORANGE)),
                        )
                        .fill(hex_color(HEX_CARD_ELEVATED))
                        .stroke(Stroke::new(1.0_f32, hex_color(HEX_PRIVACY_ON_BORDER)))
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(0.0, 22.0));
                        if ui.add(btn).clicked() {
                            jump_query = Some(query.clone());
                        }
                    });
                }
            });
            ui.add_space(3.0);
        }
    });

    jump_query
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analytics::insights::{
        AnalyticsInsights, BloatedConversation, CacheHitInsight, TopSpendInsight,
    };
    use crate::analytics::{ConversationSummaryRow, TokenTotals};

    fn rich_report() -> AnalyticsReport {
        AnalyticsReport {
            available_projects: vec!["secret-repo".to_string()],
            conversations: vec![ConversationSummaryRow {
                conversation_id: "conv-1".to_string(),
                title: "Huge refactor chat".to_string(),
                project: "secret-repo".to_string(),
                primary_model: "Gemini 2.5 Pro".to_string(),
                last_activity_secs: 1_767_200_000,
                totals: TokenTotals::default(),
            }],
            insights: AnalyticsInsights {
                bloated_conversations: vec![BloatedConversation {
                    conversation_id: "conv-1".to_string(),
                    title: "Huge refactor chat".to_string(),
                    project: "secret-repo".to_string(),
                    total_tokens: 5_000_000,
                    request_count: 55,
                    estimated_cost_usd: 4.5,
                    ratio_vs_avg: 3.2,
                    reason: BloatReason::Both,
                }],
                bloated_count: 1,
                avg_conversation_tokens: 1_500_000,
                low_cache_hit: Some(CacheHitInsight {
                    cache_hit_pct: 42.0,
                    threshold_pct: 60.0,
                    missed_savings_usd: 1.25,
                    input_tokens: 500_000,
                    cache_read_tokens: 360_000,
                }),
                top_model: Some(TopSpendInsight {
                    key: "gemini-pro".to_string(),
                    label: "Gemini 2.5 Pro".to_string(),
                    estimated_cost_usd: 6.0,
                    share_pct: 75.0,
                    total_tokens: 6_000_000,
                    conversation_count: 3,
                }),
                top_project: Some(TopSpendInsight {
                    key: "secret-repo".to_string(),
                    label: "secret-repo".to_string(),
                    estimated_cost_usd: 8.0,
                    share_pct: 100.0,
                    total_tokens: 8_000_000,
                    conversation_count: 3,
                }),
            },
            ..AnalyticsReport::default()
        }
    }

    #[test]
    fn builds_max_three_items_and_respects_privacy_mode() {
        let report = rich_report();

        let plain = build_insight_items(&report, DashboardLang::Th, false);
        assert_eq!(plain.len(), 3);
        assert_eq!(plain[0].jump_search_query.as_deref(), Some("Huge refactor chat"));
        assert!(plain[0].message.contains("Huge refactor chat"));
        assert!(plain[0].message.contains("secret-repo"));

        let masked = build_insight_items(&report, DashboardLang::En, true);
        assert_eq!(masked.len(), 3);
        assert_eq!(masked[0].jump_search_query.as_deref(), Some("Chat #1"));
        assert!(!masked[0].message.contains("Huge refactor chat"));
        assert!(!masked[0].message.contains("secret-repo"));
        assert!(masked[0].message.contains("Chat #1"));
        assert!(masked[0].message.contains("Project #1"));
    }

    #[test]
    fn empty_insights_returns_empty_list() {
        let report = AnalyticsReport::default();
        assert!(build_insight_items(&report, DashboardLang::Th, false).is_empty());
        assert!(build_insight_items(&report, DashboardLang::En, true).is_empty());
    }
}
