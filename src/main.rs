#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod icon_render;
mod popup_ui;
mod providers;
mod setup_ui;
mod theme;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use icon_render::{build_combined_tooltip, render_meter_icon};
use popup_ui::{get_work_area, install_thai_fonts, PopupAction, PopupState, POPUP_WIDTH};
use providers::{fetch_all_usage, QuotaItem, UsageSnapshot};
use setup_ui::{SetupAction, SetupState, SETUP_HEIGHT, SETUP_WIDTH};
use theme::{log_error, ICON_SIZE, REFRESH_INTERVAL_SECONDS};

const MUTEX_NAME: &str = r"Local\ai_quota_tray_single_instance";
const POPUP_DEFAULT_HEIGHT: f32 = 310.0;
const POPUP_MARGIN: f32 = 12.0;
const POLL_INTERVAL_MS: u64 = 100;

struct SingleInstanceGuard {
    #[cfg(windows)]
    handle: windows_sys::Win32::Foundation::HANDLE,
}

impl SingleInstanceGuard {
    fn acquire() -> Option<Self> {
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
            use windows_sys::Win32::System::Threading::CreateMutexW;

            let wide_name: Vec<u16> = MUTEX_NAME.encode_utf16().chain(std::iter::once(0)).collect();
            let handle = CreateMutexW(std::ptr::null(), 0, wide_name.as_ptr());
            if handle.is_null() {
                log_error(&format!("CreateMutexW failed with error {}", GetLastError()));
                return Some(Self { handle });
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                windows_sys::Win32::Foundation::CloseHandle(handle);
                return None;
            }
            Some(Self { handle })
        }
        #[cfg(not(windows))]
        {
            Some(Self {})
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            if !self.handle.is_null() {
                windows_sys::Win32::Foundation::CloseHandle(self.handle);
                self.handle = std::ptr::null_mut();
            }
        }
    }
}

fn empty_snapshot() -> UsageSnapshot {
    UsageSnapshot {
        agy_5h: QuotaItem::new("Gemini 5H"),
        agy_wk: QuotaItem::new("Gemini WK"),
        providers: Vec::new(),
        updated_at: None,
        agy_error: None,
    }
}

fn build_tray_icon(pct_5h: Option<i32>, pct_wk: Option<i32>) -> Result<Icon, String> {
    let rgba = render_meter_icon(pct_5h, pct_wk);
    Icon::from_rgba(rgba, ICON_SIZE, ICON_SIZE).map_err(|e| format!("Icon::from_rgba failed: {e}"))
}

fn popup_bottom_right_pos(width: f32, height: f32) -> egui::Pos2 {
    let (_left, _top, right, bottom) = get_work_area();
    let x = (right as f32 - width - POPUP_MARGIN).max(0.0);
    let y = (bottom as f32 - height - POPUP_MARGIN).max(0.0);
    egui::pos2(x, y)
}

struct SharedState {
    snapshot: Mutex<UsageSnapshot>,
    is_refreshing: AtomicBool,
    snapshot_dirty: AtomicBool,
    stop: AtomicBool,
}

struct TrayMenuIds {
    show_details: MenuId,
    refresh: MenuId,
    open_setup: MenuId,
    quit: MenuId,
}

fn create_tray() -> Result<(TrayIcon, TrayMenuIds), String> {
    let item_show = MenuItem::new("ดูรายละเอียดทั้งหมด", true, None);
    let item_refresh = MenuItem::new("รีเฟรชทันที", true, None);
    let item_setup = MenuItem::new("ตั้งค่าบริการ AI...", true, None);
    let item_quit = MenuItem::new("ออกจากโปรแกรม", true, None);

    let ids = TrayMenuIds {
        show_details: item_show.id().clone(),
        refresh: item_refresh.id().clone(),
        open_setup: item_setup.id().clone(),
        quit: item_quit.id().clone(),
    };

    let menu = Menu::new();
    menu.append(&item_show)
        .and_then(|_| menu.append(&item_refresh))
        .and_then(|_| menu.append(&item_setup))
        .and_then(|_| menu.append(&PredefinedMenuItem::separator()))
        .and_then(|_| menu.append(&item_quit))
        .map_err(|e| format!("Menu build failed: {e}"))?;

    let icon = build_tray_icon(None, None)?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("agy: กำลังโหลด...")
        .with_icon(icon)
        .build()
        .map_err(|e| format!("TrayIconBuilder failed: {e}"))?;

    Ok((tray, ids))
}

