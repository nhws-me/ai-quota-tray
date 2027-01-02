//! Actionable token-saving insights computed from real usage data.
//!
//! Analyzes three areas:
//! 1. Bloated conversations (tokens >= 2.5x average, or high `request_count`).
//! 2. Low prompt cache-hit ratio (< 60%) with estimated missed `$` savings.
//! 3. Top cost-share model and project.

use crate::analytics::pricing::pricing_for_model;
use crate::analytics::{BreakdownRow, ConversationSummaryRow, TokenTotals};

pub const BLOAT_TOKEN_RATIO_THRESHOLD: f64 = 2.5;
pub const BLOAT_REQUEST_COUNT_THRESHOLD: u64 = 40;
pub const MIN_CONVERSATIONS_FOR_AVG: usize = 3;
pub const LOW_CACHE_HIT_THRESHOLD_PCT: f64 = 60.0;
pub const TARGET_CACHE_HIT_RATIO: f64 = 0.80;
pub const MIN_TOKENS_FOR_CACHE_INSIGHT: u64 = 10_000;
pub const MIN_MODEL_COST_SHARE_PCT: f64 = 30.0;
pub const MIN_PROJECT_COST_SHARE_PCT: f64 = 30.0;
pub const MAX_BLOATED_ITEMS: usize = 5;

/// Reason why a conversation is flagged as bloated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BloatReason {
    HighTokens,
    HighRequests,
    Both,
}

/// A single conversation flagged for unusually high token or request usage.
#[derive(Debug, Clone, PartialEq)]
pub struct BloatedConversation {
    pub conversation_id: String,
    pub title: String,
    pub project: String,
    pub total_tokens: u64,
    pub request_count: u64,
    pub estimated_cost_usd: f64,
    pub ratio_vs_avg: f64,
    pub reason: BloatReason,
}

/// Low prompt cache-hit finding with an estimate of missed USD savings.
#[derive(Debug, Clone, PartialEq)]
pub struct CacheHitInsight {
    pub cache_hit_pct: f64,
    pub threshold_pct: f64,
    pub missed_savings_usd: f64,
    pub input_tokens: u64,
    pub cache_read_tokens: u64,
}

/// Highest budget-share model or project summary.
#[derive(Debug, Clone, PartialEq)]
pub struct TopSpendInsight {
    pub key: String,
    pub label: String,
    pub estimated_cost_usd: f64,
    pub share_pct: f64,
    pub total_tokens: u64,
    pub conversation_count: usize,
}

/// Combined actionable insights attached to an `AnalyticsReport`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnalyticsInsights {
    pub bloated_conversations: Vec<BloatedConversation>,
    pub bloated_count: usize,
    pub avg_conversation_tokens: u64,
    pub low_cache_hit: Option<CacheHitInsight>,
    pub top_model: Option<TopSpendInsight>,
    pub top_project: Option<TopSpendInsight>,
}

/// Compute actionable insights from already-aggregated report slices.
pub fn compute_insights(
    totals: &TokenTotals,
    conversations: &[ConversationSummaryRow],
    by_model: &[BreakdownRow],
    by_project: &[BreakdownRow],
) -> AnalyticsInsights {
    let (avg_tokens, bloated_all) = detect_bloated_conversations(conversations);
    let bloated_count = bloated_all.len();
    let bloated_conversations = bloated_all.into_iter().take(MAX_BLOATED_ITEMS).collect();

    let low_cache_hit = detect_low_cache_hit(totals, by_model);
    let top_model = top_spend_item(by_model, totals.estimated_cost_usd, MIN_MODEL_COST_SHARE_PCT);
    let top_project = top_spend_item(
        by_project,
        totals.estimated_cost_usd,
        MIN_PROJECT_COST_SHARE_PCT,
    );

    AnalyticsInsights {
        bloated_conversations,
        bloated_count,
        avg_conversation_tokens: avg_tokens,
        low_cache_hit,
        top_model,
        top_project,
    }
}

/// Return the number of bloated conversations in a given slice (used for today's Popup alert).
pub fn count_bloated_today(
    today_conversations: &[ConversationSummaryRow],
    baseline_avg_tokens: u64,
) -> usize {
    if today_conversations.is_empty() {
        return 0;
    }

    let avg = if baseline_avg_tokens > 0 {
        baseline_avg_tokens as f64
    } else if today_conversations.len() >= MIN_CONVERSATIONS_FOR_AVG {
        let sum: u64 = today_conversations
            .iter()
            .map(|c| c.totals.total_tokens())
            .sum();
        sum as f64 / today_conversations.len() as f64
    } else {
        0.0
    };

    today_conversations
        .iter()
        .filter(|c| is_bloated_conversation(c, avg, avg > 0.0).is_some())
        .count()
}

