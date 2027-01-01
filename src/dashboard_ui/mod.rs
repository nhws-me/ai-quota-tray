//! Token Usage Dashboard window (`egui`) — dark theme matching `src/theme.rs`,
//! English-only copy, interactive filters, 6 KPI cards, and custom charts.

pub mod charts;
pub mod kpi;
pub mod ring;
pub mod widgets;

use egui::{CentralPanel, Frame, Margin, ScrollArea, Vec2};

use crate::analytics::{AnalyticsFilter, AnalyticsReport};
use crate::theme::HEX_BG;

use charts::render_usage_timeline_card;
use kpi::render_kpi_section;
use ring::render_token_composition_card;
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
    pub privacy_mode: bool,
    pub is_loading: bool,
    pub last_updated: Option<String>,
    pub export_status: Option<String>,
}

impl Default for DashboardState {
    fn default() -> Self {
        Self {
            filter: AnalyticsFilter::default(),
            granularity: TimelineGranularity::Daily,
            privacy_mode: false,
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
            &mut self.privacy_mode,
            self.is_loading,
            self.last_updated.as_deref(),
            self.export_status.as_deref(),
        );

        ui.add_space(12.0);
        let filter_changed =
            render_filter_bar(ui, &mut self.filter, report, self.privacy_mode);
        if filter_changed && action == DashboardAction::None {
            action = DashboardAction::FilterChanged;
        }

        ui.add_space(14.0);

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                render_kpi_section(ui, &report.totals, report.conversations.len());

                ui.add_space(14.0);

                // Charts Row: Usage Timeline (left ~62%) + Token Composition (right ~38%)
                let gap = 12.0;
                let avail_w = ui.available_width();
                if avail_w >= 680.0 {
                    let left_w = ((avail_w - gap) * 0.62).floor();
                    let right_w = (avail_w - gap - left_w).max(240.0);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        ui.allocate_ui(Vec2::new(left_w, 0.0), |ui| {
                            render_usage_timeline_card(ui, report, &mut self.granularity);
                        });
                        ui.allocate_ui(Vec2::new(right_w, 0.0), |ui| {
                            render_token_composition_card(ui, &report.totals);
                        });
                    });
                } else {
                    render_usage_timeline_card(ui, report, &mut self.granularity);
                    ui.add_space(gap);
                    render_token_composition_card(ui, &report.totals);
                }

                ui.add_space(12.0);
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
}
