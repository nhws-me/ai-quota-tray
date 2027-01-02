//! Usage Timeline Stacked Bar Chart (Daily / Monthly toggle + hover tooltip).

use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect, RichText,
    Sense, Stroke, Ui, Vec2,
};

use crate::analytics::{AnalyticsReport, TimeBucket, TokenTotals};
use crate::theme::{HEX_BORDER, HEX_MUTED, HEX_TEXT};

use super::i18n::{strings, DashboardLang};
use super::widgets::{
    card_frame, format_int_commas, format_tokens_compact, format_usd, hex_color, HEX_SERIES_CACHE,
    HEX_SERIES_OUTPUT, HEX_SERIES_THINKING, HEX_SERIES_UNCACHED,
};
use super::TimelineGranularity;

const CHART_HEIGHT: f32 = 240.0;

/// Compute a clean rounded upper bound for Y-axis gridlines.
pub(crate) fn nice_y_axis_max(max_val: u64) -> u64 {
    if max_val == 0 {
        return 1_000;
    }
    let f = max_val as f64;
    let exp = f.log10().floor();
    let base = 10_f64.powf(exp);
    let frac = f / base;
    let nice_frac = if frac <= 1.0 {
        1.0
    } else if frac <= 2.0 {
        2.0
    } else if frac <= 2.5 {
        2.5
    } else if frac <= 5.0 {
        5.0
    } else {
        10.0
    };
    (nice_frac * base).ceil() as u64
}

/// Format bucket label compactly for X-axis ticks (`YYYY-MM-DD` -> `MM-DD`).
pub(crate) fn short_bucket_label(label: &str, granularity: TimelineGranularity) -> &str {
    match granularity {
        TimelineGranularity::Daily if label.len() == 10 => &label[5..],
        _ => label,
    }
}

/// Total plotted stack height for a bucket (Cache + Uncached + Output + Thinking).
pub(crate) fn bucket_stack_total(t: &TokenTotals) -> u64 {
    t.cache_read_tokens
        .saturating_add(t.input_tokens)
        .saturating_add(t.output_tokens)
        .saturating_add(t.thought_tokens)
}

/// Render the Usage Timeline Stacked Bar Chart card with Daily / Monthly toggle and hover tooltip.
pub(crate) fn render_usage_timeline_card(
    ui: &mut Ui,
    report: &AnalyticsReport,
    granularity: &mut TimelineGranularity,
    lang: DashboardLang,
) {
    let t = strings(lang);
    let text = hex_color(HEX_TEXT);
    let muted = hex_color(HEX_MUTED);
    let border = hex_color(HEX_BORDER);

    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(t.timeline_title)
                        .size(14.5)
                        .strong()
                        .color(text),
                );
                ui.label(RichText::new(t.timeline_subtitle).size(11.0).color(muted));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                Frame::NONE
                    .fill(hex_color("#1C1C1F"))
                    .stroke(Stroke::new(1.0_f32, border))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::same(2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            for (g, lbl) in [
                                (TimelineGranularity::Daily, t.timeline_daily),
                                (TimelineGranularity::Monthly, t.timeline_monthly),
                            ] {
                                let active = *granularity == g;
                                let btn = egui::Button::new(
                                    RichText::new(lbl)
                                        .size(11.5)
                                        .color(if active { text } else { muted }),
                                )
                                .fill(if active { border } else { Color32::TRANSPARENT })
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(5))
                                .min_size(Vec2::new(56.0, 22.0));
                                if ui.add(btn).clicked() {
                                    *granularity = g;
                                }
                            }
                        });
                    });
            });
        });

        ui.add_space(8.0);
        render_series_legend(ui, lang);
        ui.add_space(10.0);

        let buckets: &[TimeBucket] = match *granularity {
            TimelineGranularity::Daily => &report.daily,
            TimelineGranularity::Monthly => &report.monthly,
        };

        if buckets.is_empty() {
            let (rect, _) = ui.allocate_exact_size(
                Vec2::new(ui.available_width(), CHART_HEIGHT),
                Sense::hover(),
            );
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                t.timeline_empty,
                FontId::proportional(12.5),
                muted,
            );
            return;
        }

        draw_stacked_bars(ui, buckets, *granularity, lang);
    });
}