/// Detect conversations with tokens >= 2.5x average or high request count.
pub fn detect_bloated_conversations(
    conversations: &[ConversationSummaryRow],
) -> (u64, Vec<BloatedConversation>) {
    if conversations.is_empty() {
        return (0, Vec::new());
    }

    let sum_tokens: u64 = conversations.iter().map(|c| c.totals.total_tokens()).sum();
    let avg_f = sum_tokens as f64 / conversations.len() as f64;
    let avg_u64 = avg_f.round() as u64;
    let use_token_ratio = conversations.len() >= MIN_CONVERSATIONS_FOR_AVG && avg_f > 0.0;

    let mut flagged = Vec::new();
    for c in conversations {
        if let Some((reason, ratio)) = is_bloated_conversation(c, avg_f, use_token_ratio) {
            flagged.push(BloatedConversation {
                conversation_id: c.conversation_id.clone(),
                title: c.title.clone(),
                project: c.project.clone(),
                total_tokens: c.totals.total_tokens(),
                request_count: c.totals.request_count,
                estimated_cost_usd: c.totals.estimated_cost_usd,
                ratio_vs_avg: ratio,
                reason,
            });
        }
    }

    flagged.sort_by(|a, b| {
        b.total_tokens
            .cmp(&a.total_tokens)
            .then_with(|| b.request_count.cmp(&a.request_count))
    });

    (avg_u64, flagged)
}

fn is_bloated_conversation(
    conv: &ConversationSummaryRow,
    avg_tokens: f64,
    use_token_ratio: bool,
) -> Option<(BloatReason, f64)> {
    let tokens = conv.totals.total_tokens();
    let ratio = if avg_tokens > 0.0 {
        tokens as f64 / avg_tokens
    } else {
        0.0
    };
    let high_tokens = use_token_ratio && ratio >= BLOAT_TOKEN_RATIO_THRESHOLD;
    let high_requests = conv.totals.request_count >= BLOAT_REQUEST_COUNT_THRESHOLD;

    match (high_tokens, high_requests) {
        (true, true) => Some((BloatReason::Both, ratio)),
        (true, false) => Some((BloatReason::HighTokens, ratio)),
        (false, true) => Some((BloatReason::HighRequests, ratio)),
        (false, false) => None,
    }
}

/// Detect low prompt cache-hit ratio (< 60%) and estimate missed USD savings
/// compared to a healthy 80% cache-hit target.
pub fn detect_low_cache_hit(
    totals: &TokenTotals,
    by_model: &[BreakdownRow],
) -> Option<CacheHitInsight> {
    let denom = totals.input_tokens.saturating_add(totals.cache_read_tokens);
    if denom < MIN_TOKENS_FOR_CACHE_INSIGHT {
        return None;
    }

    let hit_ratio = totals.cache_hit_ratio();
    let hit_pct = hit_ratio * 100.0;
    if hit_pct >= LOW_CACHE_HIT_THRESHOLD_PCT {
        return None;
    }

    let mut missed_usd = 0.0_f64;
    if !by_model.is_empty() {
        for row in by_model {
            let p = pricing_for_model(&row.key);
            let m_denom = row
                .totals
                .input_tokens
                .saturating_add(row.totals.cache_read_tokens);
            if m_denom == 0 {
                continue;
            }
            let target_cached = (m_denom as f64) * TARGET_CACHE_HIT_RATIO;
            let extra_cached = (target_cached - row.totals.cache_read_tokens as f64).max(0.0);
            let savings_per_token = (p.input_per_m - p.cache_read_per_m).max(0.0) / 1_000_000.0;
            missed_usd += extra_cached * savings_per_token;
        }
    } else {
        // Fallback rate if no model breakdown is provided.
        let p = pricing_for_model("gemini-pro");
        let target_cached = (denom as f64) * TARGET_CACHE_HIT_RATIO;
        let extra_cached = (target_cached - totals.cache_read_tokens as f64).max(0.0);
        let savings_per_token = (p.input_per_m - p.cache_read_per_m).max(0.0) / 1_000_000.0;
        missed_usd = extra_cached * savings_per_token;
    }

    Some(CacheHitInsight {
        cache_hit_pct: hit_pct,
        threshold_pct: LOW_CACHE_HIT_THRESHOLD_PCT,
        missed_savings_usd: missed_usd,
        input_tokens: totals.input_tokens,
        cache_read_tokens: totals.cache_read_tokens,
    })
}

fn top_spend_item(
    rows: &[BreakdownRow],
    total_cost_usd: f64,
    min_share_pct: f64,
) -> Option<TopSpendInsight> {
    if total_cost_usd <= 0.0 || rows.is_empty() {
        return None;
    }
    let top = rows.iter().max_by(|a, b| {
        a.totals
            .estimated_cost_usd
            .partial_cmp(&b.totals.estimated_cost_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
    })?;

    let share_pct = (top.totals.estimated_cost_usd / total_cost_usd) * 100.0;
    if share_pct < min_share_pct {
        return None;
    }

    Some(TopSpendInsight {
        key: top.key.clone(),
        label: top.label.clone(),
        estimated_cost_usd: top.totals.estimated_cost_usd,
        share_pct,
        total_tokens: top.totals.total_tokens(),
        conversation_count: top.conversation_count,
    })
}
