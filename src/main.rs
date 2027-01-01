#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[allow(dead_code)]
mod analytics;
#[allow(dead_code)]
mod dashboard_ui;
mod icon_render;
mod popup_ui;
mod providers;
mod runtime;
mod setup_ui;
mod theme;
mod win_tray;

use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;

use analytics::worker::{spawn_analytics_worker, AnalyticsState};
use analytics::{AnalyticsReport, TodaySummary};
use dashboard_ui::{DashboardAction, DashboardState, DASHBOARD_HEIGHT};
use icon_render::{build_combined_tooltip, render_meter_icon};
use popup_ui::{get_work_area, install_thai_fonts, PopupAction, PopupState, POPUP_WIDTH};
use runtime::{empty_snapshot, install_panic_hook, spawn_refresh_worker, SharedState, SingleInstanceGuard};
use setup_ui::{SetupAction, SetupState, SETUP_HEIGHT, SETUP_WIDTH};
use theme::{log_error, ICON_SIZE};
use win_tray::{TrayEvent, WinTray};

const POPUP_DEFAULT_HEIGHT: f32 = 310.0;
const DASHBOARD_VIEWPORT_WIDTH: f32 = 1080.0;
const POPUP_MARGIN: f32 = 12.0;
const POLL_INTERVAL_MS: u64 = 100;
const HIDDEN_POS: egui::Pos2 = egui::pos2(-32000.0, -32000.0);
const HIDDEN_SIZE: egui::Vec2 = egui::vec2(1.0, 1.0);

fn create_tray(ctx: egui::Context) -> Result<WinTray, String> {
    let rgba = render_meter_icon(None, None);
    WinTray::new(rgba, ICON_SIZE, ICON_SIZE, "agy: กำลังโหลด...", ctx)
}

fn popup_bottom_right_pos(ctx: &egui::Context, width: f32, height: f32) -> egui::Pos2 {
    let ppp = ctx.pixels_per_point().max(1.0);
    let (_left, _top, right, bottom) = get_work_area();
    let x = (right as f32 / ppp - width - POPUP_MARGIN).max(0.0);
    let y = (bottom as f32 / ppp - height - POPUP_MARGIN).max(0.0);
    egui::pos2(x, y)
}

struct QuotaTrayApp {
    tray: WinTray,
    shared: Arc<SharedState>,
    refresh_tx: Sender<()>,
    analytics: Arc<AnalyticsState>,
    analytics_tx: Sender<()>,

    popup_state: PopupState,
    popup_visible: bool,
    popup_opened_at: Option<Instant>,
    popup_hidden_at: Option<Instant>,
    popup_had_focus: bool,
    popup_height: f32,

    setup_state: Option<SetupState>,
    setup_open: bool,

    dashboard_state: DashboardState,
    dashboard_report: AnalyticsReport,
    dashboard_open: bool,
    today_summary: TodaySummary,

    should_quit: bool,
}

