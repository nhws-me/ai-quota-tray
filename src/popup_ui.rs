//! Frameless dark tabbed egui popup UI for ai-quota-tray.

#![allow(dead_code)]

use std::sync::Arc;

use chrono::{DateTime, Datelike, Local, Weekday};
use egui::{
    Align, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Key, Layout,
    Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2,
};

use crate::providers::{ProviderQuota, UsageSnapshot};
use crate::theme::{
    get_last_popup_tab, hex_for_percent, set_last_popup_tab, HEX_BG, HEX_BORDER, HEX_CARD,
    HEX_MUTED, HEX_TEXT,
};

pub const POPUP_WIDTH: f32 = 400.0;

const HEX_TRACK_BG: &str = "#2D2D35";
const HEX_TRACK_STRIPE: &str = "#3B3B45";
const HEX_TAB_ACTIVE: &str = "#32323A";
const HEX_DIVIDER: &str = "#2E2E36";

const TAB_DEFS: [(&str, &str, &str); 4] = [
    ("agy", "agy", "antigravity"),
    ("copilot", "Copilot", "copilot"),
    ("openai", "OpenAI", "openai"),
    ("claude", "Claude", "claude"),
];

const FONT_REGULAR_NAME: &str = "ibm_plex_sans_thai_regular";
const FONT_BOLD_NAME: &str = "ibm_plex_sans_thai_bold";
const FONT_BOLD_FAMILY: &str = "thai_bold";

const FONT_REGULAR_BYTES: &[u8] = include_bytes!("../fonts/IBMPlexSansThai-Regular.ttf");
const FONT_BOLD_BYTES: &[u8] = include_bytes!("../fonts/IBMPlexSansThai-Bold.ttf");

/// Install bundled IBM Plex Sans Thai fonts so Thai text renders crisply without missing glyphs.
pub fn install_thai_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    fonts.font_data.insert(
        FONT_REGULAR_NAME.to_owned(),
        Arc::new(FontData::from_static(FONT_REGULAR_BYTES)),
    );
    fonts.font_data.insert(
        FONT_BOLD_NAME.to_owned(),
        Arc::new(FontData::from_static(FONT_BOLD_BYTES)),
    );

    if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
        prop.insert(0, FONT_REGULAR_NAME.to_owned());
    }

    let mut bold_chain = vec![FONT_BOLD_NAME.to_owned(), FONT_REGULAR_NAME.to_owned()];
    if let Some(prop) = fonts.families.get(&FontFamily::Proportional) {
        for fallback in prop {
            if fallback != FONT_REGULAR_NAME && fallback != FONT_BOLD_NAME {
                bold_chain.push(fallback.clone());
            }
        }
    }
    fonts
        .families
        .insert(FontFamily::Name(FONT_BOLD_FAMILY.into()), bold_chain);

    ctx.set_fonts(fonts);
}

fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(FONT_BOLD_FAMILY.into()))
}

fn regular_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Return `(left, top, right, bottom)` of the primary monitor work area (excluding Taskbar).
pub fn get_work_area() -> (i32, i32, i32, i32) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETWORKAREA};

        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                (&mut rect as *mut RECT).cast(),
                0,
            )
        };
        if ok != 0 {
            return (rect.left, rect.top, rect.right, rect.bottom);
        }
    }
    (0, 0, 1920, 1032)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupAction {
    None,
    Close,
    Refresh,
    OpenSetup,
}

pub struct PopupState {
    active_tab: String,
}

impl Default for PopupState {
    fn default() -> Self {
        Self::new()
    }
}

impl PopupState {
    pub fn new() -> Self {
        Self {
            active_tab: get_last_popup_tab(),
        }
    }

    pub fn active_tab(&self) -> &str {
        &self.active_tab
    }

    pub fn set_active_tab(&mut self, tab_key: &str) {
        if TAB_DEFS.iter().any(|(k, _, _)| *k == tab_key) {
            self.active_tab = tab_key.to_owned();
            set_last_popup_tab(tab_key);
        }
    }

    pub fn render_ui(
        &mut self,
        ctx: &egui::Context,
        snap: &UsageSnapshot,
        is_refreshing: bool,
    ) -> PopupAction {
        let mut action = PopupAction::None;

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            return PopupAction::Close;
        }

        let bg = parse_hex_color(HEX_BG);
        let card = parse_hex_color(HEX_CARD);
        let border = parse_hex_color(HEX_BORDER);
        let text = parse_hex_color(HEX_TEXT);
        let muted = parse_hex_color(HEX_MUTED);
        let tab_active = parse_hex_color(HEX_TAB_ACTIVE);
        let divider = parse_hex_color(HEX_DIVIDER);