fn spawn_refresh_worker(shared: Arc<SharedState>, rx: mpsc::Receiver<()>) {
    let _ = std::thread::Builder::new()
        .name("agy-refresh".to_string())
        .spawn(move || {
            let interval = Duration::from_secs(REFRESH_INTERVAL_SECONDS);
            loop {
                if shared.stop.load(Ordering::Acquire) {
                    break;
                }
                if shared
                    .is_refreshing
                    .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
                {
                    let snap = fetch_all_usage();
                    if !shared.stop.load(Ordering::Acquire) {
                        if let Ok(mut guard) = shared.snapshot.lock() {
                            *guard = snap;
                            shared.snapshot_dirty.store(true, Ordering::Release);
                        }
                    }
                    shared.is_refreshing.store(false, Ordering::Release);
                }

                match rx.recv_timeout(interval) {
                    Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        });
}

struct QuotaTrayApp {
    tray: TrayIcon,
    menu_ids: TrayMenuIds,
    shared: Arc<SharedState>,
    refresh_tx: Sender<()>,

    popup_state: PopupState,
    popup_visible: bool,
    popup_opened_at: Option<Instant>,
    popup_had_focus: bool,
    popup_height: f32,

    setup_state: Option<SetupState>,
    setup_open: bool,

    should_quit: bool,
}

impl QuotaTrayApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        tray: TrayIcon,
        menu_ids: TrayMenuIds,
        shared: Arc<SharedState>,
        refresh_tx: Sender<()>,
    ) -> Self {
        install_thai_fonts(&cc.egui_ctx);

        let mut visuals = egui::Visuals::dark();
        visuals.window_shadow = egui::epaint::Shadow::NONE;
        visuals.popup_shadow = egui::epaint::Shadow::NONE;
        cc.egui_ctx.set_visuals(visuals);

        Self {
            tray,
            menu_ids,
            shared,
            refresh_tx,
            popup_state: PopupState::new(),
            popup_visible: false,
            popup_opened_at: None,
            popup_had_focus: false,
            popup_height: POPUP_DEFAULT_HEIGHT,
            setup_state: None,
            setup_open: false,
            should_quit: false,
        }
    }

    fn request_refresh(&self) {
        let _ = self.refresh_tx.send(());
    }

    fn show_popup(&mut self, ctx: &egui::Context) {
        self.popup_visible = true;
        self.popup_opened_at = Some(Instant::now());
        self.popup_had_focus = false;

        let pos = popup_bottom_right_pos(POPUP_WIDTH, self.popup_height);
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
            POPUP_WIDTH,
            self.popup_height,
        )));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    fn hide_popup(&mut self, ctx: &egui::Context) {
        if !self.popup_visible {
            return;
        }
        self.popup_visible = false;
        self.popup_opened_at = None;
        self.popup_had_focus = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    }

    fn open_setup(&mut self, ctx: &egui::Context) {
        self.hide_popup(ctx);
        if self.setup_state.is_none() {
            self.setup_state = Some(SetupState::new());
        } else if let Some(state) = self.setup_state.as_mut() {
            state.trigger_recheck();
        }
        self.setup_open = true;
        ctx.request_repaint();
    }

    fn begin_quit(&mut self, ctx: &egui::Context) {
        self.should_quit = true;
        self.shared.stop.store(true, Ordering::Release);
        let _ = self.refresh_tx.send(());
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn poll_tray_events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                if self.popup_visible {
                    self.hide_popup(ctx);
                } else {
                    self.show_popup(ctx);
                }
            }
        }

        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == self.menu_ids.show_details {
                self.show_popup(ctx);
            } else if event.id == self.menu_ids.refresh {
                self.request_refresh();
            } else if event.id == self.menu_ids.open_setup {
                self.open_setup(ctx);
            } else if event.id == self.menu_ids.quit {
                self.begin_quit(ctx);
            }
        }
    }

    fn sync_tray_from_snapshot(&mut self) {
        if !self.shared.snapshot_dirty.swap(false, Ordering::AcqRel) {
            return;
        }
        let snap = match self.shared.snapshot.lock() {
            Ok(guard) => guard.clone(),
            Err(_) => return,
        };
        match build_tray_icon(snap.agy_5h.pct, snap.agy_wk.pct) {
            Ok(icon) => {
                if let Err(err) = self.tray.set_icon(Some(icon)) {
                    log_error(&format!("Failed to update tray icon: {err}"));
                }
            }
            Err(err) => log_error(&err),
        }
        let tooltip = build_combined_tooltip(&snap);
        if let Err(err) = self.tray.set_tooltip(Some(&tooltip)) {
            log_error(&format!("Failed to update tray tooltip: {err}"));
        }
    }

    fn render_setup_viewport(&mut self, ctx: &egui::Context) {
        if !self.setup_open {
            return;
        }
        let viewport_id = egui::ViewportId::from_hash_of("ai_quota_tray_setup");
        let builder = egui::ViewportBuilder::default()
            .with_title("ตั้งค่าบริการ AI — ai-quota-tray")
            .with_inner_size([SETUP_WIDTH, SETUP_HEIGHT])
            .with_min_inner_size([480.0, 520.0])
            .with_resizable(true);

        let mut close_setup = false;
        let mut trigger_refresh = false;

        if let Some(setup_state) = self.setup_state.as_mut() {
            ctx.show_viewport_immediate(viewport_id, builder, |ui_ctx, _class| {
                if ui_ctx.input(|i| i.viewport().close_requested()) {
                    close_setup = true;
                    return;
                }
                if let SetupAction::Close = setup_state.render_ui(ui_ctx) {
                    close_setup = true;
                }
                if setup_state.take_refresh_requested() {
                    trigger_refresh = true;
                }
            });
        }

        if trigger_refresh {
            self.request_refresh();
        }
        if close_setup {
            self.setup_open = false;
            self.setup_state = None;
        }
    }
}

