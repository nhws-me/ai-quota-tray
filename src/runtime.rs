//! Runtime helpers: single-instance guard, panic hook, and quota refresh worker.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::providers::{fetch_all_usage, QuotaItem, UsageSnapshot};
use crate::theme::{log_error, REFRESH_INTERVAL_SECONDS};

const MUTEX_NAME: &str = r"Local\ai_quota_tray_single_instance";

pub struct SingleInstanceGuard {
    #[cfg(windows)]
    handle: windows_sys::Win32::Foundation::HANDLE,
}

impl SingleInstanceGuard {
    pub fn acquire() -> Option<Self> {
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
            use windows_sys::Win32::System::Threading::CreateMutexW;

            let wide_name: Vec<u16> = MUTEX_NAME
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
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

pub fn empty_snapshot() -> UsageSnapshot {
    UsageSnapshot {
        agy_5h: QuotaItem::new("Gemini 5H"),
        agy_wk: QuotaItem::new("Gemini WK"),
        providers: Vec::new(),
        updated_at: None,
        agy_error: None,
    }
}

pub struct SharedState {
    pub snapshot: Mutex<UsageSnapshot>,
    pub is_refreshing: AtomicBool,
    pub snapshot_dirty: AtomicBool,
    pub stop: AtomicBool,
}

impl SharedState {
    pub fn new() -> Self {
        Self {
            snapshot: Mutex::new(empty_snapshot()),
            is_refreshing: AtomicBool::new(false),
            snapshot_dirty: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        }
    }
}

pub fn spawn_refresh_worker(shared: Arc<SharedState>, rx: mpsc::Receiver<()>) {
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

pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown location".to_string());
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "non-string panic payload".to_string()
        };
        log_error(&format!("PANIC at {location}: {payload}"));
    }));
}