fn render_series_legend(ui: &mut Ui, lang: DashboardLang) {
    let t = strings(lang);
    let muted = hex_color(HEX_MUTED);
    let items = [
        (t.series_cache_read, HEX_SERIES_CACHE),
        (t.series_uncached_input, HEX_SERIES_UNCACHED),
        (t.series_output, HEX_SERIES_OUTPUT),
        (t.series_thinking, HEX_SERIES_THINKING),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        for (label, hex) in items {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let (dot, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
                ui.painter()
                    .rect_filled(dot, CornerRadius::same(2), hex_color(hex));
                ui.label(RichText::new(label).size(11.0).color(muted));
            });
        }
    });
}

fn draw_stacked_bars(
    ui: &mut Ui,
    buckets: &[TimeBucket],
    granularity: TimelineGranularity,
    lang: DashboardLang,
) {
    let avail_w = ui.available_width().max(200.0);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(avail_w, CHART_HEIGHT), Sense::hover());
    let painter = ui.painter_at(rect);

    let y_axis_w = 48.0;
    let x_axis_h = 24.0;
    let top_pad = 10.0;
    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + y_axis_w, rect.top() + top_pad),
        Pos2::new(rect.right() - 6.0, rect.bottom() - x_axis_h),
    );

    let max_raw = buckets
        .iter()
        .map(|b| bucket_stack_total(&b.totals))
        .max()
        .unwrap_or(0);
    let y_max = nice_y_axis_max(max_raw);

    let grid_color = Color32::from_rgba_unmultiplied(161, 161, 170, 34);
    let muted = hex_color(HEX_MUTED);

    for step in 0..=4 {
        let frac = step as f32 / 4.0;
        let y = plot.bottom() - frac * plot.height();
        painter.line_segment(
            [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            Stroke::new(1.0_f32, grid_color),
        );
        let tick_val = ((y_max as f64) * (frac as f64)).round() as u64;
        painter.text(
            Pos2::new(plot.left() - 6.0, y),
            Align2::RIGHT_CENTER,
            format_tokens_compact(tick_val),
            FontId::proportional(10.5),
            muted,
        );
    }

    let n = buckets.len();
    let slot_w = plot.width() / n as f32;
    let bar_w = (slot_w * 0.66).clamp(4.0, 38.0);

    let hovered_idx = response.hover_pos().and_then(|pos| {
        if plot.contains(pos) {
            let rel_x = (pos.x - plot.left()).max(0.0);
            let idx = (rel_x / slot_w).floor() as usize;
            (idx < n).then_some(idx)
        } else {
            None
        }
    });

    let c_cache = hex_color(HEX_SERIES_CACHE);
    let c_uncached = hex_color(HEX_SERIES_UNCACHED);
    let c_output = hex_color(HEX_SERIES_OUTPUT);
    let c_think = hex_color(HEX_SERIES_THINKING);

    let max_labels = (plot.width() / 58.0).floor().max(2.0) as usize;
    let label_step = ((n + max_labels - 1) / max_labels).max(1);

    for (idx, bucket) in buckets.iter().enumerate() {
        let slot_left = plot.left() + idx as f32 * slot_w;
        let center_x = slot_left + slot_w * 0.5;

        if hovered_idx == Some(idx) {
            let hl_rect = Rect::from_min_max(
                Pos2::new(slot_left + 1.0, plot.top()),
                Pos2::new(slot_left + slot_w - 1.0, plot.bottom()),
            );
            painter.rect_filled(
                hl_rect,
                CornerRadius::same(4),
                Color32::from_rgba_unmultiplied(244, 244, 245, 16),
            );
        }

        let segments = [
            (bucket.totals.cache_read_tokens, c_cache),
            (bucket.totals.input_tokens, c_uncached),
            (bucket.totals.output_tokens, c_output),
            (bucket.totals.thought_tokens, c_think),
        ];

        let mut cur_y = plot.bottom();
        for (val, color) in segments {
            if val == 0 {
                continue;
            }
            let h = ((val as f64 / y_max as f64) as f32 * plot.height()).max(1.5);
            let top_y = (cur_y - h).max(plot.top());
            let seg_rect = Rect::from_min_max(
                Pos2::new(center_x - bar_w * 0.5, top_y),
                Pos2::new(center_x + bar_w * 0.5, cur_y),
            );
            painter.rect_filled(seg_rect, CornerRadius::same(1), color);
            cur_y = top_y;
        }

        if idx % label_step == 0 || idx + 1 == n {
            let lbl = short_bucket_label(&bucket.label, granularity);
            painter.text(
                Pos2::new(center_x, plot.bottom() + 12.0),
                Align2::CENTER_CENTER,
                lbl,
                FontId::proportional(10.5),
                if hovered_idx == Some(idx) {
                    hex_color(HEX_TEXT)
                } else {
                    muted
                },
            );
        }
    }

    if let Some(idx) = hovered_idx {
        let b = &buckets[idx];
        response.on_hover_ui_at_pointer(|ui| {
            render_bar_tooltip(ui, b, lang);
        });
    }
}

