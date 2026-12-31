//! Friendly one-click setup wizard UI for ai-quota-tray (plain Thai, no jargon).

#![allow(dead_code)]

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use egui::{
    Align, CentralPanel, Checkbox, Color32, CornerRadius, Frame, Layout, Margin, RichText,
    ScrollArea, Stroke, Ui,
};

use crate::providers::{find_agy_exe, find_exe, find_gh_exe};
use crate::theme::{
    log_error, HEX_BG, HEX_BORDER, HEX_CARD, HEX_GREEN, HEX_MUTED, HEX_ORANGE, HEX_RED, HEX_TEXT,
    HEX_YELLOW,
};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
use crate::theme::CREATE_NO_WINDOW;

#[cfg(windows)]
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

pub const SETUP_WIDTH: f32 = 560.0;
pub const SETUP_HEIGHT: f32 = 640.0;

const HEX_ACCENT: &str = "#2563EB";
const HEX_ACCENT_HOVER: &str = "#1D4ED8";
const HEX_BTN_SECONDARY: &str = "#33333B";
const HEX_BTN_SECONDARY_HOVER: &str = "#44444E";
const HEX_STATUS_BG: &str = "#141821";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupAction {
    None,
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ServiceState {
    Ready,
    NeedsLogin,
    Missing,
}

#[derive(Debug, Clone)]
struct ServiceStatus {
    state: ServiceState,
    label: String,
    color_hex: &'static str,
    detail: String,
    missing_hint: String,
    exe_path: Option<PathBuf>,
}

impl ServiceStatus {
    fn checking(detail: &str) -> Self {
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
struct AllStatuses {
    agy: ServiceStatus,
    copilot: ServiceStatus,
    openai: ServiceStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StatusTone {
    Idle,
    Info,
    Ok,
    Warn,
    Err,
}

enum WorkerMsg {
    Status(String, StatusTone),
    Statuses(AllStatuses),
    Finished { request_refresh: bool },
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
                    let agy_btn = if self.statuses.agy.state != ServiceState::Ready && !is_checking(&self.statuses.agy) {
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
        self.spawn_worker(true, move |tx| {
            let gh_exe = exe_hint.or_else(find_gh_exe);
            let Some(gh_path) = gh_exe else {
                let (ok, msg) = install_winget_pkg("GitHub.cli", "ตัวเชื่อม GitHub", tx);
                if !ok {
                    let _ = tx.send(WorkerMsg::Status(msg, StatusTone::Err));
                    return;
                }
                if let Some(installed) = find_gh_exe() {
                    launch_github_login(&installed, tx);
                } else {
                    let _ = tx.send(WorkerMsg::Status(
                        "ติดตั้งตัวเชื่อม GitHub เสร็จแล้ว กรุณาปิดแล้วเปิดโปรแกรม AI Quota Tray ใหม่ 1 ครั้งแล้วกดเข้าสู่ระบบ"
                            .to_string(),
                        StatusTone::Warn,
                    ));
                }
                return;
            };
            launch_github_login(&gh_path, tx);
        });
    }

    fn start_single_openai(&mut self) {
        let exe_hint = self.statuses.openai.exe_path.clone();
        self.spawn_worker(true, move |tx| {
            let codex_exe = exe_hint.or_else(find_codex_exe);
            let Some(codex_path) = codex_exe else {
                let (ok, msg) = install_openai(tx);
                if !ok {
                    let _ = tx.send(WorkerMsg::Status(msg, StatusTone::Err));
                    return;
                }
                if let Some(installed) = find_codex_exe() {
                    launch_codex_login(&installed, tx);
                } else {
                    let _ = tx.send(WorkerMsg::Status(
                        "ติดตั้งเสร็จแล้ว กรุณาปิดแล้วเปิดโปรแกรมใหม่ 1 ครั้งแล้วกดเปิดหน้าเข้าสู่ระบบ"
                            .to_string(),
                        StatusTone::Warn,
                    ));
                }
                return;
            };
            launch_codex_login(&codex_path, tx);
        });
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
            let mut notes: Vec<String> = Vec::new();
            let mut had_error = false;

            if use_agy {
                let st = check_antigravity_status();
                if st.state != ServiceState::Ready {
                    let (ok, msg) = install_antigravity(tx);
                    notes.push(format!("Antigravity: {msg}"));
                    if !ok {
                        had_error = true;
                    }
                } else {
                    notes.push("Antigravity: พร้อมใช้งานอยู่แล้ว".to_string());
                }
            }

            if use_copilot {
                let st = check_copilot_status();
                match st.state {
                    ServiceState::Missing => {
                        let (ok, msg) = install_winget_pkg("GitHub.cli", "ตัวเชื่อม GitHub", tx);
                        if !ok {
                            had_error = true;
                            notes.push(format!("GitHub Copilot: {msg}"));
                        } else if let Some(gh_exe) = find_gh_exe() {
                            launch_github_login(&gh_exe, tx);
                            notes.push("GitHub Copilot: เปิดหน้าต่างเข้าสู่ระบบให้แล้ว".to_string());
                        } else {
                            notes.push(
                                "GitHub Copilot: ติดตั้งแล้ว กรุณาเปิดโปรแกรมใหม่ 1 ครั้งเพื่อเข้าสู่ระบบ"
                                    .to_string(),
                            );
                        }
                    }
                    ServiceState::NeedsLogin => {
                        if let Some(gh_exe) = st.exe_path {
                            launch_github_login(&gh_exe, tx);
                            notes.push("GitHub Copilot: เปิดหน้าต่างเข้าสู่ระบบให้แล้ว".to_string());
                        }
                    }
                    ServiceState::Ready => {
                        notes.push("GitHub Copilot: พร้อมใช้งานอยู่แล้ว".to_string());
                    }
                }
            }

            if use_openai {
                let st = check_openai_status();
                match st.state {
                    ServiceState::Missing => {
                        let (ok, msg) = install_openai(tx);
                        if !ok {
                            had_error = true;
                            notes.push(format!("OpenAI / Codex: {msg}"));
                        } else if let Some(codex_exe) = find_codex_exe() {
                            launch_codex_login(&codex_exe, tx);
                            notes.push("OpenAI / Codex: เปิดหน้าต่างเข้าสู่ระบบให้แล้ว".to_string());
                        } else {
                            notes.push(
                                "OpenAI / Codex: ติดตั้งแล้ว กรุณาเปิดโปรแกรมใหม่ 1 ครั้งเพื่อเข้าสู่ระบบ"
                                    .to_string(),
                            );
                        }
                    }
                    ServiceState::NeedsLogin => {
                        if let Some(codex_exe) = st.exe_path {
                            launch_codex_login(&codex_exe, tx);
                            notes.push("OpenAI / Codex: เปิดหน้าต่างเข้าสู่ระบบให้แล้ว".to_string());
                        }
                    }
                    ServiceState::Ready => {
                        notes.push("OpenAI / Codex: พร้อมใช้งานอยู่แล้ว".to_string());
                    }
                }
            }

            let summary = notes
                .into_iter()
                .map(|n| format!("• {n}"))
                .collect::<Vec<_>>()
                .join("\n");
            let _ = tx.send(WorkerMsg::Status(
                summary,
                if had_error {
                    StatusTone::Err
                } else {
                    StatusTone::Ok
                },
            ));
        });
    }
}

fn is_checking(status: &ServiceStatus) -> bool {
    status.label == "กำลังตรวจสอบ..."
}

fn tone_title(tone: StatusTone) -> &'static str {
    match tone {
        StatusTone::Idle => "สถานะการทำงาน",
        StatusTone::Info => "กำลังดำเนินการ...",
        StatusTone::Ok => "สำเร็จแล้ว",
        StatusTone::Warn => "ขั้นตอนถัดไป",
        StatusTone::Err => "พบปัญหา",
    }
}

fn tone_color(tone: StatusTone) -> Color32 {
    match tone {
        StatusTone::Ok => hex_to_color32(HEX_GREEN),
        StatusTone::Warn => hex_to_color32(HEX_YELLOW),
        StatusTone::Err => hex_to_color32(HEX_RED),
        StatusTone::Idle | StatusTone::Info => hex_to_color32(HEX_TEXT),
    }
}

fn hex_to_color32(hex: &str) -> Color32 {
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

fn styled_button<'a>(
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

fn render_service_card(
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

// --- Service discovery & status checks ---

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

fn find_npm_exe() -> Option<PathBuf> {
    let extras = [
        PathBuf::from(r"C:\Program Files\nodejs\npm.cmd"),
        PathBuf::from(r"C:\Program Files (x86)\nodejs\npm.cmd"),
    ];
    find_exe("npm", &extras)
}

fn find_codex_exe() -> Option<PathBuf> {
    let mut extras = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let npm_dir = PathBuf::from(appdata).join("npm");
        extras.push(npm_dir.join("codex.cmd"));
        extras.push(npm_dir.join("codex.exe"));
    }
    find_exe("codex", &extras)
}

fn find_winget_exe() -> Option<PathBuf> {
    find_exe("winget", &[])
}

fn check_gh_logged_in(gh_exe: &Path) -> bool {
    run_hidden_cmd(gh_exe, &["auth", "status"], Duration::from_secs(15))
        .map(|(code, _, _)| code == 0)
        .unwrap_or(false)
}

fn dir_has_jsonl(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if dir_has_jsonl(&path) {
                return true;
            }
        } else if path.extension().and_then(|e| e.to_str()) == Some("jsonl") {
            return true;
        }
    }
    false
}

