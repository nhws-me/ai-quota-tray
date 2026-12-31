//! Tray icon meter rendering and tooltip formatting for ai-quota-tray.

use std::sync::OnceLock;

use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};

use crate::providers::{format_reset_time, UsageSnapshot};
use crate::theme::{
    color_for_percent, COLOR_CIRCLE_BG, COLOR_RING_TRACK, COLOR_VALUE_WHITE, ICON_SIZE,
    MAX_TOOLTIP_LEN,
};

const FONT_BYTES: &[u8] = include_bytes!("../fonts/IBMPlexSansThai-Bold.ttf");
const SUPERSAMPLE_SCALE: usize = 4;
const BORDER_WIDTH_HI: usize = 18; // ~4.5px at 64x64

fn bold_font() -> Option<&'static FontRef<'static>> {
    static FONT: OnceLock<Option<FontRef<'static>>> = OnceLock::new();
    FONT.get_or_init(|| FontRef::try_from_slice(FONT_BYTES).ok())
        .as_ref()
}

fn fill_rect(
    buf: &mut [u8],
    stride: usize,
    x0: usize,
    y0: usize,
    x1_excl: usize,
    y1_excl: usize,
    color: [u8; 4],
) {
    let x1 = x1_excl.min(stride);
    let y1 = y1_excl.min(stride);
    for y in y0.min(stride)..y1 {
        let row_start = y * stride * 4;
        for x in x0.min(stride)..x1 {
            let i = row_start + x * 4;
            buf[i] = color[0];
            buf[i + 1] = color[1];
            buf[i + 2] = color[2];
            buf[i + 3] = color[3];
        }
    }
}

