//! Service discovery and status checks for the setup wizard.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::providers::{find_agy_exe, find_exe, find_gh_exe};
use crate::theme::{HEX_GREEN, HEX_MUTED, HEX_YELLOW};

use super::installer::run_hidden_cmd;
use super::widgets::{AllStatuses, ServiceState, ServiceStatus};

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

pub(super) fn find_npm_exe() -> Option<PathBuf> {
    let extras = [
        PathBuf::from(r"C:\Program Files\nodejs\npm.cmd"),
        PathBuf::from(r"C:\Program Files (x86)\nodejs\npm.cmd"),
    ];
    find_exe("npm", &extras)
}

pub(super) fn find_codex_exe() -> Option<PathBuf> {
    let mut extras = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let npm_dir = PathBuf::from(appdata).join("npm");
        extras.push(npm_dir.join("codex.cmd"));
        extras.push(npm_dir.join("codex.exe"));
    }
    find_exe("codex", &extras)
}

pub(super) fn find_winget_exe() -> Option<PathBuf> {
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

pub(super) fn check_antigravity_status() -> ServiceStatus {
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

pub(super) fn check_copilot_status() -> ServiceStatus {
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

pub(super) fn check_openai_status() -> ServiceStatus {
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

pub(super) fn collect_all_statuses() -> AllStatuses {
    AllStatuses {
        agy: check_antigravity_status(),
        copilot: check_copilot_status(),
        openai: check_openai_status(),
    }
}
