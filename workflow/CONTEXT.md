# CONTEXT — ai-quota-tray

แอป Native Rust แสดงโควต้า AI บน Windows 11 System Tray แบบมินิมอล

## Tech Stack
- Rust (edition 2021, `windows_subsystem = "windows"` ไม่มีหน้าต่างดำ)
- `eframe` + `egui` 0.31 (`glow` backend, ฝังฟอนต์ `IBM Plex Sans Thai` จาก `fonts/`)
- `tray-icon` 0.19 (`muda` menu) + `ab_glyph` 0.2 + `image` 0.25 (วาดไอคอน System Tray 64×64)
- `chrono` 0.4 + `serde` / `serde_json` 1 + `windows-sys` 0.59 (`winresource` ฝัง `assets/app.ico`)
- CLI ภายนอก: `agy` (`%LOCALAPPDATA%\agy\bin\agy.exe`), `gh` (`GitHub CLI` สำหรับ Copilot quota)
- GitHub Repo (Private): `https://github.com/nhws-me/ai-quota-tray` (branch `main`)

## โครงสร้างไฟล์
- `Cargo.toml` / `build.rs` — dependencies, `[profile.release]` (`opt-level = "s"`, `lto = true`, `strip = true`) และฝัง `assets/app.ico`
- `src/main.rs` — จุดเริ่มต้นแอป, single-instance Windows Mutex, `tray-icon` menu/events, background refresh thread และ `eframe` event loop (Popup + Setup viewports)
- `src/theme.rs` — Design Tokens (สี, ฟอนต์, ขนาดไอคอน, timeout), settings (`settings.json`) และ log rotation (`agy_tray.log` ≤ 256 KB)
- `src/providers.rs` — Data models และตัวดึงโควต้า (`agy`, GitHub Copilot, OpenAI/Codex, Claude/Claude Code)
- `src/icon_render.rs` — วาดไอคอนสี่เหลี่ยม Meter 64×64 (supersampled 256×256: `5H` ตัวเลขขาวตรงกลาง + ขอบ `WK` วิ่ง 4 ด้าน สี 4 ระดับ) และตัด Tooltip ≤ 127 ตัวอักษร
- `src/popup_ui.rs` — หน้าต่าง Popup `egui` มุมขวาล่างเหนือ Taskbar (4 แท็บ, หลอดลายเฉียง, เวลารีเซ็ตภาษาไทย, auto-close เมื่อคลิกนอกหน้าต่าง/กด `Esc`)
- `src/setup_ui.rs` — หน้าต่างตั้งค่าบริการ AI (ตรวจสถานะ/ติดตั้ง/เข้าสู่ระบบบน background thread, ซ่อนคอนโซลด้วย `CREATE_NO_WINDOW`, เปิดคอนโซลใหม่สำหรับ login)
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
