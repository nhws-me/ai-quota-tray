//! Design tokens, color helpers, settings persistence, and log rotation for ai-quota-tray.

#![allow(dead_code)]

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::Local;
use serde_json::{Map, Value};

pub const REFRESH_INTERVAL_SECONDS: u64 = 300; // 5 minutes
pub const SUBPROCESS_TIMEOUT_SECONDS: u64 = 30;
#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const MAX_TOOLTIP_LEN: usize = 127; // Windows NOTIFYICONDATA.szTip limit
pub const ICON_SIZE: u32 = 64;
pub const MAX_LOG_BYTES: usize = 256 * 1024; // 256 KB

// Tray icon RGBA palette
pub const COLOR_GREEN: [u8; 4] = [74, 222, 128, 255]; // #4ADE80 (75-100%)
pub const COLOR_YELLOW: [u8; 4] = [250, 204, 21, 255]; // #FACC15 (50-74%)
pub const COLOR_ORANGE: [u8; 4] = [251, 146, 60, 255]; // #FB923C (25-49%)
pub const COLOR_RED: [u8; 4] = [248, 113, 113, 255]; // #F87171 (0-24%)
pub const COLOR_GRAY: [u8; 4] = [156, 163, 175, 255]; // #9CA3AF (unavailable)
pub const COLOR_VALUE_WHITE: [u8; 4] = [255, 255, 255, 255];
pub const COLOR_CIRCLE_BG: [u8; 4] = [17, 24, 39, 255]; // #111827
pub const COLOR_RING_TRACK: [u8; 4] = [55, 65, 81, 255]; // #374151

// Popup UI palette
pub const POPUP_FONT_FAMILY: &str = "IBM Plex Sans Thai";
pub const POPUP_FONT_FALLBACK: &str = "Segoe UI";
pub const POPUP_TAB_KEYS: [&str; 4] = ["agy", "copilot", "openai", "claude"];
pub const DASHBOARD_LANG_KEYS: [&str; 2] = ["th", "en"];
pub const DEFAULT_DASHBOARD_LANG: &str = "th";

pub const HEX_BG: &str = "#1C1C1F";
pub const HEX_CARD: &str = "#26262B";
pub const HEX_BORDER: &str = "#3A3A42";
pub const HEX_TEXT: &str = "#F4F4F5";
pub const HEX_MUTED: &str = "#A1A1AA";
pub const HEX_BAR_BG: &str = "#33333B";
pub const HEX_GREEN: &str = "#22C55E";
pub const HEX_YELLOW: &str = "#FACC15";
pub const HEX_ORANGE: &str = "#FB923C";
pub const HEX_RED: &str = "#EF4444";
pub const HEX_GRAY: &str = "#9CA3AF";

pub fn base_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            return parent.to_path_buf();
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn settings_path() -> PathBuf {
    let local = PathBuf::from("settings.json");
    if local.is_file() {
        return local;
    }
    base_dir().join("settings.json")
}

pub fn log_path() -> PathBuf {
    base_dir().join("agy_tray.log")
}

pub fn color_for_percent(pct: Option<i32>) -> [u8; 4] {
    match pct {
        None => COLOR_GRAY,
        Some(p) if p >= 75 => COLOR_GREEN,
        Some(p) if p >= 50 => COLOR_YELLOW,
        Some(p) if p >= 25 => COLOR_ORANGE,
        Some(_) => COLOR_RED,
    }
}

pub fn hex_for_percent(pct: Option<i32>) -> &'static str {
    match pct {
        None => HEX_GRAY,
        Some(p) if p >= 75 => HEX_GREEN,
        Some(p) if p >= 50 => HEX_YELLOW,
        Some(p) if p >= 25 => HEX_ORANGE,
        Some(_) => HEX_RED,
    }
}

pub fn load_settings_from(path: &Path) -> Map<String, Value> {
    if !path.is_file() {
        return Map::new();
    }
    match fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(map)) => map,
            Ok(_) => Map::new(),
            Err(err) => {
                log_error(&format!("Failed to parse settings: {err}"));
                Map::new()
            }
        },
        Err(err) => {
            log_error(&format!("Failed to load settings: {err}"));
            Map::new()
        }
    }
}

pub fn save_settings_to(path: &Path, updates: &Map<String, Value>) -> std::io::Result<()> {
    let mut data = load_settings_from(path);
    for (k, v) in updates {
        data.insert(k.clone(), v.clone());
    }
    let json = serde_json::to_string_pretty(&Value::Object(data))
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(path, json)
}

pub fn load_settings() -> Map<String, Value> {
    load_settings_from(&settings_path())
}

pub fn save_settings(updates: &Map<String, Value>) {
    if let Err(err) = save_settings_to(&settings_path(), updates) {
        log_error(&format!("Failed to save settings: {err}"));
    }
}

pub fn get_last_popup_tab() -> String {
    let settings = load_settings();
    if let Some(tab) = settings.get("last_tab").and_then(|v| v.as_str()) {
        if POPUP_TAB_KEYS.contains(&tab) {
            return tab.to_string();
        }
    }
    POPUP_TAB_KEYS[0].to_string()
}

pub fn set_last_popup_tab(tab_key: &str) {
    if POPUP_TAB_KEYS.contains(&tab_key) {
        let mut updates = Map::new();
        updates.insert("last_tab".to_string(), Value::String(tab_key.to_string()));
        save_settings(&updates);
    }
}

pub fn get_dashboard_lang() -> String {
    get_dashboard_lang_from(&settings_path())
}

