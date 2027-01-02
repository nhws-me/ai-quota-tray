//! Token Usage Dashboard window (`egui`) — dark theme matching `src/theme.rs`,
//! TH/EN i18n, Actionable Insights, interactive filters, 6 KPI cards, and custom charts.

pub mod charts;
pub mod export;
pub mod i18n;
pub mod insights_card;
pub mod kpi;
pub mod ring;
pub mod tables;
pub mod widgets;

use egui::{Align, CentralPanel, Frame, Layout, Margin, ScrollArea, Vec2};

use crate::analytics::{AnalyticsFilter, AnalyticsReport};
use crate::theme::HEX_BG;

use charts::render_usage_timeline_card;
use export::{export_report_csv_to_downloads, format_export_success, render_disclaimer_footer};
use i18n::{strings, DashboardLang};
use insights_card::render_insights_card;
use kpi::render_kpi_section;
use ring::render_token_composition_card;
use tables::{render_breakdown_section, render_conversations_explorer, ConversationSort};
use widgets::{apply_dashboard_visuals, hex_color, render_filter_bar, render_header_bar};

pub const DASHBOARD_WIDTH: f32 = 1040.0;
pub const DASHBOARD_HEIGHT: f32 = 720.0;

/// User-triggered actions emitted by `DashboardState::show`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DashboardAction {
    None,
    Refresh,
    ExportCsv,
    FilterChanged,
}

/// Time aggregation granularity for the Usage Timeline stacked bar chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineGranularity {
    Daily,
    Monthly,
}

/// Persistent UI state for the Token Usage Dashboard viewport.
#[derive(Debug, Clone)]
pub struct DashboardState {
    pub filter: AnalyticsFilter,
    pub granularity: TimelineGranularity,
    pub lang: DashboardLang,
    pub privacy_mode: bool,
    pub search_query: String,
    pub sort_by: ConversationSort,
    pub is_loading: bool,
    pub last_updated: Option<String>,
    pub export_status: Option<String>,
}

impl Default for DashboardState {
    fn default() -> Self {
        Self {
            filter: AnalyticsFilter::default(),
            granularity: TimelineGranularity::Daily,
            lang: DashboardLang::load_saved(),
            privacy_mode: false,
            search_query: String::new(),
            sort_by: ConversationSort::Tokens,
            is_loading: false,
            last_updated: None,
            export_status: None,
        }
    }
}

impl DashboardState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Render the full Token Usage Dashboard inside the current `egui::Context`.
    pub fn show(&mut self, ctx: &egui::Context, report: &AnalyticsReport) -> DashboardAction {
        apply_dashboard_visuals(ctx);

        let mut action = DashboardAction::None;
        let panel_frame = Frame::NONE
            .fill(hex_color(HEX_BG))
            .inner_margin(Margin::symmetric(20, 16));

        CentralPanel::default().frame(panel_frame).show(ctx, |ui| {
            action = self.render_contents(ui, report);
        });

        action
    }

    /// Render all dashboard sections inside a scrollable vertical container.
    pub fn render_contents(
        &mut self,
        ui: &mut egui::Ui,
        report: &AnalyticsReport,
    ) -> DashboardAction {
        let mut action = render_header_bar(
            ui,
            &mut self.lang,
            &mut self.privacy_mode,
            self.is_loading,
            self.last_updated.as_deref(),
            self.export_status.as_deref(),
        );

        let t = strings(self.lang);
        if action == DashboardAction::ExportCsv {
            match export_report_csv_to_downloads(report, self.privacy_mode) {
                Ok(path) => self.export_status = Some(format_export_success(&path, self.lang)),
                Err(err) => {
                    self.export_status = Some(format!("{} {err}", t.export_failed_prefix))
                }
            }
        }

        ui.add_space(12.0);
        let filter_changed =
            render_filter_bar(ui, &mut self.filter, report, self.privacy_mode, self.lang);
        if filter_changed && action == DashboardAction::None {
            action = DashboardAction::FilterChanged;
        }

        ui.add_space(14.0);

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some(jump_query) =
                    render_insights_card(ui, report, self.lang, self.privacy_mode)
                {
                    self.search_query = jump_query;
                }

                ui.add_space(12.0);

                render_kpi_section(ui, &report.totals, report.conversations.len(), self.lang);

                ui.add_space(14.0);

                // Charts Row: Usage Timeline (left ~62%) + Token Composition (right ~38%)
                let gap = 12.0;
                let avail_w = ui.available_width();
                if avail_w >= 680.0 {
                    let left_w = ((avail_w - gap) * 0.62).floor();
                    let right_w = (avail_w - gap - left_w).max(240.0);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.allocate_ui_with_layout(
                            Vec2::new(left_w, 0.0),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                render_usage_timeline_card(
                                    ui,
                                    report,
                                    &mut self.granularity,
                                    self.lang,
                                );
                            },
                        );
                        ui.allocate_ui_with_layout(
                            Vec2::new(right_w, 0.0),
                            Layout::top_down(Align::LEFT),
                            |ui| {
                                render_token_composition_card(ui, &report.totals, self.lang);
                            },
                        );
                    });
                } else {
                    render_usage_timeline_card(ui, report, &mut self.granularity, self.lang);
                    ui.add_space(gap);
                    render_token_composition_card(ui, &report.totals, self.lang);
                }

                ui.add_space(14.0);

                if render_breakdown_section(
                    ui,
                    report,
                    &mut self.filter,
                    self.privacy_mode,
                    self.lang,
                ) && action == DashboardAction::None
                {
                    action = DashboardAction::FilterChanged;
                }

                ui.add_space(14.0);

                render_conversations_explorer(
                    ui,
                    report,
                    &mut self.search_query,
                    &mut self.sort_by,
                    self.privacy_mode,
                    self.lang,
                );

                ui.add_space(10.0);
                render_disclaimer_footer(ui, self.lang);
                ui.add_space(8.0);
            });

        action
    }
}

