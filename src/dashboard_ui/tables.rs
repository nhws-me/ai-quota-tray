//! Middle 2-column ranked bar cards (`Usage by Project` / `Usage by Model`)
//! and bottom `Conversations Explorer` table with search, sort, and privacy masking.

use egui::{
    Align, Color32, ComboBox, CornerRadius, Frame, Grid, Layout, Margin, Rect, RichText, Sense,
    Stroke, TextEdit, Ui, Vec2,
};

use crate::analytics::{AnalyticsFilter, AnalyticsReport, BreakdownRow, ConversationSummaryRow};
use crate::theme::{HEX_BAR_BG, HEX_BORDER, HEX_MUTED, HEX_ORANGE, HEX_TEXT, HEX_YELLOW};

use super::export::{chat_display_label, format_local_datetime, project_display_label};
use super::widgets::{
    card_frame, format_pct, format_tokens_compact, format_usd, hex_color, HEX_CARD_ELEVATED,
    HEX_SERIES_CACHE, HEX_SERIES_UNCACHED,
};

/// Sort key for the Conversations Explorer table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationSort {
    Tokens,
    Cost,
    Date,
}

impl ConversationSort {
    pub fn label(self) -> &'static str {
        match self {
            Self::Tokens => "Tokens",
            Self::Cost => "Est. $",
            Self::Date => "Date",
        }
    }
}

/// Render the 2-column ranked horizontal bar section: `Usage by Project` & `Usage by Model`.
/// Returns `true` when the user clicks a project row to toggle the Project filter.
pub(crate) fn render_breakdown_section(
    ui: &mut Ui,
    report: &AnalyticsReport,
    filter: &mut AnalyticsFilter,
    privacy_mode: bool,
) -> bool {
    let gap = 12.0;
    let avail_w = ui.available_width();
    let mut filter_changed = false;

    if avail_w >= 680.0 {
        let col_w = ((avail_w - gap) * 0.5).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(
                Vec2::new(col_w, 0.0),
                Layout::top_down(Align::LEFT),
                |ui| {
                    filter_changed |= render_project_breakdown_card(ui, report, filter, privacy_mode);
                },
            );
            ui.allocate_ui_with_layout(
                Vec2::new(avail_w - gap - col_w, 0.0),
                Layout::top_down(Align::LEFT),
                |ui| {
                    render_model_breakdown_card(ui, report);
                },
            );
        });
    } else {
        filter_changed |= render_project_breakdown_card(ui, report, filter, privacy_mode);
        ui.add_space(gap);
        render_model_breakdown_card(ui, report);
    }

    filter_changed
}

fn render_project_breakdown_card(
    ui: &mut Ui,
    report: &AnalyticsReport,
    filter: &mut AnalyticsFilter,
    privacy_mode: bool,
) -> bool {
    let mut changed = false;
    let rows = &report.by_project;
    let max_tokens = rows.iter().map(|r| r.totals.total_tokens()).max().unwrap_or(1).max(1);

    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new("Usage by Project").size(13.5).strong().color(hex_color(HEX_TEXT)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let hint = if filter.project.is_some() { "Click active to clear" } else { "Click row to filter" };
                ui.label(RichText::new(hint).size(11.0).color(hex_color(HEX_MUTED)));
            });
        });
        ui.add_space(8.0);

        if rows.is_empty() {
            ui.label(RichText::new("No project usage in this range.").size(12.0).color(hex_color(HEX_MUTED)));
            return;
        }

        for row in rows.iter().take(8) {
            let label = project_display_label(&row.key, report, privacy_mode);
            let is_selected = filter.project.as_deref() == Some(row.key.as_str());
            if render_ranked_bar_row(ui, &label, row, max_tokens, hex_color(HEX_SERIES_UNCACHED), is_selected, true) {
                filter.project = if is_selected { None } else { Some(row.key.clone()) };
                changed = true;
            }
            ui.add_space(5.0);
        }
    });

    changed
}

