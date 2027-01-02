//! Frameless dark tabbed egui popup UI for ai-quota-tray.

#![allow(dead_code)]

mod helpers;
mod widgets;

use egui::{Align, Color32, CornerRadius, Key, Layout, Margin, RichText, Stroke, Vec2};

use crate::analytics::TodaySummary;
use crate::dashboard_ui::widgets::{format_tokens_compact, format_usd};
use crate::providers::UsageSnapshot;
use crate::theme::{
    get_last_popup_tab, hex_for_percent, set_last_popup_tab, HEX_BG, HEX_CARD, HEX_MUTED,
    HEX_ORANGE, HEX_TEXT,
};

pub use helpers::{get_work_area, install_thai_fonts};
use helpers::{bold_font, format_reset_thai, parse_hex_color, regular_font};
use widgets::{draw_divider, draw_striped_progress_bar, find_provider};

pub const POPUP_WIDTH: f32 = 400.0;

const POPUP_CORNER_RADIUS: u8 = 14;
const PILL_TRACK_RADIUS: u8 = 16;
const PILL_ITEM_RADIUS: u8 = 13;
const HEX_TAB_ACTIVE: &str = "#3A3A42";
const HEX_DIVIDER: &str = "#26262B";
const HEX_OUTER_BORDER: &str = "#2E2E36";

const TAB_DEFS: [(&str, &str, &str); 4] = [
    ("agy", "agy", "antigravity"),
    ("copilot", "Copilot", "copilot"),
    ("openai", "OpenAI", "openai"),
    ("claude", "Claude", "claude"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupAction {
    None,
    Close,
    Refresh,
    OpenSetup,
    OpenDashboard,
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
        today_summary: Option<&TodaySummary>,
    ) -> PopupAction {
        let mut action = PopupAction::None;

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            return PopupAction::Close;
        }

        let bg = parse_hex_color(HEX_BG);
        let card = parse_hex_color(HEX_CARD);
        let border = parse_hex_color(HEX_OUTER_BORDER);
        let text = parse_hex_color(HEX_TEXT);
        let muted = parse_hex_color(HEX_MUTED);
        let tab_active = parse_hex_color(HEX_TAB_ACTIVE);
        let divider = parse_hex_color(HEX_DIVIDER);

        let outer_frame = egui::Frame::new()
            .fill(bg)
            .corner_radius(CornerRadius::same(POPUP_CORNER_RADIUS))
            .stroke(Stroke::new(1.0_f32, border))
            .inner_margin(Margin::same(0));

        egui::CentralPanel::default()
            .frame(outer_frame)
            .show(ctx, |ui| {
                ui.set_width(POPUP_WIDTH - 2.0);
                ui.spacing_mut().item_spacing = Vec2::ZERO;

                // Top segmented pill tab bar (full-width, no close button)
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin {
                        left: 12,
                        right: 12,
                        top: 12,
                        bottom: 6,
                    })
                    .show(ui, |ui| {
                        let track_frame = egui::Frame::new()
                            .fill(card)
                            .corner_radius(CornerRadius::same(PILL_TRACK_RADIUS))
                            .inner_margin(Margin::same(3));

                        track_frame.show(ui, |ui| {
                            let tab_gap = 2.0_f32;
                            let count = TAB_DEFS.len() as f32;
                            let inner_w = ui.available_width();
                            let tab_w = ((inner_w - tab_gap * (count - 1.0)) / count).max(40.0);

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(tab_gap, 0.0);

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
                                        .corner_radius(CornerRadius::same(PILL_ITEM_RADIUS))
                                        .min_size(Vec2::new(tab_w, 26.0));

                                    let resp = ui.add(btn);
                                    if resp.clicked() {
                                        self.set_active_tab(key);
                                    }
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                }
                            });
                        });
                    });

                // Body
                let token = TAB_DEFS
                    .iter()
                    .find(|(k, _, _)| *k == self.active_tab)
                    .map(|(_, _, t)| *t)
                    .unwrap_or("antigravity");
                let prov = find_provider(snap, token);

                if snap.providers.is_empty() {
                    egui::Frame::new()
                        .fill(Color32::TRANSPARENT)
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
                        .fill(Color32::TRANSPARENT)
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
                    let left_col_w = 104.0;
                    let col_gap = 12.0;
                    let bar_w = (POPUP_WIDTH - 2.0 - 28.0 - left_col_w - col_gap).max(120.0);
                    let bar_h = 14.0;

                    egui::Frame::new()
                        .fill(Color32::TRANSPARENT)
                        .inner_margin(Margin {
                            left: 14,
                            right: 14,
                            top: 10,
                            bottom: 12,
                        })
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(0.0, 14.0);

                                for item in &prov.items {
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
                                }
                            });
                        });
                }

                // One-line token summary bar under the `agy` tab
                if self.active_tab == "agy" {
                    egui::Frame::new()
                        .fill(Color32::TRANSPARENT)
                        .inner_margin(Margin::symmetric(14, 0))
                        .show(ui, |ui| {
                            draw_divider(ui, divider);
                        });

                    egui::Frame::new()
                        .fill(Color32::TRANSPARENT)
                        .inner_margin(Margin {
                            left: 14,
                            right: 12,
                            top: 7,
                            bottom: 7,
                        })
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let summary_text = match today_summary {
                                    Some(s) => format!(
                                        "Today: {} (~{}) · Cache {:.0}%",
                                        format_tokens_compact(s.total_tokens),
                                        format_usd(s.estimated_cost_usd),
                                        s.cache_hit_pct.clamp(0.0, 100.0)
                                    ),
                                    None => "Today: -- · Cache --".to_owned(),
                                };
                                ui.label(
                                    RichText::new(summary_text)
                                        .font(regular_font(11.0))
                                        .color(muted),
                                );

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let dash_btn = egui::Button::new(
                                        RichText::new("Dashboard ↗")
                                            .font(bold_font(11.0))
                                            .color(text),
                                    )
                                    .fill(tab_active)
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(8))
                                    .min_size(Vec2::new(84.0, 22.0));

                                    let resp = ui.add(dash_btn);
                                    if resp.clicked() {
                                        action = PopupAction::OpenDashboard;
                                    }
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                });
                            });

                            if let Some(s) = today_summary {
                                if s.bloated_chats_today > 0 {
                                    ui.add_space(4.0);
                                    let warn_text = format!(
                                        "พบ {} แชทวันนี้ใช้ Token บวมผิดปกติ — กด Dashboard เพื่อดู",
                                        s.bloated_chats_today
                                    );
                                    ui.label(
                                        RichText::new(warn_text)
                                            .font(regular_font(10.5))
                                            .color(parse_hex_color(HEX_ORANGE)),
                                    );
                                }
                            }
                        });
                }

                // Subtle inset divider separating footer
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin::symmetric(14, 0))
                    .show(ui, |ui| {
                        draw_divider(ui, divider);
                    });

                // Footer
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin {
                        left: 14,
                        right: 14,
                        top: 8,
                        bottom: 10,
                    })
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