#[cfg(test)]
mod tests {
    use super::widgets::{
        format_int_commas, format_pct, format_tokens_compact, format_usd, mask_if_private,
    };
    use super::*;
    use crate::analytics::TimeRange;

    #[test]
    fn default_dashboard_state_uses_all_time_and_daily_granularity() {
        let state = DashboardState::new();
        assert_eq!(state.filter.range, TimeRange::AllTime);
        assert_eq!(state.filter.project, None);
        assert_eq!(state.filter.model, None);
        assert_eq!(state.granularity, TimelineGranularity::Daily);
        assert!(!state.privacy_mode);
        assert!(!state.is_loading);
    }

    #[test]
    fn formatters_produce_readable_english_outputs() {
        assert_eq!(format_tokens_compact(0), "0");
        assert_eq!(format_tokens_compact(950), "950");
        assert_eq!(format_tokens_compact(12_450), "12.4K");
        assert_eq!(format_tokens_compact(3_850_000), "3.85M");
        assert_eq!(format_tokens_compact(1_250_000_000), "1.25B");

        assert_eq!(format_int_commas(0), "0");
        assert_eq!(format_int_commas(999), "999");
        assert_eq!(format_int_commas(12_345_678), "12,345,678");

        assert_eq!(format_usd(0.0), "$0.00");
        assert_eq!(format_usd(0.0025), "$0.0025");
        assert_eq!(format_usd(12.345), "$12.35");
        assert_eq!(format_usd(142.84), "$142.8");

        assert_eq!(format_pct(0.842), "84.2%");
        assert_eq!(format_pct(f64::NAN), "0.0%");
    }

    #[test]
    fn privacy_mask_hides_names_only_when_enabled() {
        assert_eq!(mask_if_private("my-secret-repo", false, "Project", 0), "my-secret-repo");
        assert_eq!(mask_if_private("my-secret-repo", true, "Project", 0), "Project #1");
        assert_eq!(mask_if_private("billing-app", true, "Project", 3), "Project #4");
    }