fn render_model_breakdown_card(ui: &mut Ui, report: &AnalyticsReport) {
    let rows = &report.by_model;
    let max_tokens = rows.iter().map(|r| r.totals.total_tokens()).max().unwrap_or(1).max(1);

    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(RichText::new("Usage by Model").size(13.5).strong().color(hex_color(HEX_TEXT)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("{} models", rows.len())).size(11.0).color(hex_color(HEX_MUTED)));
            });
        });
        ui.add_space(8.0);

        if rows.is_empty() {
            ui.label(RichText::new("No model usage in this range.").size(12.0).color(hex_color(HEX_MUTED)));
            return;
        }

        for row in rows.iter().take(8) {
            let _ = render_ranked_bar_row(ui, &row.label, row, max_tokens, hex_color(HEX_SERIES_CACHE), false, false);
            ui.add_space(5.0);
        }
    });
}

fn render_ranked_bar_row(
    ui: &mut Ui,
    display_label: &str,
    row: &BreakdownRow,
    max_tokens: u64,
    bar_color: Color32,
    selected: bool,
    clickable: bool,
) -> bool {
    let text = hex_color(HEX_TEXT);
    let muted = hex_color(HEX_MUTED);
    let border = if selected {
        hex_color(HEX_ORANGE)
    } else {
        Color32::TRANSPARENT
    };
    let bg = if selected {
        hex_color(HEX_CARD_ELEVATED)
    } else {
        Color32::TRANSPARENT
    };

    let total = row.totals.total_tokens();
    let ratio = (total as f32 / max_tokens.max(1) as f32).clamp(0.0, 1.0);
    let frame = Frame::NONE
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(6, 5));

    let resp = frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(truncate_label(display_label, 28))
                        .size(12.0)
                        .strong()
                        .color(if selected { hex_color(HEX_ORANGE) } else { text }),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(
                        RichText::new(format!("~{}", format_usd(row.totals.estimated_cost_usd)))
                            .size(11.5)
                            .color(hex_color(HEX_YELLOW)),
                    );
                    ui.label(
                        RichText::new(format!("Cache {}", format_pct(row.totals.cache_hit_ratio())))
                            .size(11.0)
                            .color(muted),
                    );
                    ui.label(
                        RichText::new(format_tokens_compact(total))
                            .size(11.5)
                            .strong()
                            .color(text),
                    );
                });
            });
            ui.add_space(4.0);
            let bar_w = ui.available_width().max(40.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 6.0), Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(rect, CornerRadius::same(3), hex_color(HEX_BAR_BG));
            let fill_w = (rect.width() * ratio).max(if total > 0 { 4.0 } else { 0.0 });
            let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
            painter.rect_filled(
                fill_rect,
                CornerRadius::same(3),
                if selected { hex_color(HEX_ORANGE) } else { bar_color },
            );
        })
        .response;

    if clickable {
        let click_resp = ui.interact(resp.rect, ui.id().with(("proj_bar", &row.key)), Sense::click());
        if click_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            ui.painter().rect_stroke(
                resp.rect,
                CornerRadius::same(6),
                Stroke::new(1.0_f32, hex_color(HEX_BORDER)),
                egui::StrokeKind::Inside,
            );
        }
        click_resp.clicked()
    } else {
        false
    }
}