fn has_codex_session_data() -> bool {
    let Some(home) = home_dir() else {
        return false;
    };
    let sessions_dir = home.join(".codex").join("sessions");
    if !sessions_dir.exists() {
        return false;
    }
    dir_has_jsonl(&sessions_dir)
}

fn check_antigravity_status() -> ServiceStatus {
    if let Some(exe) = find_agy_exe() {
        ServiceStatus {
            state: ServiceState::Ready,
            label: "พร้อมใช้งานแล้ว".to_string(),
            color_hex: HEX_GREEN,
            detail: "เชื่อมต่อ Antigravity เรียบร้อย แสดงตัวเลขบนมุมขวาล่างได้ทันที".to_string(),
            missing_hint: String::new(),
            exe_path: Some(exe),
        }
    } else {
        ServiceStatus {
            state: ServiceState::Missing,
            label: "ยังไม่ได้ติดตั้ง".to_string(),
            color_hex: HEX_YELLOW,
            detail: "เป็นตัวหลักสำหรับแสดงตัวเลขโควต้าบนแถบมุมขวาล่าง".to_string(),
            missing_hint: "ยังไม่มีตัวเชื่อม Antigravity ในเครื่องนี้ (กดติดตั้งอัตโนมัติได้เลย)"
                .to_string(),
            exe_path: None,
        }
    }
}