        let outer_frame = egui::Frame::new()
            .fill(bg)
            .stroke(Stroke::new(1.0_f32, border))
            .inner_margin(Margin::same(0));

        egui::CentralPanel::default()
            .frame(outer_frame)
            .show(ctx, |ui| {
                ui.set_width(POPUP_WIDTH - 2.0);
                ui.spacing_mut().item_spacing = Vec2::ZERO;

                // Top tab bar
                egui::Frame::new()
                    .fill(bg)
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);

                            for (key, label_text, _token) in TAB_DEFS {
                                let is_active = self.active_tab == key;
                                let btn_text = RichText::new(label_text)
                                    .font(if is_active {
                                        bold_font(12.5)
                                    } else {
                                        regular_font(12.5)
                                    })
                                    .color(if is_active { text } else { muted });

                                let btn = egui::Button::new(btn_text)
                                    .fill(if is_active {
                                        tab_active
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(4))
                                    .min_size(Vec2::new(0.0, 26.0));

                                let resp = ui.add(btn);
                                if resp.clicked() {
                                    self.set_active_tab(key);
                                }
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let close_btn = egui::Button::new(
                                    RichText::new("✕").font(regular_font(13.0)).color(muted),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::new(26.0, 26.0));

                                let resp = ui.add(close_btn);
                                if resp.clicked() {
                                    action = PopupAction::Close;
                                }
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                            });
                        });
                    });

                draw_divider(ui, divider);

                // Body
                let token = TAB_DEFS
                    .iter()
                    .find(|(k, _, _)| *k == self.active_tab)
                    .map(|(_, _, t)| *t)
                    .unwrap_or("antigravity");
                let prov = find_provider(snap, token);

                if snap.providers.is_empty() {
                    egui::Frame::new()
                        .fill(bg)
                        .inner_margin(Margin::symmetric(16, 18))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("กำลังโหลดข้อมูล...")
                                    .font(regular_font(12.5))
                                    .color(muted),
                            );
                        });
                } else if prov.is_none()
                    || !prov.is_some_and(|p| p.available && !p.items.is_empty())
                {
                    let title_txt = prov
                        .map(|p| p.name.as_str())
                        .unwrap_or(self.active_tab.as_str());
                    let note_txt = prov
                        .map(|p| p.note.as_str())
                        .filter(|s| !s.is_empty())
                        .unwrap_or("ยังไม่มีข้อมูลโควต้าสำหรับค่ายนี้");

                    egui::Frame::new()
                        .fill(bg)
                        .inner_margin(Margin::symmetric(16, 16))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(0.0, 4.0);
                                ui.label(
                                    RichText::new(title_txt)
                                        .font(bold_font(13.5))
                                        .color(text),
                                );
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(note_txt)
                                            .font(regular_font(12.5))
                                            .color(muted),
                                    )
                                    .wrap(),
                                );
                            });
                        });
                } else if let Some(prov) = prov {
                    // Provider subtitle bar
                    egui::Frame::new()
                        .fill(card)
                        .inner_margin(Margin::symmetric(14, 6))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(&prov.name)
                                    .font(bold_font(12.5))
                                    .color(text),
                            );
                        });

                    draw_divider(ui, divider);

                    let left_col_w = 104.0;
                    let col_gap = 12.0;
                    let bar_w = (POPUP_WIDTH - 2.0 - 28.0 - left_col_w - col_gap).max(120.0);
                    let bar_h = 14.0;

                    for (idx, item) in prov.items.iter().enumerate() {
                        if idx > 0 {
                            draw_divider(ui, divider);
                        }

                        egui::Frame::new()
                            .fill(bg)
                            .inner_margin(Margin::symmetric(14, 11))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(col_gap, 0.0);

                                    // Left column: label + big bold % left / status text
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(left_col_w, 0.0),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            ui.set_min_width(left_col_w);
                                            ui.set_max_width(left_col_w);
                                            ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);

                                            ui.label(
                                                RichText::new(&item.label)
                                                    .font(bold_font(12.5))
                                                    .color(text),
                                            );

                                            let val_color =
                                                parse_hex_color(hex_for_percent(item.pct));

                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing =
                                                    Vec2::new(4.0, 0.0);
                                                if let Some(pct) = item.pct {
                                                    ui.label(
                                                        RichText::new(format!("{pct}%"))
                                                            .font(bold_font(22.0))
                                                            .color(text),
                                                    );
                                                    ui.with_layout(
                                                        Layout::left_to_right(Align::BOTTOM),
                                                        |ui| {
                                                            ui.add_space(0.0);
                                                            ui.label(
                                                                RichText::new("เหลือ")
                                                                    .font(regular_font(11.0))
                                                                    .color(muted),
                                                            );
                                                        },
                                                    );
                                                } else {
                                                    let status = if item.status_text.is_empty() {
                                                        "N/A"
                                                    } else {
                                                        item.status_text.as_str()
                                                    };
                                                    ui.label(
                                                        RichText::new(status)
                                                            .font(bold_font(15.5))
                                                            .color(val_color),
                                                    );
                                                }
                                            });
                                        },
                                    );

                                    // Right column: rounded striped bar + reset text below
                                    ui.vertical(|ui| {
                                        ui.set_min_width(bar_w);
                                        ui.set_max_width(bar_w);
                                        ui.spacing_mut().item_spacing = Vec2::new(0.0, 5.0);
                                        ui.add_space(6.0);

                                        if let Some(pct) = item.pct {
                                            let val_color =
                                                parse_hex_color(hex_for_percent(item.pct));
                                            draw_striped_progress_bar(
                                                ui, bar_w, bar_h, pct, val_color,
                                            );
                                        }

                                        let mut meta_parts = Vec::new();
                                        if let Some(rt) = item.reset_time.as_deref() {
                                            let formatted = format_reset_thai(Some(rt));
                                            if !formatted.is_empty() {
                                                meta_parts.push(formatted);
                                            }
                                        }
                                        if !item.detail.is_empty() {
                                            meta_parts.push(item.detail.clone());
                                        }

                                        if !meta_parts.is_empty() {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(meta_parts.join(" · "))
                                                        .font(regular_font(11.0))
                                                        .color(muted),
                                                )
                                                .wrap(),
                                            );
                                        }
                                    });
                                });
                            });
                    }
                }

                draw_divider(ui, divider);

                // Footer
                egui::Frame::new()
                    .fill(bg)
                    .inner_margin(Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let footer_text = if is_refreshing {
                                "กำลังรีเฟรช...".to_owned()
                            } else if let Some(updated_at) = snap.updated_at {
                                format!("อัปเดต {}", updated_at.format("%H:%M"))
                            } else {
                                "กำลังโหลด...".to_owned()
                            };

                            ui.label(
                                RichText::new(footer_text)
                                    .font(regular_font(11.0))
                                    .color(muted),
                            );

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                                let setup_btn = egui::Button::new(
                                    RichText::new("⚙").font(regular_font(14.0)).color(muted),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::new(26.0, 24.0));

                                let setup_resp = ui.add(setup_btn);
                                if setup_resp.clicked() {
                                    action = PopupAction::OpenSetup;
                                }
                                if setup_resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }

                                let refresh_btn = egui::Button::new(
                                    RichText::new("↻").font(regular_font(14.0)).color(muted),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::new(26.0, 24.0));

                                let refresh_resp = ui.add(refresh_btn);
                                if refresh_resp.clicked() {
                                    action = PopupAction::Refresh;
                                }
                                if refresh_resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                            });
                        });
                    });
            });

        action
    }
}