/// Filter and sort conversations using the active search query and sort key.
/// When `privacy_mode` is enabled, search matches against masked display labels
/// so raw private names cannot be probed or leaked.
pub fn filter_and_sort_conversations<'a>(
    report: &'a AnalyticsReport,
    search_query: &str,
    sort_by: ConversationSort,
    privacy_mode: bool,
) -> Vec<(usize, &'a ConversationSummaryRow)> {
    let needle = search_query.trim().to_lowercase();
    let mut rows: Vec<(usize, &'a ConversationSummaryRow)> = report
        .conversations
        .iter()
        .enumerate()
        .filter(|(idx, row)| {
            if needle.is_empty() {
                return true;
            }
            let title = chat_display_label(&row.title, privacy_mode, *idx).to_lowercase();
            let proj = project_display_label(&row.project, report, privacy_mode).to_lowercase();
            let model = row.primary_model.to_lowercase();
            title.contains(&needle) || proj.contains(&needle) || model.contains(&needle)
        })
        .collect();

    rows.sort_by(|(_, a), (_, b)| match sort_by {
        ConversationSort::Tokens => b.totals.total_tokens().cmp(&a.totals.total_tokens()),
        ConversationSort::Cost => b
            .totals
            .estimated_cost_usd
            .partial_cmp(&a.totals.estimated_cost_usd)
            .unwrap_or(std::cmp::Ordering::Equal),
        ConversationSort::Date => b.last_activity_secs.cmp(&a.last_activity_secs),
    });

    rows
}

/// Render the bottom `Conversations Explorer` card with search box, sort dropdown, and data grid.
pub(crate) fn render_conversations_explorer(
    ui: &mut Ui,
    report: &AnalyticsReport,
    search_query: &mut String,
    sort_by: &mut ConversationSort,
    privacy_mode: bool,
) {
    let text = hex_color(HEX_TEXT);
    let muted = hex_color(HEX_MUTED);
    let rows = filter_and_sort_conversations(report, search_query, *sort_by, privacy_mode);

    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Conversations Explorer")
                    .size(13.5)
                    .strong()
                    .color(text),
            );
            ui.label(
                RichText::new(format!("({} shown)", rows.len()))
                    .size(11.5)
                    .color(muted),
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;

                ComboBox::from_id_salt("conversations_sort_select")
                    .width(96.0)
                    .selected_text(sort_by.label())
                    .show_ui(ui, |ui| {
                        for opt in [
                            ConversationSort::Tokens,
                            ConversationSort::Cost,
                            ConversationSort::Date,
                        ] {
                            ui.selectable_value(sort_by, opt, opt.label());
                        }
                    });
                ui.label(RichText::new("Sort").size(11.5).color(muted));

                let search_edit = TextEdit::singleline(search_query)
                    .hint_text("Search chat, project, model...")
                    .desired_width(210.0);
                ui.add(search_edit);
            });
        });

        ui.add_space(10.0);

        if rows.is_empty() {
            ui.label(
                RichText::new("No conversations match the current filter.")
                    .size(12.0)
                    .color(muted),
            );
            return;
        }

        Grid::new("conversations_explorer_grid")
            .num_columns(6)
            .spacing([12.0, 6.0])
            .striped(true)
            .show(ui, |ui| {
                for header in ["Conversation", "Project", "Model", "Tokens", "Cache%", "Est. $"] {
                    ui.label(RichText::new(header).size(11.5).strong().color(muted));
                }
                ui.end_row();

                for (orig_idx, row) in rows.iter().take(60) {
                    let chat_label = chat_display_label(&row.title, privacy_mode, *orig_idx);
                    let proj_label = project_display_label(&row.project, report, privacy_mode);
                    let date_tip = format_local_datetime(row.last_activity_secs);

                    ui.label(
                        RichText::new(truncate_label(&chat_label, 38))
                            .size(12.0)
                            .color(text),
                    )
                    .on_hover_text(format!("{chat_label}\nLast active: {date_tip}"));

                    ui.label(
                        RichText::new(truncate_label(&proj_label, 20))
                            .size(11.5)
                            .color(muted),
                    );
                    ui.label(
                        RichText::new(truncate_label(&row.primary_model, 20))
                            .size(11.5)
                            .color(muted),
                    );
                    ui.label(
                        RichText::new(format_tokens_compact(row.totals.total_tokens()))
                            .size(11.5)
                            .strong()
                            .color(text),
                    );
                    ui.label(
                        RichText::new(format_pct(row.totals.cache_hit_ratio()))
                            .size(11.5)
                            .color(hex_color(HEX_SERIES_CACHE)),
                    );
                    ui.label(
                        RichText::new(format!("~{}", format_usd(row.totals.estimated_cost_usd)))
                            .size(11.5)
                            .color(hex_color(HEX_YELLOW)),
                    );
                    ui.end_row();
                }
            });

        if rows.len() > 60 {
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!(
                    "Showing top 60 of {} conversations. Use Search or Export CSV for all rows.",
                    rows.len()
                ))
                .size(11.0)
                .color(muted),
            );
        }
    });
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}