fn check_copilot_status() -> ServiceStatus {
    let Some(gh_exe) = find_gh_exe() else {
        let hint = if find_winget_exe().is_some() {
            "ยังไม่มีตัวเชื่อม GitHub ในเครื่องนี้"
        } else {
            "ไม่พบตัวติดตั้งอัตโนมัติของ Windows ในเครื่องนี้"
        };
        return ServiceStatus {
            state: ServiceState::Missing,
            label: "ยังไม่ได้ติดตั้ง".to_string(),
            color_hex: HEX_MUTED,
            detail: "สำหรับผู้ที่สมัคร GitHub Copilot และต้องการดูโควต้า".to_string(),
            missing_hint: hint.to_string(),
            exe_path: None,
        };
    };

    if !check_gh_logged_in(&gh_exe) {
        return ServiceStatus {
            state: ServiceState::NeedsLogin,
            label: "รอเข้าสู่ระบบ".to_string(),
            color_hex: HEX_YELLOW,
            detail: "ติดตั้งตัวเชื่อมเรียบร้อยแล้ว เหลือแค่กดเข้าสู่ระบบผ่านเบราว์เซอร์".to_string(),
            missing_hint: String::new(),
            exe_path: Some(gh_exe),
        };
    }

    ServiceStatus {
        state: ServiceState::Ready,
        label: "พร้อมใช้งานแล้ว".to_string(),
        color_hex: HEX_GREEN,
        detail: "เข้าสู่ระบบ GitHub แล้ว ระบบจะดึงโควต้า Copilot ให้อัตโนมัติ".to_string(),
        missing_hint: String::new(),
        exe_path: Some(gh_exe),
    }
}

