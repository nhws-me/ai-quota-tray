//! Friendly one-click setup wizard UI for ai-quota-tray (plain Thai, no jargon).

#![allow(dead_code)]

mod checks;
mod installer;
mod widgets;

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use egui::{
    Align, CentralPanel, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Stroke,
};

use crate::theme::{HEX_BG, HEX_BORDER, HEX_MUTED, HEX_TEXT};

use checks::collect_all_statuses;
use installer::{install_antigravity, run_batch_setup, run_single_copilot, run_single_openai};
use widgets::{
    hex_to_color32, is_checking, render_service_card, styled_button, tone_color, tone_title,
    AllStatuses, ServiceState, ServiceStatus, StatusTone, WorkerMsg, HEX_ACCENT, HEX_ACCENT_HOVER,
    HEX_BTN_SECONDARY, HEX_BTN_SECONDARY_HOVER, HEX_STATUS_BG,
};

pub const SETUP_WIDTH: f32 = 560.0;
pub const SETUP_HEIGHT: f32 = 640.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupAction {
    None,
    Close,
}

pub struct SetupState {
    use_agy: bool,
    use_copilot: bool,
    use_openai: bool,
    statuses: AllStatuses,
    status_title: String,
    status_msg: String,
    status_tone: StatusTone,
    busy: bool,
    refresh_requested: bool,
    rx: Option<Receiver<WorkerMsg>>,
}

impl Default for SetupState {
    fn default() -> Self {
        Self::new()
    }
}

impl SetupState {
    /// Creates a new setup wizard state and starts an initial non-blocking status check.
    pub fn new() -> Self {
        let mut state = Self {
            use_agy: true,
            use_copilot: true,
            use_openai: false,
            statuses: AllStatuses {
                agy: ServiceStatus::checking(
                    "เป็นตัวหลักสำหรับแสดงตัวเลขโควต้าบนแถบมุมขวาล่าง",
                ),
                copilot: ServiceStatus::checking(
                    "สำหรับผู้ที่สมัคร GitHub Copilot และต้องการดูโควต้า",
                ),
                openai: ServiceStatus::checking(
                    "สำหรับผู้ที่ใช้งาน ChatGPT / Codex และต้องการดูโควต้า",
                ),
            },
            status_title: "สถานะการทำงาน".to_string(),
            status_msg: "กำลังตรวจสอบสถานะล่าสุด...".to_string(),
            status_tone: StatusTone::Info,
            busy: false,
            refresh_requested: false,
            rx: None,
        };
        state.start_recheck_task(false);
        state
    }

    /// Triggers a non-blocking recheck of all service statuses.
    pub fn trigger_recheck(&mut self) {
        if self.busy {
            return;
        }
        self.set_status("กำลังตรวจสอบสถานะล่าสุด...", StatusTone::Info);
        self.start_recheck_task(true);
    }

    /// Returns `true` once after a background install or recheck completes so the host can refresh quotas.
    pub fn take_refresh_requested(&mut self) -> bool {
        let val = self.refresh_requested;
        self.refresh_requested = false;
        val
    }

    /// Renders the setup wizard window contents.
    pub fn render_ui(&mut self, ctx: &egui::Context) -> SetupAction {
        self.poll_worker();

        if self.busy {
            ctx.request_repaint_after(Duration::from_millis(100));
        }

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return SetupAction::Close;
        }

        let mut action = SetupAction::None;
        let bg = hex_to_color32(HEX_BG);
        let text_color = hex_to_color32(HEX_TEXT);
        let muted = hex_to_color32(HEX_MUTED);
        let border = hex_to_color32(HEX_BORDER);
        let status_bg = hex_to_color32(HEX_STATUS_BG);
        let accent = hex_to_color32(HEX_ACCENT);
        let accent_hover = hex_to_color32(HEX_ACCENT_HOVER);
        let btn_sec = hex_to_color32(HEX_BTN_SECONDARY);
        let btn_sec_hover = hex_to_color32(HEX_BTN_SECONDARY_HOVER);

        let mut trigger_batch = false;
        let mut trigger_recheck = false;
        let mut trigger_agy = false;
        let mut trigger_copilot = false;
        let mut trigger_openai = false;

