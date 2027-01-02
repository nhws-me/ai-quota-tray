//! 6 KPI Cards grid and "Saved by Prompt Caching" highlight banner.

use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, Rect, RichText, Sense, Stroke, Ui, Vec2};

use crate::analytics::TokenTotals;
use crate::theme::{HEX_BAR_BG, HEX_GREEN, HEX_MUTED, HEX_TEXT, HEX_YELLOW};

use super::i18n::{strings, DashboardLang};
use super::widgets::{
    card_frame, format_int_commas, format_pct, format_tokens_compact, format_usd, hex_color,
    HEX_SAVINGS_BG, HEX_SAVINGS_BORDER, HEX_SERIES_CACHE, HEX_SERIES_OUTPUT, HEX_SERIES_THINKING,
    HEX_SERIES_UNCACHED,
};

/// Render the 6 KPI Cards in a 3x2 grid + the "Saved by Prompt Caching" strip.
pub(crate) fn render_kpi_section(
    ui: &mut Ui,
    totals: &TokenTotals,
    conversation_count: usize,
    lang: DashboardLang,
) {
    let t = strings(lang);
    let total_tokens = totals.total_tokens();
    let total_f = total_tokens.max(1) as f64;
    let out_plus_think = totals.output_tokens.saturating_add(totals.thought_tokens);
    let avg_per_call = if totals.request_count > 0 {
        total_tokens / totals.request_count
    } else {
        0
    };

    let cards = [
        (
            t.kpi_total_tokens,
            format_tokens_compact(total_tokens),
            format!(
                "{} {} · {} {}",
                format_int_commas(conversation_count as u64),
                t.kpi_conversations_word,
                format_int_commas(total_tokens),
                t.kpi_exact_word
            ),
            hex_color(HEX_TEXT),
        ),
        (
            t.kpi_uncached_input,
            format_tokens_compact(totals.input_tokens),
            format!(
                "{} {}",
                format_pct(totals.input_tokens as f64 / total_f),
                t.kpi_of_total_tokens
            ),
            hex_color(HEX_SERIES_UNCACHED),
        ),
        (
            t.kpi_cache_read,
            format_tokens_compact(totals.cache_read_tokens),
            format!(
                "{} {}",
                t.kpi_cache_hit_label,
                format_pct(totals.cache_hit_ratio())
            ),
            hex_color(HEX_SERIES_CACHE),
        ),
        (
            t.kpi_output_thinking,
            format_tokens_compact(out_plus_think),
            format!(
                "{} {} · {} {}",
                t.kpi_out_short,
                format_tokens_compact(totals.output_tokens),
                t.kpi_think_short,
                format_tokens_compact(totals.thought_tokens)
            ),
            hex_color(HEX_SERIES_OUTPUT),
        ),
        (
            t.kpi_model_calls,
            format_int_commas(totals.request_count),
            format!(
                "{} {} {}",
                t.kpi_avg_prefix,
                format_tokens_compact(avg_per_call),
                t.kpi_per_call_suffix
            ),
            hex_color(HEX_SERIES_THINKING),
        ),
        (
            t.kpi_est_api_value,
            format!("~{}", format_usd(totals.estimated_cost_usd)),
            format!(
                "{} {} {}",
                t.kpi_saved_prefix,
                format_usd(totals.cache_savings_usd),
                t.kpi_via_cache_suffix
            ),
            hex_color(HEX_YELLOW),
        ),
    ];

    let gap = 10.0;
    let avail = ui.available_width();
    let card_w = ((avail - gap * 2.0) / 3.0).max(160.0);

    for row in 0..2 {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for col in 0..3 {
                let (title, value, sub, accent) = &cards[row * 3 + col];
                render_single_kpi_card(ui, card_w, title, value, sub, *accent);
            }
        });
        if row == 0 {
            ui.add_space(gap);
        }
    }

    ui.add_space(10.0);
    render_cache_savings_banner(ui, totals, lang);
}

fn render_single_kpi_card(
    ui: &mut Ui,
    width: f32,
    title: &str,
    value: &str,
    subtitle: &str,
    accent: Color32,
) {
    let muted = hex_color(HEX_MUTED);
    ui.allocate_ui_with_layout(
        Vec2::new(width, 80.0),
        Layout::top_down(Align::LEFT),
        |ui| {
            card_frame().show(ui, |ui| {
                ui.set_width((width - 28.0).max(100.0));
                ui.horizontal(|ui| {
                    let (dot_rect, _) =
                        ui.allocate_exact_size(Vec2::new(7.0, 7.0), Sense::hover());
                    ui.painter().circle_filled(dot_rect.center(), 3.5, accent);
                    ui.label(RichText::new(title).size(11.5).color(muted));
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(value)
                        .size(22.0)
                        .strong()
                        .color(hex_color(HEX_TEXT)),
                );
                ui.add_space(2.0);
                ui.label(RichText::new(subtitle).size(11.0).color(muted));
            });
        },
    );
}

/// Highlight strip showing "Saved by Prompt Caching" USD value and savings ratio.
fn render_cache_savings_banner(ui: &mut Ui, totals: &TokenTotals, lang: DashboardLang) {
    let t = strings(lang);
    let uncached_equiv = totals.estimated_cost_usd + totals.cache_savings_usd;
    let savings_ratio = if uncached_equiv > 0.0 {
        totals.cache_savings_usd / uncached_equiv
    } else {
        0.0
    };

    Frame::NONE
        .fill(hex_color(HEX_SAVINGS_BG))
        .stroke(Stroke::new(1.0_f32, hex_color(HEX_SAVINGS_BORDER)))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(14, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(t.savings_banner_title)
                        .size(12.5)
                        .strong()
                        .color(hex_color(HEX_GREEN)),
                );
                ui.label(
                    RichText::new(format!(
                        "{} {} ({} {} {})",
                        format_usd(totals.cache_savings_usd),
                        t.savings_banner_saved,
                        format_pct(savings_ratio),
                        t.savings_banner_lower_than,
                        format_usd(uncached_equiv)
                    ))
                    .size(12.0)
                    .color(hex_color(HEX_TEXT)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let bar_w = 110.0;
                    let bar_h = 8.0;
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(bar_w, bar_h), Sense::hover());
                    let painter = ui.painter();
                    painter.rect_filled(rect, CornerRadius::same(4), hex_color(HEX_BAR_BG));
                    let fill_w = (bar_w * (savings_ratio as f32).clamp(0.0, 1.0)).max(0.0);
                    if fill_w > 0.5 {
                        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, bar_h));
                        painter.rect_filled(
                            fill_rect,
                            CornerRadius::same(4),
                            hex_color(HEX_GREEN),
                        );
                    }
                });
            });
        });
}