fn check_openai_status() -> ServiceStatus {
    let codex_exe = find_codex_exe();
    let has_data = has_codex_session_data();

    if let Some(exe) = codex_exe {
        if has_data {
            return ServiceStatus {
                state: ServiceState::Ready,
                label: "พร้อมใช้งานแล้ว".to_string(),
                color_hex: HEX_GREEN,
                detail: "พบข้อมูลการใช้งาน OpenAI / Codex ในเครื่องแล้ว".to_string(),
                missing_hint: String::new(),
                exe_path: Some(exe),
            };
        }
        return ServiceStatus {
            state: ServiceState::NeedsLogin,
            label: "รอเข้าสู่ระบบ / ใช้งานครั้งแรก".to_string(),
            color_hex: HEX_YELLOW,
            detail: "ติดตั้งเรียบร้อยแล้ว ต้องเปิดเข้าสู่ระบบและลองคุย 1 ครั้งเพื่อให้มีข้อมูลโควต้า"
                .to_string(),
            missing_hint: String::new(),
            exe_path: Some(exe),
        };
    }

    let hint = if find_npm_exe().is_some() {
        "ยังไม่มีตัวเชื่อม OpenAI ในเครื่องนี้ (กดติดตั้งอัตโนมัติได้เลย)"
    } else if find_winget_exe().is_some() {
        "ยังไม่มีตัวช่วยพื้นฐาน (Node.js) และตัวเชื่อม OpenAI — กดติดตั้งได้เลย ระบบจะลงให้ครบทีเดียว"
    } else {
        "ไม่พบตัวติดตั้งอัตโนมัติของ Windows ในเครื่องนี้"
    };

    ServiceStatus {
        state: ServiceState::Missing,
        label: "ยังไม่ได้ติดตั้ง".to_string(),
        color_hex: HEX_MUTED,
        detail: "สำหรับผู้ที่ใช้งาน ChatGPT / Codex และต้องการดูโควต้า".to_string(),
        missing_hint: hint.to_string(),
        exe_path: None,
    }
}

fn collect_all_statuses() -> AllStatuses {
    AllStatuses {
        agy: check_antigravity_status(),
        copilot: check_copilot_status(),
        openai: check_openai_status(),
    }
}

// --- Subprocess execution helpers ---

fn run_hidden_cmd(exe: &Path, args: &[&str], timeout: Duration) -> Result<(i32, String, String), String> {
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd.spawn().map_err(|e| format!("spawn failed: {e}"))?;

    // Drain stdout/stderr concurrently so verbose output (winget/npm) cannot fill the OS pipe buffer and deadlock.
    let stdout_handle = child.stdout.take().map(|mut out| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = out.read_to_end(&mut buf);
            buf
        })
    });
    let stderr_handle = child.stderr.take().map(|mut err| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = err.read_to_end(&mut buf);
            buf
        })
    });

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    if let Some(h) = stdout_handle {
                        let _ = h.join();
                    }
                    if let Some(h) = stderr_handle {
                        let _ = h.join();
                    }
                    return Err(format!("timeout after {}s", timeout.as_secs()));
                }
                thread::sleep(Duration::from_millis(100));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                if let Some(h) = stdout_handle {
                    let _ = h.join();
                }
                if let Some(h) = stderr_handle {
                    let _ = h.join();
                }
                return Err(format!("wait failed: {e}"));
            }
        }
    };

    let stdout_bytes = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let stderr_bytes = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    let code = status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&stdout_bytes).into_owned();
    let stderr = String::from_utf8_lossy(&stderr_bytes).into_owned();
    Ok((code, stdout, stderr))
}