        let panel_frame = Frame::NONE
            .fill(bg)
            .inner_margin(Margin::symmetric(22, 18));

        CentralPanel::default().frame(panel_frame).show(ctx, |ui| {
            // Header
            ui.label(
                RichText::new("ตั้งค่าบริการ AI แบบง่าย")
                    .size(20.0)
                    .strong()
                    .color(text_color),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "เลือกบริการที่คุณใช้งาน แล้วกดปุ่มสีฟ้าด้านล่าง ระบบจะช่วยติดตั้งและพาเข้าสู่ระบบให้ทีละขั้นตอน",
                )
                .size(12.5)
                .color(muted),
            );
            ui.add_space(12.0);

            // Scrollable cards area
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height((ui.available_height() - 140.0).max(160.0))
                .show(ui, |ui| {
                    let agy_btn = if self.statuses.agy.state != ServiceState::Ready
                        && !is_checking(&self.statuses.agy)
                    {
                        Some("ติดตั้งให้อัตโนมัติ")
                    } else {
                        None
                    };
                    if render_service_card(
                        ui,
                        "Antigravity (ตัวหลัก)",
                        &self.statuses.agy,
                        Some(&mut self.use_agy),
                        agy_btn,
                        !self.busy,
                    ) {
                        trigger_agy = true;
                    }
                    ui.add_space(8.0);

                    let cop_btn = if is_checking(&self.statuses.copilot) {
                        None
                    } else {
                        match self.statuses.copilot.state {
                            ServiceState::Missing => Some("ติดตั้งและเข้าสู่ระบบ"),
                            ServiceState::NeedsLogin => Some("เข้าสู่ระบบ GitHub"),
                            ServiceState::Ready => None,
                        }
                    };
                    if render_service_card(
                        ui,
                        "GitHub Copilot",
                        &self.statuses.copilot,
                        Some(&mut self.use_copilot),
                        cop_btn,
                        !self.busy,
                    ) {
                        trigger_copilot = true;
                    }
                    ui.add_space(8.0);

                    let oai_btn = if is_checking(&self.statuses.openai) {
                        None
                    } else {
                        match self.statuses.openai.state {
                            ServiceState::Missing => Some("ติดตั้งและเตรียมใช้งาน"),
                            ServiceState::NeedsLogin => Some("เปิดหน้าเข้าสู่ระบบ"),
                            ServiceState::Ready => None,
                        }
                    };
                    if render_service_card(
                        ui,
                        "OpenAI / Codex",
                        &self.statuses.openai,
                        Some(&mut self.use_openai),
                        oai_btn,
                        !self.busy,
                    ) {
                        trigger_openai = true;
                    }
                    ui.add_space(8.0);

                    let claude_status = ServiceStatus {
                        state: ServiceState::Missing,
                        label: "ยังไม่รองรับการดึงตัวเลขอัตโนมัติ".to_string(),
                        color_hex: HEX_MUTED,
                        detail: "รุ่นนี้ยังดึงโควต้าจาก Claude โดยตรงไม่ได้ แต่โควต้า Claude ที่ใช้ผ่าน Antigravity จะแสดงอยู่ในช่อง Antigravity อยู่แล้วครับ".to_string(),
                        missing_hint: String::new(),
                        exe_path: None,
                    };
                    render_service_card(
                        ui,
                        "Claude / Claude Code",
                        &claude_status,
                        None,
                        None,
                        false,
                    );
                });

            ui.add_space(10.0);

            // Status box
            let status_color = tone_color(self.status_tone);
            Frame::NONE
                .fill(status_bg)
                .stroke(Stroke::new(1.0_f32, border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(&self.status_title)
                            .size(11.5)
                            .strong()
                            .color(muted),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(&self.status_msg)
                            .size(12.5)
                            .color(status_color),
                    );
                });

            ui.add_space(12.0);