    fn sample_report() -> AnalyticsReport {
        use crate::analytics::{ConversationSummaryRow, TokenTotals};
        AnalyticsReport {
            available_projects: vec!["alpha-app".to_string(), "secret-client".to_string()],
            conversations: vec![
                ConversationSummaryRow {
                    conversation_id: "c1".to_string(),
                    title: "Fix \"billing\", retry logic".to_string(),
                    project: "secret-client".to_string(),
                    primary_model: "Gemini 2.5 Pro".to_string(),
                    last_activity_secs: 1_767_200_000,
                    totals: TokenTotals {
                        input_tokens: 1_000,
                        output_tokens: 500,
                        cache_read_tokens: 3_000,
                        cache_write_tokens: 0,
                        thought_tokens: 200,
                        request_count: 4,
                        estimated_cost_usd: 0.1234,
                        cache_savings_usd: 0.0500,
                    },
                },
                ConversationSummaryRow {
                    conversation_id: "c2".to_string(),
                    title: "Refactor navbar".to_string(),
                    project: "alpha-app".to_string(),
                    primary_model: "Claude 3.7 Sonnet".to_string(),
                    last_activity_secs: 1_767_300_000,
                    totals: TokenTotals {
                        input_tokens: 2_000,
                        output_tokens: 1_000,
                        cache_read_tokens: 6_000,
                        cache_write_tokens: 0,
                        thought_tokens: 100,
                        request_count: 2,
                        estimated_cost_usd: 0.0456,
                        cache_savings_usd: 0.0200,
                    },
                },
            ],
            ..AnalyticsReport::default()
        }
    }

    #[test]
    fn csv_escape_handles_commas_quotes_and_newlines() {
        use super::export::csv_escape;
        assert_eq!(csv_escape("plain"), "plain");
        assert_eq!(csv_escape("a,b"), "\"a,b\"");
        assert_eq!(csv_escape("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(csv_escape("line1\nline2"), "\"line1\nline2\"");
    }

    #[test]
    fn csv_export_respects_privacy_mode_and_writes_file() {
        use super::export::{build_conversations_csv, export_report_csv_to_dir};
        let report = sample_report();

        let plain = build_conversations_csv(&report, false);
        assert!(plain.starts_with("Conversation,Project,Model,"));
        assert!(plain.contains("\"Fix \"\"billing\"\", retry logic\",secret-client,Gemini 2.5 Pro"));
        assert!(plain.contains("Refactor navbar,alpha-app,Claude 3.7 Sonnet"));

        let masked = build_conversations_csv(&report, true);
        assert!(!masked.contains("secret-client"));
        assert!(!masked.contains("alpha-app"));
        assert!(!masked.contains("billing"));
        assert!(!masked.contains("Refactor navbar"));
        assert!(masked.contains("Chat #1,Project #2,Gemini 2.5 Pro"));
        assert!(masked.contains("Chat #2,Project #1,Claude 3.7 Sonnet"));

        let temp_dir = std::env::temp_dir().join(format!(
            "ai_quota_tray_csv_test_{}",
            std::process::id()
        ));
        let path = export_report_csv_to_dir(&report, true, &temp_dir).expect("export CSV");
        let saved = std::fs::read_to_string(&path).expect("read exported CSV");
        assert!(saved.starts_with('\u{FEFF}'));
        assert!(saved.contains("Chat #1,Project #2"));
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&temp_dir);
    }

    #[test]
    fn conversations_search_and_sort_respect_privacy_mode() {
        use super::tables::filter_and_sort_conversations;
        let report = sample_report();

        // Sort by Tokens -> c2 (9000) before c1 (4500)
        let by_tokens = filter_and_sort_conversations(&report, "", ConversationSort::Tokens, false);
        assert_eq!(by_tokens[0].1.conversation_id, "c2");
        assert_eq!(by_tokens[1].1.conversation_id, "c1");

        // Sort by Cost -> c1 (0.1234) before c2 (0.0456)
        let by_cost = filter_and_sort_conversations(&report, "", ConversationSort::Cost, false);
        assert_eq!(by_cost[0].1.conversation_id, "c1");

        // Sort by Date -> c2 (1_767_300_000) before c1 (1_767_200_000)
        let by_date = filter_and_sort_conversations(&report, "", ConversationSort::Date, false);
        assert_eq!(by_date[0].1.conversation_id, "c2");

        // Privacy mode prevents probing raw hidden project/chat names
        let leaked =
            filter_and_sort_conversations(&report, "secret-client", ConversationSort::Tokens, true);
        assert!(leaked.is_empty());

        let masked_hit =
            filter_and_sort_conversations(&report, "Project #2", ConversationSort::Tokens, true);
        assert_eq!(masked_hit.len(), 1);
        assert_eq!(masked_hit[0].1.conversation_id, "c1");
    }
}