fn install_antigravity(tx: &Sender<WorkerMsg>) -> (bool, String) {
    let _ = tx.send(WorkerMsg::Status(
        "กำลังดาวน์โหลดและติดตั้งตัวเชื่อม Antigravity... กรุณารอสักครู่".to_string(),
        StatusTone::Info,
    ));
    let ps = Path::new("powershell");
    match run_hidden_cmd(
        ps,
        &[
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            "irm https://antigravity.google/cli/install.ps1 | iex",
        ],
        Duration::from_secs(240),
    ) {
        Ok((0, _, _)) => {
            if find_agy_exe().is_some() {
                (true, "ติดตั้ง Antigravity เรียบร้อยแล้ว".to_string())
            } else {
                (
                    true,
                    "ติดตั้งเสร็จแล้ว หากยังไม่ขึ้นอาจต้องปิดแล้วเปิดโปรแกรมใหม่อีกครั้ง".to_string(),
                )
            }
        }
        Ok((_, stdout, stderr)) => {
            let detail = if !stderr.trim().is_empty() { stderr } else { stdout };
            log_error(&format!("Antigravity install failed: {detail}"));
            (
                false,
                "ติดตั้ง Antigravity ไม่สำเร็จ กรุณาตรวจสอบอินเทอร์เน็ตแล้วลองใหม่อีกครั้ง"
                    .to_string(),
            )
        }
        Err(err) => {
            log_error(&format!("Antigravity install error: {err}"));
            (
                false,
                "เกิดข้อผิดพลาดระหว่างติดตั้ง Antigravity กรุณาลองใหม่อีกครั้ง".to_string(),
            )
        }
    }
}

fn install_winget_pkg(
    pkg_id: &str,
    friendly_name: &str,
    tx: &Sender<WorkerMsg>,
) -> (bool, String) {
    let Some(winget) = find_winget_exe() else {
        return (
            false,
            format!("ไม่สามารถติดตั้ง {friendly_name} อัตโนมัติได้ เพราะไม่พบตัวติดตั้งของ Windows"),
        );
    };
    let _ = tx.send(WorkerMsg::Status(
        format!("กำลังติดตั้ง {friendly_name}... (อาจใช้เวลา 1–2 นาที กรุณาอย่าปิดหน้าต่างนี้)"),
        StatusTone::Info,
    ));
    match run_hidden_cmd(
        &winget,
        &[
            "install",
            "-e",
            "--id",
            pkg_id,
            "--accept-source-agreements",
            "--accept-package-agreements",
            "--silent",
        ],
        Duration::from_secs(360),
    ) {
        Ok((0, _, _)) => (true, format!("ติดตั้ง {friendly_name} เรียบร้อยแล้ว")),
        Ok((code, stdout, stderr)) => {
            let detail = if !stderr.trim().is_empty() { stderr } else { stdout };
            log_error(&format!("winget install {pkg_id} failed ({code}): {detail}"));
            (
                false,
                format!(
                    "ติดตั้ง {friendly_name} ไม่สำเร็จ กรุณาตรวจสอบอินเทอร์เน็ตหรือกดยินยอมหน้าต่างสิทธิ์ของ Windows"
                ),
            )
        }
        Err(err) => {
            log_error(&format!("winget install {pkg_id} error: {err}"));
            (false, format!("เกิดข้อผิดพลาดระหว่างติดตั้ง {friendly_name}"))
        }
    }
}

fn open_interactive_powershell(title: &str, lines: &[&str], command: &str) {
    let banner_cmds = lines
        .iter()
        .map(|line| {
            let escaped = line.replace('\'', "''");
            format!("Write-Host '{escaped}' -ForegroundColor Cyan")
        })
        .collect::<Vec<_>>()
        .join("; ");
    let safe_title = title.replace('\'', "''");
    let script = format!(
        "$Host.UI.RawUI.WindowTitle = '{safe_title}'; Clear-Host; {banner_cmds}; Write-Host ''; {command}; Write-Host ''; Write-Host 'เสร็จเรียบร้อยแล้ว กดปุ่ม Enter เพื่อปิดหน้าต่างนี้' -ForegroundColor Green; Read-Host | Out-Null"
    );

    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NEW_CONSOLE);
    if let Err(err) = cmd.spawn() {
        log_error(&format!("Failed to open interactive PowerShell: {err}"));
    }
}

