//! Formatting helpers, color tokens, Header bar, and Filter bar
//! for the Token Usage Dashboard.

use egui::{Align, Color32, ComboBox, CornerRadius, Frame, Layout, Margin, RichText, Stroke, Ui, Vec2};

use crate::analytics::proto::display_model_name;
use crate::analytics::{AnalyticsFilter, AnalyticsReport, TimeRange};
use crate::theme::{HEX_BG, HEX_BORDER, HEX_CARD, HEX_MUTED, HEX_ORANGE, HEX_TEXT};

use super::i18n::{strings, DashboardLang};
use super::DashboardAction;

// Chart & dashboard accent tokens (aligned with dark surface in theme.rs)
pub(crate) const HEX_SERIES_CACHE: &str = "#22C55E"; // Emerald - Cache Read
pub(crate) const HEX_SERIES_UNCACHED: &str = "#3B82F6"; // Blue - Uncached Input
pub(crate) const HEX_SERIES_OUTPUT: &str = "#F59E0B"; // Amber - Output
pub(crate) const HEX_SERIES_THINKING: &str = "#A855F7"; // Purple - Thinking
pub(crate) const HEX_CARD_ELEVATED: &str = "#2E2E36";
pub(crate) const HEX_SAVINGS_BG: &str = "#182921";
pub(crate) const HEX_SAVINGS_BORDER: &str = "#24543A";
pub(crate) const HEX_PRIVACY_ON_BG: &str = "#3B2618";
pub(crate) const HEX_PRIVACY_ON_BORDER: &str = "#B45309";

pub(crate) fn hex_color(hex: &str) -> Color32 {
    let s = hex.trim().trim_start_matches('#');
    if s.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&s[0..2], 16),
            u8::from_str_radix(&s[2..4], 16),
            u8::from_str_radix(&s[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    Color32::from_rgb(161, 161, 170)
}

/// Format large token counts compactly (e.g. `942`, `12.4K`, `3.85M`, `1.20B`).
pub fn format_tokens_compact(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.2}B", n as f64 / 1_000_000_000.0)
    } else if n >= 1_000_000 {
        format!("{:.2}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

/// Format an integer with thousands commas (e.g. `12,345`).
pub fn format_int_commas(n: u64) -> String {
    let digits = n.to_string();
    let len = digits.len();
    let mut out = String::with_capacity(len + len / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Format USD currency value with appropriate precision.
pub fn format_usd(amount: f64) -> String {
    let val = if amount.is_finite() && amount > 0.0 {
        amount
    } else {
        0.0
    };
    if val >= 100.0 {
        format!("${val:.1}")
    } else if val >= 0.01 || val == 0.0 {
        format!("${val:.2}")
    } else {
        format!("${val:.4}")
    }
}

/// Format percentage in `0.0%..=100.0%`.
pub fn format_pct(ratio: f64) -> String {
    let pct = if ratio.is_finite() {
        (ratio * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    format!("{pct:.1}%")
}

/// Mask a project or conversation name when Privacy Mode is enabled.
pub fn mask_if_private(label: &str, privacy_mode: bool, prefix: &str, index: usize) -> String {
    if privacy_mode {
        format!("{prefix} #{}", index + 1)
    } else {
        label.to_string()
    }
}

pub(crate) fn card_frame() -> Frame {
    Frame::NONE
        .fill(hex_color(HEX_CARD))
        .stroke(Stroke::new(1.0_f32, hex_color(HEX_BORDER)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 12))
}

fn pill_button<'a>(text: &'a str, active: bool) -> egui::Button<'a> {
    let (bg, fg, border) = if active {
        (
            hex_color(HEX_BORDER),
            hex_color(HEX_TEXT),
            hex_color("#52525E"),
        )
    } else {
        (Color32::TRANSPARENT, hex_color(HEX_MUTED), Color32::TRANSPARENT)
    };
    let mut rt = RichText::new(text).size(12.0).color(fg);
    if active {
        rt = rt.strong();
    }
    egui::Button::new(rt)
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(0.0, 26.0))
}

fn action_button<'a>(text: &'a str, fg: Color32, bg: Color32, border: Color32) -> egui::Button<'a> {
    egui::Button::new(RichText::new(text).size(12.0).strong().color(fg))
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(7))
        .min_size(Vec2::new(0.0, 28.0))
}

/// Top Header Bar: Title + TH|EN toggle + Privacy toggle + Refresh + Export CSV.
pub(crate) fn render_header_bar(
    ui: &mut Ui,
    lang: &mut DashboardLang,
    privacy_mode: &mut bool,
    is_loading: bool,
    last_updated: Option<&str>,
    export_status: Option<&str>,
) -> DashboardAction {
    let mut action = DashboardAction::None;
    let t = strings(*lang);
    let text = hex_color(HEX_TEXT);
    let muted = hex_color(HEX_MUTED);
    let card_elev = hex_color(HEX_CARD_ELEVATED);
    let border = hex_color(HEX_BORDER);

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(t.app_title).size(19.0).strong().color(text));
            let subtitle = if is_loading {
                t.subtitle_scanning.to_string()
            } else if let Some(msg) = export_status {
                msg.to_string()
            } else if let Some(ts) = last_updated {
                format!("{} {ts}", t.subtitle_updated_prefix)
            } else {
                t.subtitle_default.to_string()
            };
            ui.label(RichText::new(subtitle).size(11.5).color(muted));
        });

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;

            if ui
                .add(action_button(t.btn_export_csv, text, card_elev, border))
                .clicked()
            {
                action = DashboardAction::ExportCsv;
            }

            let refresh_label = if is_loading {
                t.btn_refreshing
            } else {
                t.btn_refresh
            };
            if ui
                .add_enabled(
                    !is_loading,
                    action_button(refresh_label, text, card_elev, border),
                )
                .clicked()
            {
                action = DashboardAction::Refresh;
            }

            let (priv_label, priv_fg, priv_bg, priv_border) = if *privacy_mode {
                (
                    t.btn_privacy_on,
                    hex_color(HEX_ORANGE),
                    hex_color(HEX_PRIVACY_ON_BG),
                    hex_color(HEX_PRIVACY_ON_BORDER),
                )
            } else {
                (t.btn_privacy_off, muted, hex_color(HEX_CARD), border)
            };
            if ui
                .add(action_button(priv_label, priv_fg, priv_bg, priv_border))
                .clicked()
            {
                *privacy_mode = !*privacy_mode;
            }

            render_lang_toggle(ui, lang);
        });
    });

    action
}

