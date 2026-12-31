//! Custom drawing widgets and provider lookup for the popup UI.

use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};

use crate::providers::{ProviderQuota, UsageSnapshot};
use crate::theme::HEX_BG;

use super::helpers::parse_hex_color;

const HEX_TRACK_BG: &str = "#2D2D35";
const HEX_TRACK_STRIPE: &str = "#3B3B45";

pub(super) fn draw_divider(ui: &mut egui::Ui, color: Color32) {
    let width = ui.available_width().max(1.0);
    let (rect, _resp) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, color);
}

pub(super) fn draw_striped_progress_bar(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    pct: i32,
    fill_color: Color32,
) {
    let w = width.max(20.0);
    let h = height.max(8.0);
    let radius = CornerRadius::same(5);
    let (rect, _resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());

    let painter = ui.painter().with_clip_rect(rect);
    let track_bg = parse_hex_color(HEX_TRACK_BG);
    let stripe_color = parse_hex_color(HEX_TRACK_STRIPE);

    // Base rounded track
    painter.rect_filled(rect, radius, track_bg);

    // Subtle diagonal stripes inside track
    let stripe_gap = 12.0;
    let stripe_w = 5.0;
    let mut x = -h;
    while x < w + h {
        let poly = vec![
            Pos2::new(rect.left() + x, rect.bottom()),
            Pos2::new(rect.left() + x + stripe_w, rect.bottom()),
            Pos2::new(rect.left() + x + stripe_w + h, rect.top()),
            Pos2::new(rect.left() + x + h, rect.top()),
        ];
        painter.add(egui::Shape::convex_polygon(poly, stripe_color, Stroke::NONE));
        x += stripe_gap;
    }

    // Re-mask corners slightly with card background so stripes look cleanly rounded
    let bg = parse_hex_color(HEX_BG);
    painter.rect_stroke(
        rect.expand(0.5),
        radius,
        Stroke::new(1.5_f32, bg),
        egui::StrokeKind::Inside,
    );

    // Filled portion with rounded corners
    let clamped = pct.clamp(0, 100) as f32;
    if clamped > 0.0 {
        let min_fill = 10.0_f32.min(w);
        let fill_w = (w * clamped / 100.0).max(min_fill).min(w);
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, h));
        painter.rect_filled(fill_rect, radius, fill_color);
    }
}

pub(super) fn find_provider<'a>(
    snap: &'a UsageSnapshot,
    match_token: &str,
) -> Option<&'a ProviderQuota> {
    let token = match_token.to_lowercase();
    snap.providers
        .iter()
        .find(|p| p.name.to_lowercase().contains(&token))
}
