//! Background analytics scan worker keeping SQLite/JSONL scanning off the UI thread.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use chrono::Local;

use super::scanner::AnalyticsScanner;
use super::{AnalyticsDataset, TodaySummary};

/// Shared analytics state updated by the background scan thread and read by UI viewports.
pub struct AnalyticsState {
    pub dataset: Mutex<AnalyticsDataset>,
    pub today_summary: Mutex<TodaySummary>,
    pub is_scanning: AtomicBool,
    pub dirty: AtomicBool,
    pub last_updated: Mutex<Option<String>>,
    pub stop: AtomicBool,
}

impl AnalyticsState {
    pub fn new() -> Self {
        Self {
            dataset: Mutex::new(AnalyticsDataset::default()),
            today_summary: Mutex::new(TodaySummary::default()),
            is_scanning: AtomicBool::new(false),
            dirty: AtomicBool::new(false),
            last_updated: Mutex::new(None),
            stop: AtomicBool::new(false),
        }
    }
}

impl Default for AnalyticsState {
    fn default() -> Self {
        Self::new()
    }
}

/// Spawn a dedicated background worker that scans on startup and whenever triggered via `rx`.
pub fn spawn_analytics_worker(state: Arc<AnalyticsState>, rx: Receiver<()>) {
    let _ = std::thread::Builder::new()
        .name("agy-analytics".to_string())
        .spawn(move || {
            let mut scanner = AnalyticsScanner::new();
            loop {
                if state.stop.load(Ordering::Acquire) {
                    break;
                }
                if state
                    .is_scanning
                    .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
                {
                    let scan = scanner.scan();
                    if !state.stop.load(Ordering::Acquire) {
                        let dataset = AnalyticsDataset::from_scan(scan);
                        let now_secs = Local::now().timestamp();
                        let today = dataset.today_summary(now_secs);
                        let stamp = Local::now().format("%H:%M").to_string();

                        if let Ok(mut guard) = state.dataset.lock() {
                            *guard = dataset;
                        }
                        if let Ok(mut guard) = state.today_summary.lock() {
                            *guard = today;
                        }
                        if let Ok(mut guard) = state.last_updated.lock() {
                            *guard = Some(stamp);
                        }
                        state.dirty.store(true, Ordering::Release);
                    }
                    state.is_scanning.store(false, Ordering::Release);
                }

                // Wait until the next Refresh / open-Dashboard / quit trigger.
                if rx.recv().is_err() {
                    break;
                }
                // Coalesce burst triggers into a single scan pass.
                while rx.try_recv().is_ok() {}
            }
        });
}