fn render_lang_toggle(ui: &mut Ui, lang: &mut DashboardLang) {
    let border = hex_color(HEX_BORDER);
    Frame::NONE
        .fill(hex_color(HEX_CARD))
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (opt, label) in [(DashboardLang::Th, "TH"), (DashboardLang::En, "EN")] {
                    let active = *lang == opt;
                    let fg = if active {
                        hex_color(HEX_TEXT)
                    } else {
                        hex_color(HEX_MUTED)
                    };
                    let mut rt = RichText::new(label).size(11.5).color(fg);
                    if active {
                        rt = rt.strong();
                    }
                    let btn = egui::Button::new(rt)
                        .fill(if active { border } else { Color32::TRANSPARENT })
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(5))
                        .min_size(Vec2::new(30.0, 22.0));
                    if ui.add(btn).clicked() && !active {
                        *lang = opt;
                        opt.save();
                    }
                }
            });
        });
}

/// Filter Bar: Time range pills (All Time | Last 30d | Last 7d | Today) + Project & Model dropdowns.
pub(crate) fn render_filter_bar(
    ui: &mut Ui,
    filter: &mut AnalyticsFilter,
    report: &AnalyticsReport,
    privacy_mode: bool,
    lang: DashboardLang,
) -> bool {
    let mut changed = false;
    let t = strings(lang);
    let muted = hex_color(HEX_MUTED);
    let bg_seg = hex_color(HEX_CARD);
    let border = hex_color(HEX_BORDER);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(10.0, 6.0);

        Frame::NONE
            .fill(bg_seg)
            .stroke(Stroke::new(1.0_f32, border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let ranges = [
                        (TimeRange::AllTime, t.range_all_time),
                        (TimeRange::Last30Days, t.range_30d),
                        (TimeRange::Last7Days, t.range_7d),
                        (TimeRange::Today, t.range_today),
                    ];
                    for (range, label) in ranges {
                        let active = filter.range == range;
                        if ui.add(pill_button(label, active)).clicked() && !active {
                            filter.range = range;
                            changed = true;
                        }
                    }
                });
            });

        ui.label(RichText::new(t.label_project).size(12.0).color(muted));
        let selected_proj_label = match &filter.project {
            None => t.all_projects.to_string(),
            Some(p) => {
                let idx = report
                    .available_projects
                    .iter()
                    .position(|x| x == p)
                    .unwrap_or(0);
                mask_if_private(p, privacy_mode, "Project", idx)
            }
        };
        ComboBox::from_id_salt("dashboard_project_filter")
            .width(175.0)
            .selected_text(selected_proj_label)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(filter.project.is_none(), t.all_projects)
                    .clicked()
                    && filter.project.is_some()
                {
                    filter.project = None;
                    changed = true;
                }
                for (idx, proj) in report.available_projects.iter().enumerate() {
                    let selected = filter.project.as_deref() == Some(proj.as_str());
                    let display = mask_if_private(proj, privacy_mode, "Project", idx);
                    if ui.selectable_label(selected, display).clicked() && !selected {
                        filter.project = Some(proj.clone());
                        changed = true;
                    }
                }
            });

        ui.label(RichText::new(t.label_model).size(12.0).color(muted));
        let selected_model_label = match &filter.model {
            None => t.all_models.to_string(),
            Some(m) => display_model_name(m),
        };
        ComboBox::from_id_salt("dashboard_model_filter")
            .width(185.0)
            .selected_text(selected_model_label)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(filter.model.is_none(), t.all_models)
                    .clicked()
                    && filter.model.is_some()
                {
                    filter.model = None;
                    changed = true;
                }
                for model in &report.available_models {
                    let selected = filter.model.as_deref() == Some(model.as_str());
                    let display = display_model_name(model);
                    if ui.selectable_label(selected, display).clicked() && !selected {
                        filter.model = Some(model.clone());
                        changed = true;
                    }
                }
            });

        let is_default = filter.range == TimeRange::AllTime
            && filter.project.is_none()
            && filter.model.is_none();
        if !is_default && ui.add(pill_button(t.btn_reset, false)).clicked() {
            *filter = AnalyticsFilter::default();
            changed = true;
        }
    });

    changed
}

/// Apply consistent dark dashboard visuals matching `src/theme.rs`.
pub(crate) fn apply_dashboard_visuals(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    let bg = hex_color(HEX_BG);
    let card = hex_color(HEX_CARD);
    let border = hex_color(HEX_BORDER);
    visuals.window_fill = bg;
    visuals.panel_fill = bg;
    visuals.extreme_bg_color = hex_color("#141417");
    visuals.widgets.noninteractive.bg_fill = card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, border);
    visuals.widgets.inactive.bg_fill = card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, border);
    visuals.widgets.hovered.bg_fill = hex_color(HEX_CARD_ELEVATED);
    visuals.widgets.active.bg_fill = border;
    ctx.set_visuals(visuals);
}
