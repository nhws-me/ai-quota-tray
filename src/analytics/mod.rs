//! Analytics aggregation, filtering, and summary structures for the Token Dashboard
//! and the Popup one-line summary bar.

pub mod insights;
pub mod pricing;
pub mod proto;
pub mod readers;
pub mod scanner;
pub mod worker;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, Local, TimeZone};

use insights::{compute_insights, count_bloated_today, AnalyticsInsights};
use pricing::calculate_step_cost;
use proto::display_model_name;
use scanner::{ConversationMeta, ScanResult, UsageEvent};

const UNCATEGORIZED_PROJECT: &str = "Uncategorized";
pub(crate) const SECONDS_PER_DAY: i64 = 86_400;

/// Time range filter for Dashboard views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeRange {
    AllTime,
    Last30Days,
    Last7Days,
    Today,
}

/// Active filter selection for building an `AnalyticsReport`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalyticsFilter {
    pub range: TimeRange,
    pub project: Option<String>,
    pub model: Option<String>,
}

impl Default for AnalyticsFilter {
    fn default() -> Self {
        Self {
            range: TimeRange::AllTime,
            project: None,
            model: None,
        }
    }
}

/// Aggregated token counts and reference API cost metrics.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TokenTotals {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub thought_tokens: u64,
    pub request_count: u64,
    pub estimated_cost_usd: f64,
    pub cache_savings_usd: f64,
}

impl TokenTotals {
    pub fn total_tokens(&self) -> u64 {
        self.input_tokens
            .saturating_add(self.output_tokens)
            .saturating_add(self.cache_read_tokens)
            .saturating_add(self.cache_write_tokens)
    }

    /// Cache hit ratio in `0.0..=1.0` (`cache_read / (input + cache_read)`).
    pub fn cache_hit_ratio(&self) -> f64 {
        let denom = self.input_tokens.saturating_add(self.cache_read_tokens);
        if denom == 0 {
            0.0
        } else {
            self.cache_read_tokens as f64 / denom as f64
        }
    }

    pub fn add_event(&mut self, ev: &UsageEvent) {
        let cost = calculate_step_cost(
            &ev.model,
            ev.input_tokens,
            ev.output_tokens,
            ev.cache_read_tokens,
            ev.cache_write_tokens,
        );
        self.input_tokens = self.input_tokens.saturating_add(ev.input_tokens);
        self.output_tokens = self.output_tokens.saturating_add(ev.output_tokens);
        self.cache_read_tokens = self.cache_read_tokens.saturating_add(ev.cache_read_tokens);
        self.cache_write_tokens = self
            .cache_write_tokens
            .saturating_add(ev.cache_write_tokens);
        self.thought_tokens = self.thought_tokens.saturating_add(ev.thought_tokens);
        self.request_count = self.request_count.saturating_add(1);
        self.estimated_cost_usd += cost.estimated_cost_usd;
        self.cache_savings_usd += cost.cache_savings_usd;
    }
}

/// Compact summary for the Popup one-line bar (`Today: XX.XM (~$X.XX) · Cache XX%`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TodaySummary {
    pub total_tokens: u64,
    pub estimated_cost_usd: f64,
    pub cache_savings_usd: f64,
    pub cache_hit_pct: f64,
    pub request_count: u64,
    pub bloated_chats_today: usize,
}

/// Daily or monthly time-series bucket.
#[derive(Debug, Clone, PartialEq)]
pub struct TimeBucket {
    pub label: String,
    pub totals: TokenTotals,
}

/// Ranked breakdown row for Project or Model sections.
#[derive(Debug, Clone, PartialEq)]
pub struct BreakdownRow {
    pub key: String,
    pub label: String,
    pub totals: TokenTotals,
    pub conversation_count: usize,
}

/// Per-conversation summary row for the Conversations Explorer table.
#[derive(Debug, Clone, PartialEq)]
pub struct ConversationSummaryRow {
    pub conversation_id: String,
    pub title: String,
    pub project: String,
    pub primary_model: String,
    pub last_activity_secs: i64,
    pub totals: TokenTotals,
}

/// Full filtered report ready for Dashboard rendering.
#[derive(Debug, Clone, Default)]
pub struct AnalyticsReport {
    pub totals: TokenTotals,
    pub today: TodaySummary,
    pub daily: Vec<TimeBucket>,
    pub monthly: Vec<TimeBucket>,
    pub by_project: Vec<BreakdownRow>,
    pub by_model: Vec<BreakdownRow>,
    pub conversations: Vec<ConversationSummaryRow>,
    pub available_projects: Vec<String>,
    pub available_models: Vec<String>,
    pub insights: AnalyticsInsights,
}

