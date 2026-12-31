//! UI widgets, styles, and shared state types for the setup wizard.

use std::path::PathBuf;

use egui::{Align, Checkbox, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke, Ui};

use crate::theme::{
    HEX_CARD, HEX_GREEN, HEX_MUTED, HEX_ORANGE, HEX_RED, HEX_TEXT, HEX_YELLOW,
};

pub(super) const HEX_ACCENT: &str = "#2563EB";
pub(super) const HEX_ACCENT_HOVER: &str = "#1D4ED8";
pub(super) const HEX_BTN_SECONDARY: &str = "#33333B";
pub(super) const HEX_BTN_SECONDARY_HOVER: &str = "#44444E";
pub(super) const HEX_STATUS_BG: &str = "#141821";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ServiceState {
    Ready,
    NeedsLogin,
    Missing,
}

#[derive(Debug, Clone)]
pub(super) struct ServiceStatus {
    pub(super) state: ServiceState,
    pub(super) label: String,
    pub(super) color_hex: &'static str,
    pub(super) detail: String,
    pub(super) missing_hint: String,
    pub(super) exe_path: Option<PathBuf>,
}

impl ServiceStatus {
    pub(super) fn checking(detail: &str) -> Self {
        Self {
            state: ServiceState::Missing,
            label: "กำลังตรวจสอบ...".to_string(),
            color_hex: HEX_MUTED,
            detail: detail.to_string(),
            missing_hint: String::new(),
            exe_path: None,
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct AllStatuses {
    pub(super) agy: ServiceStatus,
    pub(super) copilot: ServiceStatus,
    pub(super) openai: ServiceStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StatusTone {
    Idle,
    Info,
    Ok,
    Warn,
    Err,
}

pub(super) enum WorkerMsg {
    Status(String, StatusTone),
    Statuses(AllStatuses),
    Finished { request_refresh: bool },
}

pub(super) fn is_checking(status: &ServiceStatus) -> bool {
    status.label == "กำลังตรวจสอบ..."
}

pub(super) fn tone_title(tone: StatusTone) -> &'static str {
    match tone {
        StatusTone::Idle => "สถานะการทำงาน",
        StatusTone::Info => "กำลังดำเนินการ...",
        StatusTone::Ok => "สำเร็จแล้ว",
        StatusTone::Warn => "ขั้นตอนถัดไป",
        StatusTone::Err => "พบปัญหา",
    }
}

pub(super) fn tone_color(tone: StatusTone) -> Color32 {
    match tone {
        StatusTone::Ok => hex_to_color32(HEX_GREEN),
        StatusTone::Warn => hex_to_color32(HEX_YELLOW),
        StatusTone::Err => hex_to_color32(HEX_RED),
        StatusTone::Idle | StatusTone::Info => hex_to_color32(HEX_TEXT),
    }
}

pub(super) fn hex_to_color32(hex: &str) -> Color32 {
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

pub(super) fn styled_button<'a>(
    text: &'a str,
    fg: Color32,
    bg: Color32,
    _hover_bg: Color32,
    pad_x: f32,
    pad_y: f32,
    bold: bool,
) -> egui::Button<'a> {
    let mut rt = RichText::new(text).size(12.5).color(fg);
    if bold {
        rt = rt.strong();
    }
    egui::Button::new(rt)
        .fill(bg)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(6))
        .min_size(egui::vec2(pad_x * 2.0, pad_y * 2.0 + 16.0))
}

pub(super) fn render_service_card(
    ui: &mut Ui,
    title: &str,
    status: &ServiceStatus,
    check_var: Option<&mut bool>,
    btn_text: Option<&str>,
    enabled: bool,
) -> bool {
    let mut clicked = false;
    let card_bg = hex_to_color32(HEX_CARD);
    let text_color = hex_to_color32(HEX_TEXT);
    let muted = hex_to_color32(HEX_MUTED);
    let orange = hex_to_color32(HEX_ORANGE);
    let status_color = hex_to_color32(status.color_hex);
    let btn_sec = hex_to_color32(HEX_BTN_SECONDARY);
    let btn_sec_hover = hex_to_color32(HEX_BTN_SECONDARY_HOVER);

    Frame::NONE
        .fill(card_bg)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(14, 11))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            ui.horizontal(|ui| {
                if let Some(checked) = check_var {
                    ui.add(Checkbox::without_text(checked));
                }
                ui.label(RichText::new(title).size(14.0).strong().color(text_color));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("● {}", status.label))
                            .size(12.0)
                            .strong()
                            .color(status_color),
                    );
                });
            });

            ui.add_space(4.0);
            ui.label(RichText::new(&status.detail).size(11.5).color(muted));

            if !status.missing_hint.is_empty() {
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!("สิ่งที่ยังขาด: {}", status.missing_hint))
                        .size(11.5)
                        .color(orange),
                );
            }

            if let Some(label) = btn_text {
                ui.add_space(8.0);
                let resp = ui.add_enabled(
                    enabled,
                    styled_button(label, text_color, btn_sec, btn_sec_hover, 12.0, 4.0, true),
                );
                if resp.clicked() {
                    clicked = true;
                }
            }
        });

    clicked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::HEX_BG;

    #[test]
    fn hex_to_color32_parses_known_values() {
        assert_eq!(hex_to_color32(HEX_BG), Color32::from_rgb(28, 28, 31));
        assert_eq!(hex_to_color32(HEX_ACCENT), Color32::from_rgb(37, 99, 235));
        assert_eq!(hex_to_color32("invalid"), Color32::from_rgb(161, 161, 170));
    }

    #[test]
    fn tone_titles_match_thai_copy() {
        assert_eq!(tone_title(StatusTone::Idle), "สถานะการทำงาน");
        assert_eq!(tone_title(StatusTone::Info), "กำลังดำเนินการ...");
        assert_eq!(tone_title(StatusTone::Ok), "สำเร็จแล้ว");
        assert_eq!(tone_title(StatusTone::Warn), "ขั้นตอนถัดไป");
        assert_eq!(tone_title(StatusTone::Err), "พบปัญหา");
    }
}