            // Bottom action buttons
            ui.horizontal(|ui| {
                let primary_resp = ui.add_enabled(
                    !self.busy,
                    styled_button(
                        "ติดตั้งและตั้งค่าที่เลือกทีเดียว",
                        Color32::WHITE,
                        accent,
                        accent_hover,
                        16.0,
                        8.0,
                        true,
                    ),
                );
                if primary_resp.clicked() {
                    trigger_batch = true;
                }

                ui.add_space(6.0);

                let recheck_resp = ui.add_enabled(
                    !self.busy,
                    styled_button(
                        "ตรวจสอบอีกครั้ง",
                        text_color,
                        btn_sec,
                        btn_sec_hover,
                        14.0,
                        8.0,
                        false,
                    ),
                );
                if recheck_resp.clicked() {
                    trigger_recheck = true;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let close_btn = egui::Button::new(
                        RichText::new("ปิดหน้าต่าง").size(12.5).color(muted),
                    )
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(5))
                    .min_size(egui::vec2(0.0, 32.0));
                    if ui.add(close_btn).clicked() {
                        action = SetupAction::Close;
                    }
                });
            });
        });

        if trigger_recheck {
            self.trigger_recheck();
        } else if trigger_agy {
            self.start_single_agy();
        } else if trigger_copilot {
            self.start_single_copilot();
        } else if trigger_openai {
            self.start_single_openai();
        } else if trigger_batch {
            self.start_batch();
        }

        action
    }

    fn set_status(&mut self, msg: impl Into<String>, tone: StatusTone) {
        self.status_title = tone_title(tone).to_string();
        self.status_msg = msg.into();
        self.status_tone = tone;
    }

    fn poll_worker(&mut self) {
        let mut finished = false;
        let mut refresh = false;
        let mut msgs = Vec::new();
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                msgs.push(msg);
            }
        }
        for msg in msgs {
            match msg {
                WorkerMsg::Status(text, tone) => self.set_status(text, tone),
                WorkerMsg::Statuses(all) => self.statuses = all,
                WorkerMsg::Finished { request_refresh } => {
                    finished = true;
                    refresh = request_refresh;
                }
            }
        }
        if finished {
            self.busy = false;
            self.rx = None;
            if refresh {
                self.refresh_requested = true;
            }
        }
    }

    fn spawn_worker<F>(&mut self, request_refresh: bool, task: F)
    where
        F: FnOnce(&Sender<WorkerMsg>) + Send + 'static,
    {
        if self.busy {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.busy = true;
        self.rx = Some(rx);
        thread::spawn(move || {
            task(&tx);
            let updated = collect_all_statuses();
            let _ = tx.send(WorkerMsg::Statuses(updated));
            let _ = tx.send(WorkerMsg::Finished { request_refresh });
        });
    }

    fn start_recheck_task(&mut self, request_refresh: bool) {
        self.spawn_worker(request_refresh, |tx| {
            let _ = tx.send(WorkerMsg::Status(
                "ตรวจสอบเสร็จแล้วครับ".to_string(),
                StatusTone::Idle,
            ));
        });
    }

    fn start_single_agy(&mut self) {
        self.set_status(
            "กำลังดาวน์โหลดและติดตั้งตัวเชื่อม Antigravity... กรุณารอสักครู่",
            StatusTone::Info,
        );
        self.spawn_worker(true, |tx| {
            let (ok, msg) = install_antigravity(tx);
            let _ = tx.send(WorkerMsg::Status(
                msg,
                if ok { StatusTone::Ok } else { StatusTone::Err },
            ));
        });
    }

    fn start_single_copilot(&mut self) {
        let exe_hint = self.statuses.copilot.exe_path.clone();
        self.spawn_worker(true, move |tx| run_single_copilot(exe_hint, tx));
    }

    fn start_single_openai(&mut self) {
        let exe_hint = self.statuses.openai.exe_path.clone();
        self.spawn_worker(true, move |tx| run_single_openai(exe_hint, tx));
    }

    fn start_batch(&mut self) {
        if !self.use_agy && !self.use_copilot && !self.use_openai {
            self.set_status(
                "กรุณาติ๊กเลือกบริการที่คุณต้องการตั้งค่าอย่างน้อย 1 รายการครับ",
                StatusTone::Warn,
            );
            return;
        }
        let use_agy = self.use_agy;
        let use_copilot = self.use_copilot;
        let use_openai = self.use_openai;

        self.set_status("กำลังเริ่มติดตั้งและตั้งค่าที่เลือก...", StatusTone::Info);
        self.spawn_worker(true, move |tx| {
            run_batch_setup(use_agy, use_copilot, use_openai, tx)
        });
    }
}