fn render_bar_tooltip(ui: &mut Ui, bucket: &TimeBucket, lang: DashboardLang) {
    let t_str = strings(lang);
    let text = hex_color(HEX_TEXT);
    let muted = hex_color(HEX_MUTED);
    let t = &bucket.totals;

    ui.set_min_width(185.0);
    ui.label(RichText::new(&bucket.label).size(12.5).strong().color(text));
    ui.label(
        RichText::new(format!(
            "{}: {} · {} {} · ~{}",
            t_str.tooltip_total,
            format_tokens_compact(t.total_tokens()),
            format_int_commas(t.request_count),
            t_str.tooltip_calls,
            format_usd(t.estimated_cost_usd)
        ))
        .size(11.0)
        .color(muted),
    );
    ui.add_space(4.0);

    for (name, val, hex) in [
        (t_str.series_cache_read, t.cache_read_tokens, HEX_SERIES_CACHE),
        (
            t_str.series_uncached_input,
            t.input_tokens,
            HEX_SERIES_UNCACHED,
        ),
        (t_str.series_output, t.output_tokens, HEX_SERIES_OUTPUT),
        (t_str.series_thinking, t.thought_tokens, HEX_SERIES_THINKING),
    ] {
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(Vec2::new(7.0, 7.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 3.5, hex_color(hex));
            ui.label(RichText::new(name).size(11.0).color(muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format_tokens_compact(val))
                        .size(11.0)
                        .strong()
                        .color(text),
                );
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nice_y_axis_max_rounds_cleanly() {
        assert_eq!(nice_y_axis_max(0), 1_000);
        assert_eq!(nice_y_axis_max(850), 1_000);
        assert_eq!(nice_y_axis_max(1_200), 2_000);
        assert_eq!(nice_y_axis_max(2_300_000), 2_500_000);
        assert_eq!(nice_y_axis_max(4_100_000), 5_000_000);
        assert_eq!(nice_y_axis_max(7_500_000), 10_000_000);
    }

    #[test]
    fn short_bucket_label_trims_year_for_daily_only() {
        assert_eq!(
            short_bucket_label("2026-04-19", TimelineGranularity::Daily),
            "04-19"
        );
        assert_eq!(
            short_bucket_label("2026-04", TimelineGranularity::Monthly),
            "2026-04"
        );
    }
}