/// In-memory dataset produced by `AnalyticsScanner::scan`.
#[derive(Debug, Clone, Default)]
pub struct AnalyticsDataset {
    pub events: Vec<UsageEvent>,
    pub metadata: HashMap<String, ConversationMeta>,
}

impl AnalyticsDataset {
    pub fn from_scan(scan: ScanResult) -> Self {
        Self {
            events: scan.events,
            metadata: scan.metadata,
        }
    }

    fn project_for(&self, conversation_id: &str) -> String {
        self.metadata
            .get(conversation_id)
            .map(|m| m.project_name.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or(UNCATEGORIZED_PROJECT)
            .to_string()
    }

    fn title_for(&self, conversation_id: &str) -> String {
        self.metadata
            .get(conversation_id)
            .map(|m| m.title.trim())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                let short: String = conversation_id.chars().take(8).collect();
                format!("Session {short}")
            })
    }

    /// Compute today's unfiltered summary (in local calendar day) for the Popup bar.
    pub fn today_summary(&self, now_secs: i64) -> TodaySummary {
        let start = local_start_of_day(now_secs);
        let mut totals = TokenTotals::default();
        let mut all_conv_tokens: HashMap<&str, u64> = HashMap::new();
        let mut today_conv_map: HashMap<&str, TokenTotals> = HashMap::new();

        for ev in &self.events {
            let cid = ev.conversation_id.as_str();
            let ev_tokens = ev
                .input_tokens
                .saturating_add(ev.output_tokens)
                .saturating_add(ev.cache_read_tokens)
                .saturating_add(ev.cache_write_tokens);
            *all_conv_tokens.entry(cid).or_insert(0) += ev_tokens;

            if ev.timestamp_secs >= start {
                totals.add_event(ev);
                today_conv_map.entry(cid).or_default().add_event(ev);
            }
        }

        let baseline_avg_tokens = if all_conv_tokens.len() >= insights::MIN_CONVERSATIONS_FOR_AVG {
            let sum: u64 = all_conv_tokens.values().sum();
            (sum as f64 / all_conv_tokens.len() as f64).round() as u64
        } else {
            0
        };

        let today_conversations: Vec<ConversationSummaryRow> = today_conv_map
            .into_iter()
            .map(|(cid, conv_totals)| ConversationSummaryRow {
                conversation_id: cid.to_string(),
                title: self.title_for(cid),
                project: self.project_for(cid),
                primary_model: String::new(),
                last_activity_secs: now_secs,
                totals: conv_totals,
            })
            .collect();
        let bloated_chats_today = count_bloated_today(&today_conversations, baseline_avg_tokens);

        TodaySummary {
            total_tokens: totals.total_tokens(),
            estimated_cost_usd: totals.estimated_cost_usd,
            cache_savings_usd: totals.cache_savings_usd,
            cache_hit_pct: totals.cache_hit_ratio() * 100.0,
            request_count: totals.request_count,
            bloated_chats_today,
        }
    }

    /// Build a filtered `AnalyticsReport` for the Dashboard.
    pub fn build_report(&self, filter: &AnalyticsFilter, now_secs: i64) -> AnalyticsReport {
        let cutoff = match filter.range {
            TimeRange::AllTime => i64::MIN,
            TimeRange::Last30Days => now_secs.saturating_sub(30 * SECONDS_PER_DAY),
            TimeRange::Last7Days => now_secs.saturating_sub(7 * SECONDS_PER_DAY),
            TimeRange::Today => local_start_of_day(now_secs),
        };

        let mut available_projects_set = HashSet::new();
        let mut available_models_set = HashSet::new();

        let mut totals = TokenTotals::default();
        let mut daily_map: BTreeMap<String, TokenTotals> = BTreeMap::new();
        let mut monthly_map: BTreeMap<String, TokenTotals> = BTreeMap::new();
        let mut proj_map: HashMap<String, (TokenTotals, HashSet<String>)> = HashMap::new();
        let mut model_map: HashMap<String, (TokenTotals, HashSet<String>)> = HashMap::new();
        let mut conv_map: HashMap<String, (TokenTotals, i64, HashMap<String, u64>)> =
            HashMap::new();

        for ev in &self.events {
            let proj = self.project_for(&ev.conversation_id);
            available_projects_set.insert(proj.clone());
            available_models_set.insert(ev.model.clone());

            if ev.timestamp_secs < cutoff {
                continue;
            }
            if let Some(ref wanted_proj) = filter.project {
                if &proj != wanted_proj {
                    continue;
                }
            }
            if let Some(ref wanted_model) = filter.model {
                if &ev.model != wanted_model {
                    continue;
                }
            }

            totals.add_event(ev);

            let (day_key, month_key) = local_day_and_month(ev.timestamp_secs);
            daily_map.entry(day_key).or_default().add_event(ev);
            monthly_map.entry(month_key).or_default().add_event(ev);

            let p_entry = proj_map.entry(proj).or_default();
            p_entry.0.add_event(ev);
            p_entry.1.insert(ev.conversation_id.clone());

            let m_entry = model_map.entry(ev.model.clone()).or_default();
            m_entry.0.add_event(ev);
            m_entry.1.insert(ev.conversation_id.clone());

            let c_entry = conv_map
                .entry(ev.conversation_id.clone())
                .or_insert_with(|| (TokenTotals::default(), ev.timestamp_secs, HashMap::new()));
            c_entry.0.add_event(ev);
            if ev.timestamp_secs > c_entry.1 {
                c_entry.1 = ev.timestamp_secs;
            }
            *c_entry.2.entry(ev.model.clone()).or_insert(0) += ev.input_tokens
                + ev.output_tokens
                + ev.cache_read_tokens
                + ev.cache_write_tokens;
        }

        let daily = daily_map
            .into_iter()
            .map(|(label, totals)| TimeBucket { label, totals })
            .collect();
        let monthly = monthly_map
            .into_iter()
            .map(|(label, totals)| TimeBucket { label, totals })
            .collect();

        let mut by_project: Vec<BreakdownRow> = proj_map
            .into_iter()
            .map(|(key, (totals, cids))| BreakdownRow {
                label: key.clone(),
                key,
                totals,
                conversation_count: cids.len(),
            })
            .collect();
        by_project.sort_by(|a, b| b.totals.total_tokens().cmp(&a.totals.total_tokens()));

        let mut by_model: Vec<BreakdownRow> = model_map
            .into_iter()
            .map(|(key, (totals, cids))| BreakdownRow {
                label: display_model_name(&key),
                key,
                totals,
                conversation_count: cids.len(),
            })
            .collect();
        by_model.sort_by(|a, b| b.totals.total_tokens().cmp(&a.totals.total_tokens()));

        let mut conversations: Vec<ConversationSummaryRow> = conv_map
            .into_iter()
            .map(|(cid, (totals, last_ts, model_weights))| {
                let primary_model = model_weights
                    .into_iter()
                    .max_by_key(|(_, w)| *w)
                    .map(|(m, _)| display_model_name(&m))
                    .unwrap_or_else(|| "Unknown".to_string());
                ConversationSummaryRow {
                    title: self.title_for(&cid),
                    project: self.project_for(&cid),
                    conversation_id: cid,
                    primary_model,
                    last_activity_secs: last_ts,
                    totals,
                }
            })
            .collect();
        conversations.sort_by(|a, b| b.last_activity_secs.cmp(&a.last_activity_secs));

        let mut available_projects: Vec<String> = available_projects_set.into_iter().collect();
        available_projects.sort();
        let mut available_models: Vec<String> = available_models_set.into_iter().collect();
        available_models.sort();

        let insights = compute_insights(&totals, &conversations, &by_model, &by_project);

        AnalyticsReport {
            totals,
            today: self.today_summary(now_secs),
            daily,
            monthly,
            by_project,
            by_model,
            conversations,
            available_projects,
            available_models,
            insights,
        }
    }
}

fn local_start_of_day(now_secs: i64) -> i64 {
    let Some(dt) = Local.timestamp_opt(now_secs, 0).single() else {
        return now_secs.saturating_sub(SECONDS_PER_DAY);
    };
    let date = dt.date_naive();
    let naive_midnight = date.and_hms_opt(0, 0, 0).unwrap();
    Local
        .from_local_datetime(&naive_midnight)
        .earliest()
        .map(|d| d.timestamp())
        .unwrap_or_else(|| now_secs.saturating_sub(SECONDS_PER_DAY))
}

fn local_day_and_month(ts_secs: i64) -> (String, String) {
    let dt: DateTime<Local> = Local
        .timestamp_opt(ts_secs, 0)
        .single()
        .unwrap_or_else(Local::now);
    (
        dt.format("%Y-%m-%d").to_string(),
        dt.format("%Y-%m").to_string(),
    )
}