impl QuotaTrayApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        tray: WinTray,
        shared: Arc<SharedState>,
        refresh_tx: Sender<()>,
        analytics: Arc<AnalyticsState>,
        analytics_tx: Sender<()>,
    ) -> Self {
        install_thai_fonts(&cc.egui_ctx);

        let mut visuals = egui::Visuals::dark();
        visuals.window_shadow = egui::epaint::Shadow::NONE;
        visuals.popup_shadow = egui::epaint::Shadow::NONE;
        cc.egui_ctx.set_visuals(visuals);

        Self {
            tray,
            shared,
            refresh_tx,
            analytics,
            analytics_tx,
            popup_state: PopupState::new(),
            popup_visible: false,
            popup_opened_at: None,
            popup_hidden_at: None,
            popup_had_focus: false,
            popup_height: POPUP_DEFAULT_HEIGHT,
            setup_state: None,
            setup_open: false,
            dashboard_state: DashboardState::new(),
            dashboard_report: AnalyticsReport::default(),
            dashboard_open: false,
            today_summary: TodaySummary::default(),
            should_quit: false,
        }
    }

    fn request_refresh(&self) {
        let _ = self.refresh_tx.send(());
        let _ = self.analytics_tx.send(());
    }

    fn rebuild_dashboard_report(&mut self) {
        if let Ok(guard) = self.analytics.dataset.lock() {
            let now_secs = chrono::Local::now().timestamp();
            self.dashboard_report = guard.build_report(&self.dashboard_state.filter, now_secs);
        }
    }

    fn open_dashboard(&mut self, ctx: &egui::Context) {
        self.hide_popup(ctx);
        self.dashboard_open = true;
        self.rebuild_dashboard_report();
        let _ = self.analytics_tx.send(());
        let viewport_id = egui::ViewportId::from_hash_of("ai_quota_tray_dashboard");
        ctx.send_viewport_cmd_to(viewport_id, egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    fn show_popup(&mut self, ctx: &egui::Context) {
        self.popup_visible = true;
        self.popup_opened_at = Some(Instant::now());
        self.popup_hidden_at = None;
        self.popup_had_focus = false;

        let pos = popup_bottom_right_pos(ctx, POPUP_WIDTH, self.popup_height);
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
        self.popup_hidden_at = Some(Instant::now());
        self.popup_had_focus = false;
        // Park 1x1 off-screen instead of Visible(false) so Windows keeps delivering WM_PAINT
        // and the eframe event loop continues polling tray & menu events.
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(HIDDEN_POS));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(HIDDEN_SIZE));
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
        self.analytics.stop.store(true, Ordering::Release);
        let _ = self.refresh_tx.send(());
        let _ = self.analytics_tx.send(());
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn poll_tray_events(&mut self, ctx: &egui::Context) {
        while let Some(event) = self.tray.try_recv() {
            match event {
                TrayEvent::LeftClick => {
                    if self.popup_visible {
                        self.hide_popup(ctx);
                    } else {
                        let just_hidden = self
                            .popup_hidden_at
                            .map(|t| t.elapsed() < Duration::from_millis(250))
                            .unwrap_or(false);
                        if !just_hidden {
                            self.show_popup(ctx);
                        }
                    }
                }
                TrayEvent::MenuShowDetails => self.show_popup(ctx),
                TrayEvent::MenuOpenDashboard => self.open_dashboard(ctx),
                TrayEvent::MenuRefresh => self.request_refresh(),
                TrayEvent::MenuOpenSetup => self.open_setup(ctx),
                TrayEvent::MenuQuit => self.begin_quit(ctx),
            }
        }
    }

    fn sync_analytics_from_worker(&mut self) {
        if self.analytics.dirty.swap(false, Ordering::AcqRel) {
            if let Ok(guard) = self.analytics.today_summary.lock() {
                self.today_summary = *guard;
            }
            if let Ok(guard) = self.analytics.last_updated.lock() {
                self.dashboard_state.last_updated = guard.clone();
            }
            if self.dashboard_open {
                self.rebuild_dashboard_report();
            }
        }
        self.dashboard_state.is_loading = self.analytics.is_scanning.load(Ordering::Acquire);
    }

    fn render_dashboard_viewport(&mut self, ctx: &egui::Context) {
        if !self.dashboard_open {
            return;
        }
        let viewport_id = egui::ViewportId::from_hash_of("ai_quota_tray_dashboard");
        let builder = egui::ViewportBuilder::default()
            .with_title("Token Usage Dashboard — ai-quota-tray")
            .with_inner_size([DASHBOARD_VIEWPORT_WIDTH, DASHBOARD_HEIGHT])
            .with_min_inner_size([720.0, 520.0])
            .with_resizable(true);

        let mut close_dashboard = false;
        let mut trigger_scan = false;
        let mut rebuild_report = false;
        let report = &self.dashboard_report;
        let dashboard_state = &mut self.dashboard_state;

        ctx.show_viewport_immediate(viewport_id, builder, |ui_ctx, _class| {
            if ui_ctx.input(|i| i.viewport().close_requested()) {
                close_dashboard = true;
                return;
            }
            match dashboard_state.show(ui_ctx, report) {
                DashboardAction::Refresh => trigger_scan = true,
                DashboardAction::FilterChanged => rebuild_report = true,
                DashboardAction::ExportCsv | DashboardAction::None => {}
            }
        });

        if trigger_scan {
            let _ = self.analytics_tx.send(());
        }
        if rebuild_report {
            self.rebuild_dashboard_report();
        }
        if close_dashboard {
            self.dashboard_open = false;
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
        let rgba = render_meter_icon(snap.agy_5h.pct, snap.agy_wk.pct);
        if let Err(err) = self.tray.set_icon(&rgba, ICON_SIZE, ICON_SIZE) {
            log_error(&format!("Failed to update tray icon: {err}"));
        }
        let tooltip = build_combined_tooltip(&snap);
        if let Err(err) = self.tray.set_tooltip(&tooltip) {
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
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Rgba::TRANSPARENT.to_array()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_tray_events(ctx);
        self.sync_tray_from_snapshot();
        self.sync_analytics_from_worker();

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
                if past_grace && !self.setup_open && !self.dashboard_open {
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
            let today_opt = if self.today_summary.request_count > 0
                || self.dashboard_state.last_updated.is_some()
            {
                Some(&self.today_summary)
            } else {
                None
            };

            let action = self
                .popup_state
                .render_ui(ctx, &snap, is_refreshing, today_opt);

            // Resize popup smoothly to match rendered content height
            let desired_h = ctx.used_size().y.clamp(160.0, 560.0);
            if (desired_h - self.popup_height).abs() > 4.0 {
                self.popup_height = desired_h;
                let pos = popup_bottom_right_pos(ctx, POPUP_WIDTH, self.popup_height);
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
                PopupAction::OpenDashboard => self.open_dashboard(ctx),
            }
        }

        self.render_setup_viewport(ctx);
        self.render_dashboard_viewport(ctx);

        ctx.request_repaint_after(Duration::from_millis(POLL_INTERVAL_MS));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.shared.stop.store(true, Ordering::Release);
        self.analytics.stop.store(true, Ordering::Release);
        let _ = self.refresh_tx.send(());
        let _ = self.analytics_tx.send(());
    }
}

fn main() {
    install_panic_hook();

    let Some(_instance_guard) = SingleInstanceGuard::acquire() else {
        return;
    };

    let shared = Arc::new(SharedState::new());

    let (refresh_tx, refresh_rx) = mpsc::channel::<()>();
    spawn_refresh_worker(Arc::clone(&shared), refresh_rx);

    let analytics = Arc::new(AnalyticsState::new());
    let (analytics_tx, analytics_rx) = mpsc::channel::<()>();
    spawn_analytics_worker(Arc::clone(&analytics), analytics_rx);

    let viewport = egui::ViewportBuilder::default()
        .with_title("ai-quota-tray")
        .with_inner_size([HIDDEN_SIZE.x, HIDDEN_SIZE.y])
        .with_position([HIDDEN_POS.x, HIDDEN_POS.y])
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_always_on_top()
        .with_taskbar(false);

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    if let Err(err) = eframe::run_native(
        "ai-quota-tray",
        options,
        Box::new(move |cc| {
            let tray = create_tray(cc.egui_ctx.clone()).map_err(|e| {
                log_error(&format!("Failed to initialize tray icon: {e}"));
                e
            })?;
            Ok(Box::new(QuotaTrayApp::new(
                cc,
                tray,
                shared,
                refresh_tx,
                analytics,
                analytics_tx,
            )))
        }),
    ) {
        log_error(&format!("eframe exited with error: {err}"));
    }
}