fn blend_pixel(buf: &mut [u8], stride: usize, x: i32, y: i32, color: [u8; 4], coverage: f32) {
    if x < 0 || y < 0 {
        return;
    }
    let ux = x as usize;
    let uy = y as usize;
    if ux >= stride || uy >= stride {
        return;
    }
    let alpha = (coverage * (color[3] as f32 / 255.0)).clamp(0.0, 1.0);
    if alpha <= 0.0 {
        return;
    }
    let i = (uy * stride + ux) * 4;
    let dst_a = buf[i + 3] as f32 / 255.0;
    let out_a = alpha + dst_a * (1.0 - alpha);
    if out_a <= 0.0 {
        return;
    }
    for c in 0..3 {
        let src = color[c] as f32 / 255.0;
        let dst = buf[i + c] as f32 / 255.0;
        let out = (src * alpha + dst * dst_a * (1.0 - alpha)) / out_a;
        buf[i + c] = (out * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    buf[i + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

/// Measure laid-out glyph outlines at a given pixel scale, returning their tight ink bounds.
fn layout_glyphs(
    font: &FontRef<'static>,
    text: &str,
    scale_px: f32,
) -> (Vec<ab_glyph::OutlinedGlyph>, Option<(f32, f32, f32, f32)>) {
    let scaled = font.as_scaled(PxScale::from(scale_px));
    let mut caret_x = 0.0f32;
    let baseline_y = scaled.ascent();
    let mut prev_id = None;
    let mut outlined = Vec::with_capacity(text.len());
    let mut bounds: Option<(f32, f32, f32, f32)> = None;

    for ch in text.chars() {
        let gid = scaled.glyph_id(ch);
        if let Some(prev) = prev_id {
            caret_x += scaled.kern(prev, gid);
        }
        let glyph = gid.with_scale_and_position(PxScale::from(scale_px), point(caret_x, baseline_y));
        caret_x += scaled.h_advance(gid);
        prev_id = Some(gid);

        if let Some(og) = font.outline_glyph(glyph) {
            let bb = og.px_bounds();
            bounds = Some(match bounds {
                None => (bb.min.x, bb.min.y, bb.max.x, bb.max.y),
                Some((min_x, min_y, max_x, max_y)) => (
                    min_x.min(bb.min.x),
                    min_y.min(bb.min.y),
                    max_x.max(bb.max.x),
                    max_y.max(bb.max.y),
                ),
            });
            outlined.push(og);
        }
    }

    (outlined, bounds)
}

fn draw_centered_text(buf: &mut [u8], size: usize, text: &str, color: [u8; 4]) {
    let Some(font) = bold_font() else {
        return;
    };
    let max_text_w = (size - BORDER_WIDTH_HI * 2 - 14) as f32;
    let max_text_h = (size - BORDER_WIDTH_HI * 2 - 16) as f32;
    let mut font_size = if text.chars().count() >= 3 {
        128.0f32
    } else {
        188.0f32
    };

    let (mut glyphs, mut bounds) = layout_glyphs(font, text, font_size);
    while font_size > 56.0 {
        if let Some((min_x, min_y, max_x, max_y)) = bounds {
            if (max_x - min_x) <= max_text_w && (max_y - min_y) <= max_text_h {
                break;
            }
        }
        font_size -= 4.0;
        let next = layout_glyphs(font, text, font_size);
        glyphs = next.0;
        bounds = next.1;
    }

    let Some((min_x, min_y, max_x, max_y)) = bounds else {
        return;
    };
    let tw = max_x - min_x;
    let th = max_y - min_y;
    let offset_x = ((size as f32 - tw) / 2.0 - min_x).round() as i32;
    let offset_y = ((size as f32 - th) / 2.0 - min_y).round() as i32;

    for og in glyphs {
        let bb = og.px_bounds();
        let gx = bb.min.x.floor() as i32 + offset_x;
        let gy = bb.min.y.floor() as i32 + offset_y;
        og.draw(|px, py, coverage| {
            blend_pixel(buf, size, gx + px as i32, gy + py as i32, color, coverage);
        });
    }
}

fn downsample_box(src: &[u8], src_size: usize, dst_size: usize) -> Vec<u8> {
    let factor = src_size / dst_size;
    let area = (factor * factor) as f32;
    let mut dst = vec![0u8; dst_size * dst_size * 4];

    for dy in 0..dst_size {
        for dx in 0..dst_size {
            let mut r = 0.0f32;
            let mut g = 0.0f32;
            let mut b = 0.0f32;
            let mut a = 0.0f32;
            let sy0 = dy * factor;
            let sx0 = dx * factor;
            for sy in sy0..(sy0 + factor) {
                let row = sy * src_size * 4;
                for sx in sx0..(sx0 + factor) {
                    let i = row + sx * 4;
                    let sa = src[i + 3] as f32 / 255.0;
                    r += src[i] as f32 * sa;
                    g += src[i + 1] as f32 * sa;
                    b += src[i + 2] as f32 * sa;
                    a += sa;
                }
            }
            let out_i = (dy * dst_size + dx) * 4;
            if a > 0.0 {
                dst[out_i] = (r / a).round().clamp(0.0, 255.0) as u8;
                dst[out_i + 1] = (g / a).round().clamp(0.0, 255.0) as u8;
                dst[out_i + 2] = (b / a).round().clamp(0.0, 255.0) as u8;
                dst[out_i + 3] = ((a / area) * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    dst
}

/// Render a smooth 64x64 RGBA square meter badge (supersampled from 256x256).
///
/// - Dark filled square background (`COLOR_CIRCLE_BG`, `#111827`)
/// - Outer square border representing WK remaining %:
///   fills Bottom -> Right -> Top -> Left (25% per side)
///   entire active border uses 4-tier color (`75-100` green, `50-74` yellow,
///   `25-49` orange, `0-24` red)
/// - Maximized bold white center number representing 5H remaining % (`"--"` when `None`)
pub fn render_meter_icon(pct_5h: Option<i32>, pct_wk: Option<i32>) -> Vec<u8> {
    let dst_size = ICON_SIZE as usize;
    let size = dst_size * SUPERSAMPLE_SCALE;
    let bw = BORDER_WIDTH_HI;
    let mut hi = vec![0u8; size * size * 4];

    // Dark filled square background
    fill_rect(&mut hi, size, 0, 0, size, size, COLOR_CIRCLE_BG);

    // Unfilled track border (dark gray) on all 4 sides
    fill_rect(&mut hi, size, 0, size - bw, size, size, COLOR_RING_TRACK); // Bottom
    fill_rect(&mut hi, size, size - bw, 0, size, size, COLOR_RING_TRACK); // Right
    fill_rect(&mut hi, size, 0, 0, size, bw, COLOR_RING_TRACK); // Top
    fill_rect(&mut hi, size, 0, 0, bw, size, COLOR_RING_TRACK); // Left

    // Active WK border filling Bottom -> Right -> Top -> Left
    if let Some(raw_wk) = pct_wk {
        if raw_wk > 0 {
            let clamped = raw_wk.clamp(0, 100);
            let bc = color_for_percent(Some(clamped));
            let last = (size - 1) as f32;

            // 1) Bottom: 0-25% (left -> right)
            let f_bot = (clamped as f32 / 25.0).min(1.0);
            if f_bot > 0.0 {
                let x_end = (last * f_bot).round() as usize;
                fill_rect(&mut hi, size, 0, size - bw, x_end + 1, size, bc);
            }

            // 2) Right: 25-50% (bottom -> top)
            if clamped > 25 {
                let f_right = ((clamped - 25) as f32 / 25.0).min(1.0);
                let y_start = (last * (1.0 - f_right)).round() as usize;
                fill_rect(&mut hi, size, size - bw, y_start, size, size, bc);
            }

            // 3) Top: 50-75% (right -> left)
            if clamped > 50 {
                let f_top = ((clamped - 50) as f32 / 25.0).min(1.0);
                let x_start = (last * (1.0 - f_top)).round() as usize;
                fill_rect(&mut hi, size, x_start, 0, size, bw, bc);
            }

            // 4) Left: 75-100% (top -> bottom)
            if clamped > 75 {
                let f_left = ((clamped - 75) as f32 / 25.0).min(1.0);
                let y_end = (last * f_left).round() as usize;
                fill_rect(&mut hi, size, 0, 0, bw, y_end + 1, bc);
            }
        }
    }

    // Center bold white 5H value (maximized inside square border)
    let text = match pct_5h {
        None => "--".to_string(),
        Some(v) => v.to_string(),
    };
    draw_centered_text(&mut hi, size, &text, COLOR_VALUE_WHITE);

    downsample_box(&hi, size, dst_size)
}

/// Truncate tooltip text to Windows `NOTIFYICONDATA.szTip` limit (`MAX_TOOLTIP_LEN` Unicode chars).
pub fn truncate_tooltip(text: &str) -> String {
    if text.chars().count() <= MAX_TOOLTIP_LEN {
        return text.to_string();
    }
    let mut out: String = text.chars().take(MAX_TOOLTIP_LEN.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn brief_other_summary(snap: &UsageSnapshot) -> String {
    let mut parts: Vec<String> = Vec::new();
    for prov in &snap.providers {
        if prov.name == "GitHub Copilot" && prov.available {
            let mut c_parts = Vec::new();
            for item in &prov.items {
                let Some(pct) = item.pct else {
                    continue;
                };
                let short = match item.label.as_str() {
                    "Chat" => "Chat",
                    "Completions" => "Comp",
                    _ => "Prem",
                };
                c_parts.push(format!("{short} {pct}%"));
            }
            if !c_parts.is_empty() {
                let take_n = c_parts.len().min(2);
                parts.push(format!("Copilot: {}", c_parts[..take_n].join(" ")));
            }
        } else if prov.name == "OpenAI / Codex" && prov.available {
            if let Some(p0) = prov.items.first() {
                if let Some(pct) = p0.pct {
                    parts.push(format!("OAI: {pct}%"));
                }
            }
        } else if prov.name == "Claude / Claude Code" && prov.available {
            if let Some(p0) = prov.items.first() {
                if let Some(pct) = p0.pct {
                    parts.push(format!("Claude: {pct}%"));
                }
            }
        }
    }
    parts.join("\n")
}

/// Build combined multi-line Thai tray tooltip matching `icon_render.py`.
pub fn build_combined_tooltip(snap: &UsageSnapshot) -> String {
    if snap.agy_error.is_some() || (snap.agy_5h.pct.is_none() && snap.agy_wk.pct.is_none()) {
        return truncate_tooltip("agy: โหลดไม่ได้\nคลิกขวาเพื่อลองรีเฟรช");
    }
    let r5 = format_reset_time(snap.agy_5h.reset_time.as_deref(), true);
    let rw = format_reset_time(snap.agy_wk.reset_time.as_deref(), true);
    let p5 = match snap.agy_5h.pct {
        None => "--".to_string(),
        Some(p) => format!("{p}%"),
    };
    let pw = match snap.agy_wk.pct {
        None => "--".to_string(),
        Some(p) => format!("{p}%"),
    };
    let mut lines = vec![
        format!("5H (ตัวเลข): {p5} (รีเซ็ต {r5})"),
        format!("WK (กรอบ): {pw} (รีเซ็ต {rw})"),
    ];
    let summary = brief_other_summary(snap);
    if !summary.is_empty() {
        lines.push(summary);
    }
    if let Some(ts) = snap.updated_at {
        lines.push(format!("อัปเดต {}", ts.format("%H:%M")));
    }
    truncate_tooltip(&lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::{ProviderQuota, QuotaItem};
    use crate::theme::{COLOR_GREEN, COLOR_ORANGE, COLOR_RED, COLOR_YELLOW};
    use chrono::Local;

    fn pixel(rgba: &[u8], x: usize, y: usize) -> [u8; 4] {
        let i = (y * ICON_SIZE as usize + x) * 4;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    }

    #[test]
    fn render_meter_icon_returns_exact_rgba_len() {
        let expected_len = (ICON_SIZE * ICON_SIZE * 4) as usize;
        for (p5, pwk) in [
            (None, None),
            (Some(0), Some(0)),
            (Some(50), Some(50)),
            (Some(100), Some(100)),
        ] {
            let rgba = render_meter_icon(p5, pwk);
            assert_eq!(rgba.len(), expected_len, "bad len for ({p5:?}, {pwk:?})");
        }
    }

    #[test]
    fn render_meter_icon_border_colors_match_tiers() {
        // 100% WK -> all 4 sides green
        let full = render_meter_icon(Some(100), Some(100));
        assert_eq!(pixel(&full, 32, 62), COLOR_GREEN); // bottom
        assert_eq!(pixel(&full, 62, 32), COLOR_GREEN); // right
        assert_eq!(pixel(&full, 32, 1), COLOR_GREEN); // top
        assert_eq!(pixel(&full, 1, 32), COLOR_GREEN); // left

        // 50% WK -> yellow on bottom & right, track on top & left
        let half = render_meter_icon(Some(50), Some(50));
        assert_eq!(pixel(&half, 32, 62), COLOR_YELLOW); // bottom
        assert_eq!(pixel(&half, 62, 32), COLOR_YELLOW); // right
        assert_eq!(pixel(&half, 32, 1), COLOR_RING_TRACK); // top unfilled
        assert_eq!(pixel(&half, 1, 32), COLOR_RING_TRACK); // left unfilled

        // 30% WK -> orange on bottom & lower right, track on top & left
        let orange = render_meter_icon(Some(30), Some(30));
        assert_eq!(pixel(&orange, 32, 62), COLOR_ORANGE); // bottom
        assert_eq!(pixel(&orange, 32, 1), COLOR_RING_TRACK); // top unfilled

        // 15% WK -> red on left half of bottom, track on right/top/left
        let red = render_meter_icon(Some(15), Some(15));
        assert_eq!(pixel(&red, 10, 62), COLOR_RED); // bottom active
        assert_eq!(pixel(&red, 55, 62), COLOR_RING_TRACK); // bottom unfilled
        assert_eq!(pixel(&red, 62, 32), COLOR_RING_TRACK); // right unfilled

        // 0% WK -> entire border is track
        let empty = render_meter_icon(Some(0), Some(0));
        assert_eq!(pixel(&empty, 32, 62), COLOR_RING_TRACK);
        assert_eq!(pixel(&empty, 62, 32), COLOR_RING_TRACK);
        assert_eq!(pixel(&empty, 32, 1), COLOR_RING_TRACK);
        assert_eq!(pixel(&empty, 1, 32), COLOR_RING_TRACK);
    }

    #[test]
    fn render_meter_icon_center_has_bright_white_digits() {
        for p5 in [None, Some(0), Some(50), Some(100)] {
            let rgba = render_meter_icon(p5, Some(75));
            let mut bright_count = 0usize;
            for y in 12..52 {
                for x in 10..54 {
                    let [r, g, b, a] = pixel(&rgba, x, y);
                    if a == 255 && r > 220 && g > 220 && b > 220 {
                        bright_count += 1;
                    }
                }
            }
            assert!(
                bright_count >= 20,
                "expected bright white center pixels for {p5:?}, got {bright_count}"
            );
        }
    }

    #[test]
    fn truncate_tooltip_respects_max_len_with_thai_utf8() {
        let short = "5H: 80% อัปเดต 12:00";
        assert_eq!(truncate_tooltip(short), short);

        let exact: String = "ก".repeat(MAX_TOOLTIP_LEN);
        assert_eq!(truncate_tooltip(&exact), exact);

        let long_thai = format!("ทดสอบภาษาไทย_{}", "ข".repeat(200));
        let truncated = truncate_tooltip(&long_thai);
        assert_eq!(truncated.chars().count(), MAX_TOOLTIP_LEN);
        assert!(truncated.ends_with('…'));
    }

    #[test]
    fn build_combined_tooltip_normal_and_error() {
        let err_snap = UsageSnapshot {
            agy_5h: QuotaItem::new("Gemini 5H"),
            agy_wk: QuotaItem::new("Gemini WK"),
            providers: Vec::new(),
            updated_at: None,
            agy_error: Some("boom".to_string()),
        };
        let err_tip = build_combined_tooltip(&err_snap);
        assert_eq!(err_tip, "agy: โหลดไม่ได้\nคลิกขวาเพื่อลองรีเฟรช");

        let ok_snap = UsageSnapshot {
            agy_5h: QuotaItem {
                label: "Gemini 5H".to_string(),
                pct: Some(84),
                detail: String::new(),
                reset_time: Some("2026-12-30T15:00:00Z".to_string()),
                status_text: "N/A".to_string(),
            },
            agy_wk: QuotaItem {
                label: "Gemini WK".to_string(),
                pct: Some(42),
                detail: String::new(),
                reset_time: Some("2027-01-03T00:00:00Z".to_string()),
                status_text: "N/A".to_string(),
            },
            providers: vec![
                ProviderQuota {
                    name: "GitHub Copilot".to_string(),
                    items: vec![
                        QuotaItem {
                            label: "Chat".to_string(),
                            pct: Some(100),
                            detail: String::new(),
                            reset_time: None,
                            status_text: "ไม่จำกัด".to_string(),
                        },
                        QuotaItem {
                            label: "Completions".to_string(),
                            pct: Some(74),
                            detail: "736/1000".to_string(),
                            reset_time: None,
                            status_text: "N/A".to_string(),
                        },
                    ],
                    note: String::new(),
                    available: true,
                },
                ProviderQuota {
                    name: "OpenAI / Codex".to_string(),
                    items: vec![QuotaItem {
                        label: "5H Limit".to_string(),
                        pct: Some(65),
                        detail: String::new(),
                        reset_time: None,
                        status_text: "N/A".to_string(),
                    }],
                    note: String::new(),
                    available: true,
                },
                ProviderQuota {
                    name: "Claude / Claude Code".to_string(),
                    items: vec![QuotaItem {
                        label: "5H Limit".to_string(),
                        pct: Some(55),
                        detail: String::new(),
                        reset_time: None,
                        status_text: "N/A".to_string(),
                    }],
                    note: String::new(),
                    available: true,
                },
            ],
            updated_at: Some(Local::now()),
            agy_error: None,
        };
        let tip = build_combined_tooltip(&ok_snap);
        assert!(tip.chars().count() <= MAX_TOOLTIP_LEN);
        assert!(tip.contains("5H (ตัวเลข): 84%"));
        assert!(tip.contains("WK (กรอบ): 42%"));
        assert!(tip.contains("Copilot: Chat 100% Comp 74%"));
        assert!(tip.contains("OAI: 65%"));
        assert!(tip.contains("Claude: 55%"));
        // With all 3 providers + full date resets, tooltip exceeds 127 chars and truncates cleanly
        assert!(tip.ends_with('…'));

        // Shorter normal snapshot fits completely and includes the updated timestamp
        let short_snap = UsageSnapshot {
            agy_5h: QuotaItem {
                label: "Gemini 5H".to_string(),
                pct: Some(84),
                detail: String::new(),
                reset_time: None,
                status_text: "N/A".to_string(),
            },
            agy_wk: QuotaItem {
                label: "Gemini WK".to_string(),
                pct: Some(42),
                detail: String::new(),
                reset_time: None,
                status_text: "N/A".to_string(),
            },
            providers: vec![ok_snap.providers[0].clone()],
            updated_at: Some(Local::now()),
            agy_error: None,
        };
        let short_tip = build_combined_tooltip(&short_snap);
        assert!(short_tip.chars().count() <= MAX_TOOLTIP_LEN);
        assert!(short_tip.contains("Copilot: Chat 100% Comp 74%"));
        assert!(short_tip.contains("อัปเดต "));
    }
}
