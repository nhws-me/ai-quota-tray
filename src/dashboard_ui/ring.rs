//! Token Composition card: Orbital Cache-Hit Ring + 4-way proportion bars
//! (Cache Read / Uncached Input / Output / Thinking).

use std::f32::consts::{FRAC_PI_2, TAU};

use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Layout, Pos2, Rect, RichText, Sense, Shape,
    Stroke, Ui, Vec2,
};

use crate::analytics::TokenTotals;
use crate::theme::{HEX_BAR_BG, HEX_CARD, HEX_MUTED, HEX_TEXT};

use super::charts::bucket_stack_total;
use super::i18n::{strings, DashboardLang};
use super::widgets::{
    card_frame, format_pct, format_tokens_compact, hex_color, HEX_SERIES_CACHE, HEX_SERIES_OUTPUT,
    HEX_SERIES_THINKING, HEX_SERIES_UNCACHED,
};

const RING_CANVAS_SIZE: f32 = 168.0;

/// Compute 4-way composition shares `[cache, uncached, output, thinking]` in `0.0..=1.0`.
pub(crate) fn composition_shares(totals: &TokenTotals) -> [f64; 4] {
    let sum = bucket_stack_total(totals);
    if sum == 0 {
        return [0.0; 4];
    }
    let denom = sum as f64;
    [
        totals.cache_read_tokens as f64 / denom,
        totals.input_tokens as f64 / denom,
        totals.output_tokens as f64 / denom,
        totals.thought_tokens as f64 / denom,
    ]
}

/// Generate polyline points along a circular arc (clockwise from 12 o'clock).
pub(crate) fn arc_points(
    center: Pos2,
    radius: f32,
    start_frac: f32,
    end_frac: f32,
    steps: usize,
) -> Vec<Pos2> {
    let steps = steps.max(2);
    let start_angle = -FRAC_PI_2 + start_frac.clamp(0.0, 1.0) * TAU;
    let end_angle = -FRAC_PI_2 + end_frac.clamp(0.0, 1.0) * TAU;
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let angle = start_angle + (end_angle - start_angle) * t;
            Pos2::new(
                center.x + radius * angle.cos(),
                center.y + radius * angle.sin(),
            )
        })
        .collect()
}

/// Render the Token Composition card: Orbital Cache-Hit Ring + 4-way proportion bars.
pub(crate) fn render_token_composition_card(
    ui: &mut Ui,
    totals: &TokenTotals,
    lang: DashboardLang,
) {
    let t = strings(lang);
    let text = hex_color(HEX_TEXT);
    let muted = hex_color(HEX_MUTED);

    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new(t.composition_title)
                .size(14.5)
                .strong()
                .color(text),
        );
        ui.label(
            RichText::new(t.composition_subtitle)
                .size(11.0)
                .color(muted),
        );
        ui.add_space(8.0);

        let shares = composition_shares(totals);
        draw_orbital_cache_ring(ui, totals.cache_hit_ratio(), shares, t.ring_center_label);

        ui.add_space(10.0);

        let rows = [
            (
                t.series_cache_read,
                totals.cache_read_tokens,
                shares[0],
                HEX_SERIES_CACHE,
            ),
            (
                t.series_uncached_input,
                totals.input_tokens,
                shares[1],
                HEX_SERIES_UNCACHED,
            ),
            (
                t.series_output,
                totals.output_tokens,
                shares[2],
                HEX_SERIES_OUTPUT,
            ),
            (
                t.series_thinking,
                totals.thought_tokens,
                shares[3],
                HEX_SERIES_THINKING,
            ),
        ];

        for (label, count, share, hex) in rows {
            render_composition_row(ui, label, count, share, hex_color(hex));
            ui.add_space(5.0);
        }
    });
}