fn draw_divider(ui: &mut egui::Ui, color: Color32) {
    let width = ui.available_width().max(1.0);
    let (rect, _resp) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, color);
}

fn draw_striped_progress_bar(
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

fn find_provider<'a>(snap: &'a UsageSnapshot, match_token: &str) -> Option<&'a ProviderQuota> {
    let token = match_token.to_lowercase();
    snap.providers
        .iter()
        .find(|p| p.name.to_lowercase().contains(&token))
}

pub(crate) fn parse_hex_color(hex: &str) -> Color32 {
    let h = hex.trim().trim_start_matches('#');
    match h.len() {
        6 => {
            let r = u8::from_str_radix(&h[0..2], 16).ok();
            let g = u8::from_str_radix(&h[2..4], 16).ok();
            let b = u8::from_str_radix(&h[4..6], 16).ok();
            match (r, g, b) {
                (Some(r), Some(g), Some(b)) => Color32::from_rgb(r, g, b),
                _ => Color32::GRAY,
            }
        }
        8 => {
            let r = u8::from_str_radix(&h[0..2], 16).ok();
            let g = u8::from_str_radix(&h[2..4], 16).ok();
            let b = u8::from_str_radix(&h[4..6], 16).ok();
            let a = u8::from_str_radix(&h[6..8], 16).ok();
            match (r, g, b, a) {
                (Some(r), Some(g), Some(b), Some(a)) => Color32::from_rgba_unmultiplied(r, g, b, a),
                _ => Color32::GRAY,
            }
        }
        _ => Color32::GRAY,
    }
}

