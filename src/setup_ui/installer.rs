//! Subprocess installers, interactive login launchers, and batch setup runner.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, Instant};

use crate::providers::{find_agy_exe, find_gh_exe};
use crate::theme::log_error;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
use crate::theme::CREATE_NO_WINDOW;

use super::checks::{
    check_antigravity_status, check_copilot_status, check_openai_status, find_codex_exe,
    find_npm_exe, find_winget_exe,
};
use super::widgets::{ServiceState, StatusTone, WorkerMsg};

#[cfg(windows)]
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

pub(super) fn run_hidden_cmd(
    exe: &Path,
    args: &[&str],
    timeout: Duration,
) -> Result<(i32, String, String), String> {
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

pub(super) fn install_antigravity(tx: &Sender<WorkerMsg>) -> (bool, String) {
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

pub(super) fn install_winget_pkg(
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

pub(super) fn launch_github_login(gh_exe: &Path, tx: &Sender<WorkerMsg>) {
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

pub(super) fn launch_codex_login(codex_exe: &Path, tx: &Sender<WorkerMsg>) {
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

pub(super) fn install_openai(tx: &Sender<WorkerMsg>) -> (bool, String) {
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

pub(super) fn run_single_copilot(exe_hint: Option<PathBuf>, tx: &Sender<WorkerMsg>) {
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
}

pub(super) fn run_single_openai(exe_hint: Option<PathBuf>, tx: &Sender<WorkerMsg>) {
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
}

pub(super) fn run_batch_setup(
    use_agy: bool,
    use_copilot: bool,
    use_openai: bool,
    tx: &Sender<WorkerMsg>,
) {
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
}