pub fn get_dashboard_lang_from(path: &Path) -> String {
    let settings = load_settings_from(path);
    if let Some(lang) = settings.get("dashboard_lang").and_then(|v| v.as_str()) {
        let normalized = lang.trim().to_ascii_lowercase();
        if DASHBOARD_LANG_KEYS.contains(&normalized.as_str()) {
            return normalized;
        }
    }
    DEFAULT_DASHBOARD_LANG.to_string()
}

pub fn set_dashboard_lang(lang: &str) {
    let _ = set_dashboard_lang_to(&settings_path(), lang);
}

pub fn set_dashboard_lang_to(path: &Path, lang: &str) -> std::io::Result<()> {
    let normalized = lang.trim().to_ascii_lowercase();
    if DASHBOARD_LANG_KEYS.contains(&normalized.as_str()) {
        let mut updates = Map::new();
        updates.insert("dashboard_lang".to_string(), Value::String(normalized));
        save_settings_to(path, &updates)?;
    }
    Ok(())
}

/// Keep only the most recent portion of the log file when it would exceed `MAX_LOG_BYTES`.
pub fn trim_log_if_needed(path: &Path, incoming_bytes: usize) -> std::io::Result<()> {
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(_) => return Ok(()),
    };
    if (meta.len() as usize).saturating_add(incoming_bytes) <= MAX_LOG_BYTES {
        return Ok(());
    }
    let keep_bytes = (MAX_LOG_BYTES / 2).saturating_sub(incoming_bytes).max(1);
    let data = fs::read(path)?;
    let start = data.len().saturating_sub(keep_bytes);
    let mut tail = &data[start..];
    if let Some(idx) = tail.iter().position(|&b| b == b'\n') {
        if idx + 1 < tail.len() {
            tail = &tail[idx + 1..];
        }
    }
    fs::write(path, tail)
}

pub fn log_error_to(path: &Path, message: &str) {
    let ts = Local::now().format("%Y-%m-%d %H:%M:%S");
    let line = format!("[{ts}] {message}\n");
    let _ = trim_log_if_needed(path, line.len());
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(line.as_bytes());
    }
}

pub fn log_error(message: &str) {
    log_error_to(&log_path(), message);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_file(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("ai_quota_tray_test_{name}_{nanos}"))
    }

    #[test]
    fn color_for_percent_all_tiers_and_none() {
        assert_eq!(color_for_percent(None), COLOR_GRAY);
        for pct in [100, 75] {
            assert_eq!(color_for_percent(Some(pct)), COLOR_GREEN);
        }
        for pct in [74, 50] {
            assert_eq!(color_for_percent(Some(pct)), COLOR_YELLOW);
        }
        for pct in [49, 25] {
            assert_eq!(color_for_percent(Some(pct)), COLOR_ORANGE);
        }
        for pct in [24, 0] {
            assert_eq!(color_for_percent(Some(pct)), COLOR_RED);
        }
    }

    #[test]
    fn hex_for_percent_all_tiers_and_none() {
        assert_eq!(hex_for_percent(None), HEX_GRAY);
        for pct in [100, 75] {
            assert_eq!(hex_for_percent(Some(pct)), HEX_GREEN);
        }
        for pct in [74, 50] {
            assert_eq!(hex_for_percent(Some(pct)), HEX_YELLOW);
        }
        for pct in [49, 25] {
            assert_eq!(hex_for_percent(Some(pct)), HEX_ORANGE);
        }
        for pct in [24, 0] {
            assert_eq!(hex_for_percent(Some(pct)), HEX_RED);
        }
    }

    #[test]
    fn settings_round_trip_merges_updates() {
        let path = temp_file("settings.json");
        let mut initial = Map::new();
        initial.insert("font_family".into(), Value::String("Leelawadee UI".into()));
        save_settings_to(&path, &initial).unwrap();

        let mut update = Map::new();
        update.insert("last_tab".into(), Value::String("copilot".into()));
        save_settings_to(&path, &update).unwrap();

        let loaded = load_settings_from(&path);
        assert_eq!(loaded.get("font_family").and_then(|v| v.as_str()), Some("Leelawadee UI"));
        assert_eq!(loaded.get("last_tab").and_then(|v| v.as_str()), Some("copilot"));

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn dashboard_lang_defaults_to_th_and_persists_valid_values() {
        let path = temp_file("lang_settings.json");
        assert_eq!(get_dashboard_lang_from(&path), "th");

        set_dashboard_lang_to(&path, "en").unwrap();
        assert_eq!(get_dashboard_lang_from(&path), "en");

        // Invalid language is ignored
        set_dashboard_lang_to(&path, "jp").unwrap();
        assert_eq!(get_dashboard_lang_from(&path), "en");

        set_dashboard_lang_to(&path, "TH").unwrap();
        assert_eq!(get_dashboard_lang_from(&path), "th");

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn log_error_caps_file_size() {
        let path = temp_file("test.log");
        let big = format!("{}\n", "X".repeat(100)).repeat(3000); // > 300 KB
        fs::write(&path, big).unwrap();

        log_error_to(&path, "latest entry");

        let size = fs::metadata(&path).unwrap().len() as usize;
        assert!(size <= MAX_LOG_BYTES, "log size {size} exceeded {MAX_LOG_BYTES}");
        let content = fs::read_to_string(&path).unwrap();
        assert!(content.ends_with("latest entry\n"));

        let _ = fs::remove_file(&path);
    }
}