pub(crate) fn format_reset_thai(iso_str: Option<&str>) -> String {
    format_reset_thai_at(iso_str, Local::now())
}

fn thai_weekday_short(weekday: Weekday) -> &'static str {
    match weekday {
        Weekday::Mon => "จ.",
        Weekday::Tue => "อ.",
        Weekday::Wed => "พ.",
        Weekday::Thu => "พฤ.",
        Weekday::Fri => "ศ.",
        Weekday::Sat => "ส.",
        Weekday::Sun => "อา.",
    }
}

pub(crate) fn format_reset_thai_at(iso_str: Option<&str>, now: DateTime<Local>) -> String {
    let raw = match iso_str {
        Some(s) if !s.trim().is_empty() => s.trim(),
        _ => return String::new(),
    };
    let parsed = match DateTime::parse_from_rfc3339(raw) {
        Ok(dt) => dt,
        Err(_) => return format!("รีเซ็ต: {raw}"),
    };
    let local_dt = parsed.with_timezone(&Local);
    let total_sec = (local_dt - now).num_seconds();

    let clock = if local_dt.date_naive() != now.date_naive() {
        format!(
            "{} {}",
            thai_weekday_short(local_dt.weekday()),
            local_dt.format("%H:%M")
        )
    } else {
        local_dt.format("%H:%M").to_string()
    };

    if total_sec <= 0 {
        return format!("กำลังรีเซ็ต ({clock})");
    }

    let days = total_sec / 86_400;
    let hours = (total_sec % 86_400) / 3_600;
    let minutes = (total_sec % 3_600) / 60;

    let dur = if days > 0 {
        if hours > 0 {
            format!("{days}d {hours}h")
        } else {
            format!("{days}d")
        }
    } else if hours > 0 {
        if minutes > 0 {
            format!("{hours}h {minutes}m")
        } else {
            format!("{hours}h")
        }
    } else {
        format!("{minutes}m")
    };

    format!("รีเซ็ตอีก {dur} ({clock})")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration as ChronoDuration;

    #[test]
    fn parse_hex_color_valid_and_invalid() {
        assert_eq!(parse_hex_color("#1C1C1F"), Color32::from_rgb(0x1C, 0x1C, 0x1F));
        assert_eq!(parse_hex_color("4ADE80"), Color32::from_rgb(0x4A, 0xDE, 0x80));
        assert_eq!(
            parse_hex_color("#11223380"),
            Color32::from_rgba_unmultiplied(0x11, 0x22, 0x33, 0x80)
        );
        assert_eq!(parse_hex_color("bad"), Color32::GRAY);
        assert_eq!(parse_hex_color("#ZZZZZZ"), Color32::GRAY);
    }

    #[test]
    fn format_reset_thai_empty_and_invalid() {
        assert_eq!(format_reset_thai(None), "");
        assert_eq!(format_reset_thai(Some("  ")), "");
        assert_eq!(
            format_reset_thai(Some("not-iso")),
            "รีเซ็ต: not-iso"
        );
    }

    #[test]
    fn format_reset_thai_past_and_future_durations() {
        let now = Local::now();

        let past = (now - ChronoDuration::minutes(2)).to_rfc3339();
        let past_text = format_reset_thai_at(Some(&past), now);
        assert!(past_text.starts_with("กำลังรีเซ็ต ("), "got: {past_text}");

        let in_mins = (now + ChronoDuration::minutes(25)).to_rfc3339();
        let min_text = format_reset_thai_at(Some(&in_mins), now);
        assert!(min_text.contains("รีเซ็ตอีก 25m ("), "got: {min_text}");

        let in_hours = (now + ChronoDuration::hours(2) + ChronoDuration::minutes(15)).to_rfc3339();
        let hr_text = format_reset_thai_at(Some(&in_hours), now);
        assert!(hr_text.contains("รีเซ็ตอีก 2h 15m ("), "got: {hr_text}");

        let in_days = (now + ChronoDuration::days(3) + ChronoDuration::hours(4)).to_rfc3339();
        let day_text = format_reset_thai_at(Some(&in_days), now);
        assert!(day_text.contains("รีเซ็ตอีก 3d 4h ("), "got: {day_text}");
    }
}
