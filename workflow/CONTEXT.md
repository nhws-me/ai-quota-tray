# CONTEXT — ai-quota-tray

แอป Native Rust แสดงโควต้า AI บน Windows 11 System Tray แบบมินิมอล

## Tech Stack
- Rust (edition 2021, `windows_subsystem = "windows"` ไม่มีหน้าต่างดำ)
- `eframe` + `egui` 0.31 (`glow` backend, ฝังฟอนต์ `IBM Plex Sans Thai` จาก `fonts/`)
- Native Win32 System Tray (`windows-sys` 0.59 `Shell_NotifyIconW` / `TrackPopupMenu`) + `ab_glyph` 0.2 + `image` 0.25 (วาดไอคอน 64×64)
- `chrono` 0.4 + `serde` / `serde_json` 1 + `windows-sys` 0.59 (`winresource` ฝัง `assets/app.ico`)
- CLI ภายนอก: `agy` (`%LOCALAPPDATA%\agy\bin\agy.exe`), `gh` (`GitHub CLI` สำหรับ Copilot quota)
- GitHub Repo (Private): `https://github.com/nhws-me/ai-quota-tray` (branch `main`)

## โครงสร้างไฟล์
- `Cargo.toml` / `build.rs` — dependencies, `[profile.release]` (`opt-level = "s"`, `lto = true`, `strip = true`) และฝัง `assets/app.ico`
- `src/main.rs` — จุดเริ่มต้นแอป, single-instance Windows Mutex, background refresh thread และ `eframe` event loop (Popup + Setup viewports)
- `src/win_tray.rs` — Native Win32 System Tray (`Shell_NotifyIconW`, `TrackPopupMenu`, `TaskbarCreated` recovery) รองรับทั้ง Taskbar และ Overflow flyout บน Windows 11
- `src/theme.rs` — Design Tokens (สี, ฟอนต์, ขนาดไอคอน, timeout), settings (`settings.json`) และ log rotation (`agy_tray.log` ≤ 256 KB)
- `src/providers/` — Data models และตัวดึงโควต้า (`mod.rs` models/utils, `agy.rs`, `copilot.rs`, `external.rs` สำหรับ OpenAI/Claude)
- `src/icon_render/` — วาดไอคอน Meter 64×64 (`mod.rs` supersampled 256×256) และจัดรูปแบบ/ตัด Tooltip ≤ 127 ตัวอักษร (`tooltip.rs`)
- `src/popup_ui/` — หน้าต่าง Popup `egui` มุมขวาล่าง (`mod.rs` state/layout, `widgets.rs` หลอดลายเฉียง/ตัวแบ่ง, `helpers.rs` ฟอนต์ไทย/work area/เวลารีเซ็ต)
- `src/setup_ui/` — หน้าต่างตั้งค่าบริการ AI (`mod.rs` UI/worker, `widgets.rs` การ์ด/ปุ่ม, `checks.rs` ตรวจสถานะ CLI, `installer.rs` ติดตั้ง/เปิดหน้าต่าง login)
- `fonts/` — ฟอนต์ `IBMPlexSansThai-Regular.ttf` และ `IBMPlexSansThai-Bold.ttf` (ฝังเข้า binary ด้วย `include_bytes!`)
- `assets/` — ไอคอน `app.ico`
- `README.md` — คู่มือ Build/ใช้งาน และวิธีวาง Shortcut ใน `shell:startup`
- `AGENTS.md` — กฎการทำงานของ AI ในโปรเจ็กต์นี้
- `workflow/` — เอกสารงาน (`CONTEXT.md`, `TASKS.md`, `ARCHIVE.md`, `RULES.md`)

## ผู้ให้บริการที่รองรับ
- **Antigravity (`agy`):** ดึงจริงผ่าน `agy usage --json` (fallback: `agy -p "/usage" --output-format json`)
- **GitHub Copilot:** ดึงจริงผ่าน `gh api /copilot_internal/user`
- **OpenAI / Codex:** อ่านจาก `~/.codex/sessions/**/*.jsonl` (`rate_limits`) ถ้ามี ไม่งั้นแสดง `N/A`
- **Claude / Claude Code:** ตรวจ `~/.claude` / `claude` CLI ถ้าไม่มีแสดง `N/A`