impl eframe::App for QuotaTrayApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_tray_events(ctx);
        self.sync_tray_from_snapshot();

        if self.should_quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        // Intercept OS close on the popup window so it hides instead of terminating the tray app.
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.hide_popup(ctx);
        }

        // Auto-close popup when clicking outside after it has received focus.
        if self.popup_visible {
            let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
            if focused {
                self.popup_had_focus = true;
            } else if self.popup_had_focus {
                let past_grace = self
                    .popup_opened_at
                    .map(|t| t.elapsed() > Duration::from_millis(200))
                    .unwrap_or(true);
                if past_grace && !self.setup_open {
                    self.hide_popup(ctx);
                }
            }
        }

        if self.popup_visible {
            let snap = self
                .shared
                .snapshot
                .lock()
                .map(|g| g.clone())
                .unwrap_or_else(|_| empty_snapshot());
            let is_refreshing = self.shared.is_refreshing.load(Ordering::Acquire);

            let action = self.popup_state.render_ui(ctx, &snap, is_refreshing);

            // Resize popup smoothly to match rendered content height
            let desired_h = ctx.used_size().y.clamp(160.0, 560.0);
            if (desired_h - self.popup_height).abs() > 4.0 {
                self.popup_height = desired_h;
                let pos = popup_bottom_right_pos(POPUP_WIDTH, self.popup_height);
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                    POPUP_WIDTH,
                    self.popup_height,
                )));
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            }

            match action {
                PopupAction::None => {}
                PopupAction::Close => self.hide_popup(ctx),
                PopupAction::Refresh => self.request_refresh(),
                PopupAction::OpenSetup => self.open_setup(ctx),
            }
        }

        self.render_setup_viewport(ctx);

        ctx.request_repaint_after(Duration::from_millis(POLL_INTERVAL_MS));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.shared.stop.store(true, Ordering::Release);
        let _ = self.refresh_tx.send(());
    }
}

fn main() {
    let Some(_instance_guard) = SingleInstanceGuard::acquire() else {
        return;
    };

    let (tray, menu_ids) = match create_tray() {
        Ok(res) => res,
        Err(err) => {
            log_error(&format!("Failed to initialize tray icon: {err}"));
            return;
        }
    };

    let shared = Arc::new(SharedState {
        snapshot: Mutex::new(empty_snapshot()),
        is_refreshing: AtomicBool::new(false),
        snapshot_dirty: AtomicBool::new(false),
        stop: AtomicBool::new(false),
    });

    let (refresh_tx, refresh_rx) = mpsc::channel::<()>();
    spawn_refresh_worker(Arc::clone(&shared), refresh_rx);

    let initial_pos = popup_bottom_right_pos(POPUP_WIDTH, POPUP_DEFAULT_HEIGHT);
    let viewport = egui::ViewportBuilder::default()
        .with_title("ai-quota-tray")
        .with_inner_size([POPUP_WIDTH, POPUP_DEFAULT_HEIGHT])
        .with_position(initial_pos)
        .with_decorations(false)
        .with_resizable(false)
        .with_always_on_top()
        .with_taskbar(false)
        .with_visible(false);

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    if let Err(err) = eframe::run_native(
        "ai-quota-tray",
        options,
        Box::new(move |cc| {
            Ok(Box::new(QuotaTrayApp::new(
                cc, tray, menu_ids, shared, refresh_tx,
            )))
        }),
    ) {
        log_error(&format!("eframe exited with error: {err}"));
    }
}
