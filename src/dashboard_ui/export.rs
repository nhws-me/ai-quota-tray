//! CSV export helpers (Windows Downloads folder) and API-pricing disclaimer footer.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local, TimeZone};
use egui::{RichText, Ui};

use crate::analytics::{AnalyticsReport, ConversationSummaryRow};
use crate::theme::HEX_MUTED;

use super::i18n::{strings, DashboardLang};
use super::widgets::{hex_color, mask_if_private};

/// Disclaimer shown at the bottom of the Dashboard noting pricing is an estimate.
pub const API_PRICING_DISCLAIMER: &str =
    "Note: Cost figures are estimated API-equivalent values based on public token rates; actual subscription billing may differ.";

const CSV_HEADER: &str = "Conversation,Project,Model,Last Activity,Requests,Total Tokens,Input Tokens,Output Tokens,Cache Read Tokens,Cache Write Tokens,Thinking Tokens,Cache Hit %,Est. API USD,Cache Savings USD";

/// Resolve the display label for a project name, matching the filter dropdown index.
pub fn project_display_label(
    raw_project: &str,
    report: &AnalyticsReport,
    privacy_mode: bool,
) -> String {
    if !privacy_mode {
        return raw_project.to_string();
    }
    let idx = report
        .available_projects
        .iter()
        .position(|p| p == raw_project)
        .unwrap_or(0);
    mask_if_private(raw_project, true, "Project", idx)
}

/// Resolve the display label for a conversation title.
pub fn chat_display_label(raw_title: &str, privacy_mode: bool, row_index: usize) -> String {
    mask_if_private(raw_title, privacy_mode, "Chat", row_index)
}

/// Resolve the user's Windows `Downloads` directory.
pub fn windows_downloads_dir() -> Option<PathBuf> {
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        if !profile.is_empty() {
            return Some(PathBuf::from(profile).join("Downloads"));
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        if !home.is_empty() {
            return Some(PathBuf::from(home).join("Downloads"));
        }
    }
    None
}

/// RFC-4180 CSV field escaping.
pub fn csv_escape(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

/// Format a unix timestamp (seconds) as local `YYYY-MM-DD HH:MM`.
pub fn format_local_datetime(ts_secs: i64) -> String {
    if ts_secs <= 0 {
        return "-".to_string();
    }
    let dt: DateTime<Local> = Local
        .timestamp_opt(ts_secs, 0)
        .single()
        .unwrap_or_else(Local::now);
    dt.format("%Y-%m-%d %H:%M").to_string()
}

/// Serialize the currently filtered report conversations into UTF-8 CSV (without BOM).
pub fn build_conversations_csv(report: &AnalyticsReport, privacy_mode: bool) -> String {
    build_rows_csv(&report.conversations, report, privacy_mode)
}

/// Serialize an explicit slice of conversation rows into CSV.
pub fn build_rows_csv(
    rows: &[ConversationSummaryRow],
    report: &AnalyticsReport,
    privacy_mode: bool,
) -> String {
    let mut out = String::with_capacity(CSV_HEADER.len() + rows.len() * 128);
    out.push_str(CSV_HEADER);
    out.push('\n');

    for (idx, row) in rows.iter().enumerate() {
        let title = chat_display_label(&row.title, privacy_mode, idx);
        let project = project_display_label(&row.project, report, privacy_mode);
        let last_activity = format_local_datetime(row.last_activity_secs);
        let t = &row.totals;
        let cache_pct = format!("{:.1}", (t.cache_hit_ratio() * 100.0).clamp(0.0, 100.0));

        let fields = [
            csv_escape(&title),
            csv_escape(&project),
            csv_escape(&row.primary_model),
            csv_escape(&last_activity),
            t.request_count.to_string(),
            t.total_tokens().to_string(),
            t.input_tokens.to_string(),
            t.output_tokens.to_string(),
            t.cache_read_tokens.to_string(),
            t.cache_write_tokens.to_string(),
            t.thought_tokens.to_string(),
            cache_pct,
            format!("{:.4}", t.estimated_cost_usd.max(0.0)),
            format!("{:.4}", t.cache_savings_usd.max(0.0)),
        ];
        out.push_str(&fields.join(","));
        out.push('\n');
    }

    out
}

/// Write the filtered report CSV to `dir` with a timestamped filename.
pub fn export_report_csv_to_dir(
    report: &AnalyticsReport,
    privacy_mode: bool,
    dir: &Path,
) -> Result<PathBuf, String> {
    fs::create_dir_all(dir)
        .map_err(|e| format!("Failed to access export folder: {e}"))?;

    let stamp = Local::now().format("%Y%m%d-%H%M%S");
    let file_name = format!("agy-token-usage-{stamp}.csv");
    let target = dir.join(file_name);

    let body = build_conversations_csv(report, privacy_mode);
    // Prefix UTF-8 BOM so Excel renders Unicode/Thai titles correctly.
    let mut with_bom = String::with_capacity(body.len() + 3);
    with_bom.push('\u{FEFF}');
    with_bom.push_str(&body);

    fs::write(&target, with_bom.as_bytes())
        .map_err(|e| format!("Failed to write CSV: {e}"))?;

    Ok(target)
}

/// Export the filtered report CSV directly into the Windows `Downloads` folder.
pub fn export_report_csv_to_downloads(
    report: &AnalyticsReport,
    privacy_mode: bool,
) -> Result<PathBuf, String> {
    let dir = windows_downloads_dir()
        .ok_or_else(|| "Could not locate Windows Downloads folder.".to_string())?;
    export_report_csv_to_dir(report, privacy_mode, &dir)
}

/// Short user-facing status message after saving a CSV.
pub fn format_export_success(path: &Path, lang: DashboardLang) -> String {
    format!("{} {}", strings(lang).export_saved_prefix, path.display())
}

/// Render the subtle API-equivalent pricing disclaimer at the bottom of the Dashboard.
pub(crate) fn render_disclaimer_footer(ui: &mut Ui, lang: DashboardLang) {
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(strings(lang).disclaimer)
                .size(11.0)
                .color(hex_color(HEX_MUTED)),
        );
    });
}