fn draw_orbital_cache_ring(
    ui: &mut Ui,
    cache_hit_ratio: f64,
    shares: [f64; 4],
    center_label: &str,
) {
    let avail_w = ui.available_width().max(RING_CANVAS_SIZE);
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(avail_w, RING_CANVAS_SIZE), Sense::hover());
    let painter = ui.painter_at(rect);
    let center = rect.center();
    let outer_r = (RING_CANVAS_SIZE * 0.45).min(avail_w * 0.45);
    let main_r = outer_r - 10.0;
    let inner_r = main_r - 13.0;

    // Subtle outer orbital guide ring + 12 orbital ticks
    let orbit_color = Color32::from_rgba_unmultiplied(161, 161, 170, 48);
    painter.circle_stroke(center, outer_r, Stroke::new(1.0_f32, orbit_color));
    for tick in 0..12 {
        let angle = -FRAC_PI_2 + (tick as f32 / 12.0) * TAU;
        let p1 = Pos2::new(
            center.x + (outer_r - 3.0) * angle.cos(),
            center.y + (outer_r - 3.0) * angle.sin(),
        );
        let p2 = Pos2::new(
            center.x + (outer_r + 2.0) * angle.cos(),
            center.y + (outer_r + 2.0) * angle.sin(),
        );
        painter.line_segment([p1, p2], Stroke::new(1.2_f32, orbit_color));
    }

    // Main Cache-Hit track
    painter.circle_stroke(
        center,
        main_r,
        Stroke::new(10.0_f32, hex_color(HEX_BAR_BG)),
    );

    // Main Cache-Hit emerald arc
    let hit = (cache_hit_ratio as f32).clamp(0.0, 1.0);
    if hit > 0.002 {
        let pts = arc_points(center, main_r, 0.0, hit, 72);
        let cache_col = hex_color(HEX_SERIES_CACHE);
        painter.add(Shape::line(pts.clone(), Stroke::new(10.0_f32, cache_col)));
        if let (Some(&first), Some(&last)) = (pts.first(), pts.last()) {
            painter.circle_filled(first, 5.0, cache_col);
            painter.circle_filled(last, 5.0, cache_col);
            painter.circle_filled(last, 2.5, hex_color(HEX_TEXT));
        }
    }

    // Inner composition ring (4 series shares)
    painter.circle_stroke(center, inner_r, Stroke::new(4.0_f32, hex_color(HEX_CARD)));
    let colors = [
        hex_color(HEX_SERIES_CACHE),
        hex_color(HEX_SERIES_UNCACHED),
        hex_color(HEX_SERIES_OUTPUT),
        hex_color(HEX_SERIES_THINKING),
    ];
    let mut cursor = 0.0_f32;
    for (share, col) in shares.iter().zip(colors.iter()) {
        let span = (*share as f32).clamp(0.0, 1.0);
        if span > 0.003 {
            let pts = arc_points(center, inner_r, cursor, (cursor + span).min(1.0), 32);
            painter.add(Shape::line(pts, Stroke::new(4.0_f32, *col)));
            cursor += span;
        }
    }

    // Center readout
    painter.text(
        Pos2::new(center.x, center.y - 7.0),
        Align2::CENTER_CENTER,
        format_pct(cache_hit_ratio),
        FontId::proportional(21.0),
        hex_color(HEX_TEXT),
    );
    painter.text(
        Pos2::new(center.x, center.y + 13.0),
        Align2::CENTER_CENTER,
        center_label,
        FontId::proportional(9.5),
        hex_color(HEX_MUTED),
    );
}

fn render_composition_row(ui: &mut Ui, label: &str, count: u64, share: f64, color: Color32) {
    let text = hex_color(HEX_TEXT);
    let muted = hex_color(HEX_MUTED);

    ui.horizontal(|ui| {
        let (dot, _) = ui.allocate_exact_size(Vec2::new(7.0, 7.0), Sense::hover());
        ui.painter().circle_filled(dot.center(), 3.5, color);
        ui.label(RichText::new(label).size(11.5).color(text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(format_pct(share)).size(11.0).color(muted));
            ui.label(
                RichText::new(format_tokens_compact(count))
                    .size(11.5)
                    .strong()
                    .color(text),
            );
        });
    });

    let bar_w = ui.available_width().max(40.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 5.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(3), hex_color(HEX_BAR_BG));
    let fill_w = (bar_w * (share as f32).clamp(0.0, 1.0)).max(0.0);
    if fill_w > 0.5 {
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, 5.0));
        painter.rect_filled(fill_rect, CornerRadius::same(3), color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composition_shares_sum_to_one_when_non_empty() {
        let totals = TokenTotals {
            input_tokens: 100,
            output_tokens: 50,
            cache_read_tokens: 300,
            cache_write_tokens: 0,
            thought_tokens: 50,
            ..Default::default()
        };
        let s = composition_shares(&totals);
        assert!((s[0] - 0.60).abs() < 1e-9);
        assert!((s[1] - 0.20).abs() < 1e-9);
        assert!((s[2] - 0.10).abs() < 1e-9);
        assert!((s[3] - 0.10).abs() < 1e-9);

        let empty = composition_shares(&TokenTotals::default());
        assert_eq!(empty, [0.0; 4]);
    }

    #[test]
    fn arc_points_start_at_top_twelve_oclock() {
        let pts = arc_points(Pos2::new(100.0, 100.0), 50.0, 0.0, 0.25, 10);
        assert_eq!(pts.len(), 11);
        assert!((pts[0].x - 100.0).abs() < 1e-4);
        assert!((pts[0].y - 50.0).abs() < 1e-4);
        assert!((pts[10].x - 150.0).abs() < 1e-4);
        assert!((pts[10].y - 100.0).abs() < 1e-4);
    }
}