fn launch_github_login(gh_exe: &Path, tx: &Sender<WorkerMsg>) {
    let _ = tx.send(WorkerMsg::Status(
        "เปิดหน้าต่างเข้าสู่ระบบ GitHub แล้ว — กรุณาทำตามขั้นตอนในหน้าต่างที่เด้งขึ้นมา".to_string(),
        StatusTone::Warn,
    ));
    let safe_exe = gh_exe.to_string_lossy().replace('\'', "''");
    open_interactive_powershell(
        "เข้าสู่ระบบ GitHub สำหรับ AI Quota Tray",
        &[
            "=== เข้าสู่ระบบ GitHub (สำหรับดูโควต้า Copilot) ===",
            "1. กดปุ่ม Enter เพื่อเปิดเบราว์เซอร์ (หรือคัดลอกรหัสที่แสดงไปใส่ในเว็บ)",
            "2. กดยินยอมเชื่อมต่อบัญชี GitHub ของคุณ",
            "3. เสร็จแล้วกลับมาที่หน้าตั้งค่า แล้วกดปุ่ม ตรวจสอบอีกครั้ง",
        ],
        &format!("& '{safe_exe}' auth login --web"),
    );
}

fn launch_codex_login(codex_exe: &Path, tx: &Sender<WorkerMsg>) {
    let _ = tx.send(WorkerMsg::Status(
        "เปิดหน้าต่างเข้าสู่ระบบ OpenAI / Codex แล้ว — กรุณาเข้าสู่ระบบและลองส่งข้อความ 1 ครั้ง"
            .to_string(),
        StatusTone::Warn,
    ));
    let safe_exe = codex_exe.to_string_lossy().replace('\'', "''");
    open_interactive_powershell(
        "เข้าสู่ระบบ OpenAI / Codex สำหรับ AI Quota Tray",
        &[
            "=== เข้าสู่ระบบ OpenAI / Codex ===",
            "1. เลือกเข้าสู่ระบบด้วยบัญชี ChatGPT / OpenAI ของคุณ",
            "2. ลองส่งข้อความสั้นๆ 1 ครั้ง (เช่น hello) เพื่อให้ระบบสร้างข้อมูลโควต้า",
            "3. เสร็จแล้วกลับมาที่หน้าตั้งค่า แล้วกดปุ่ม ตรวจสอบอีกครั้ง",
        ],
        &format!("& '{safe_exe}'"),
    );
}

fn install_openai(tx: &Sender<WorkerMsg>) -> (bool, String) {
    let npm_exe = match find_npm_exe() {
        Some(path) => path,
        None => {
            let (ok, msg) = install_winget_pkg("OpenJS.NodeJS.LTS", "ตัวช่วยพื้นฐาน (Node.js)", tx);
            if !ok {
                return (false, msg);
            }
            match find_npm_exe() {
                Some(path) => path,
                None => {
                    return (
                        false,
                        "ติดตั้งตัวช่วยพื้นฐานเสร็จแล้ว แต่ต้องปิดแล้วเปิดโปรแกรม AI Quota Tray ใหม่ 1 ครั้งก่อนกดติดตั้ง OpenAI ต่อ"
                            .to_string(),
                    );
                }
            }
        }
    };

    let _ = tx.send(WorkerMsg::Status(
        "กำลังติดตั้งตัวเชื่อม OpenAI / Codex... กรุณารอสักครู่".to_string(),
        StatusTone::Info,
    ));
    match run_hidden_cmd(
        &npm_exe,
        &["install", "-g", "@openai/codex"],
        Duration::from_secs(300),
    ) {
        Ok((0, _, _)) => (true, "ติดตั้งตัวเชื่อม OpenAI เรียบร้อยแล้ว".to_string()),
        Ok((_, stdout, stderr)) => {
            let detail = if !stderr.trim().is_empty() { stderr } else { stdout };
            log_error(&format!("npm install @openai/codex failed: {detail}"));
            (
                false,
                "ติดตั้งตัวเชื่อม OpenAI ไม่สำเร็จ กรุณาตรวจสอบอินเทอร์เน็ตแล้วลองใหม่อีกครั้ง"
                    .to_string(),
            )
        }
        Err(err) => {
            log_error(&format!("npm install @openai/codex error: {err}"));
            (false, "เกิดข้อผิดพลาดระหว่างติดตั้งตัวเชื่อม OpenAI".to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
