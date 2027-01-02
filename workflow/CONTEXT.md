# CONTEXT — ai-quota-tray

แอป Native Rust แสดงโควต้า AI บน Windows 11 System Tray แบบมินิมอล

## Tech Stack
- Rust (edition 2021, `windows_subsystem = "windows"` ไม่มีหน้าต่างดำ)
- `eframe` + `egui` 0.31 (`glow` backend, ฝังฟอนต์ `IBM Plex Sans Thai` จาก `fonts/`)
- Native Win32 System Tray (`windows-sys` 0.59 `Shell_NotifyIconW` / `TrackPopupMenu`) + `ab_glyph` 0.2 + `image` 0.25 (วาดไอคอน 64×64)
- `chrono` 0.4 + `serde` / `serde_json` 1 + `rusqlite` (`bundled`, read-only SQLite) + `windows-sys` 0.59 (`winresource` ฝัง `assets/app.ico`)
- CLI ภายนอก: `agy` (`%LOCALAPPDATA%\agy\bin\agy.exe`), `gh` (`GitHub CLI` สำหรับ Copilot quota)
- GitHub Repo (Public): `https://github.com/nhws-me/ai-quota-tray` (branch `main`)

## โครงสร้างไฟล์
- `Cargo.toml` / `build.rs` — dependencies, `[profile.release]` (`opt-level = "s"`, `lto = true`, `strip = true`) และฝัง `assets/app.ico`
- `src/main.rs` — จุดเริ่มต้นแอป และ `eframe` event loop (Popup + Setup + Token Dashboard viewports)
- `src/runtime.rs` — single-instance Windows Mutex, panic hook และ background quota refresh worker
- `src/win_tray.rs` — Native Win32 System Tray (`Shell_NotifyIconW`, `TrackPopupMenu`, `TaskbarCreated` recovery) รองรับทั้ง Taskbar และ Overflow flyout บน Windows 11 (เมนู: `ดูรายละเอียดทั้งหมด`, `รีเฟรช`, `ตั้งค่าบริการ AI...`, `ออกจากโปรแกรม`)
- `src/theme.rs` — Design Tokens (สี, ฟอนต์, ขนาดไอคอน, timeout), settings (`settings.json`) และ log rotation (`agy_tray.log` ≤ 256 KB)
- `src/providers/` — Data models และตัวดึงโควต้า (`mod.rs` models/utils, `agy.rs`, `copilot.rs`, `external.rs` สำหรับ OpenAI/Claude)
- `src/icon_render/` — วาดไอคอน Meter 64×64 (`mod.rs` supersampled 256×256) และจัดรูปแบบ/ตัด Tooltip ≤ 127 ตัวอักษร (`tooltip.rs`)
- `src/popup_ui/` — หน้าต่าง Popup `egui` มุมขวาล่าง (`mod.rs` state/layout + แถบสรุป Token 1 บรรทัดใต้แท็บ `agy` + ปุ่ม `Dashboard ↗`, `widgets.rs` หลอดลายเฉียง/ตัวแบ่ง, `helpers.rs` ฟอนต์ไทย/work area/เวลารีเซ็ต)
- `src/setup_ui/` — หน้าต่างตั้งค่าบริการ AI (`mod.rs` UI/worker, `widgets.rs` การ์ด/ปุ่ม, `checks.rs` ตรวจสถานะ CLI, `installer.rs` ติดตั้ง/เปิดหน้าต่าง login)
- `src/analytics/` — ระบบวิเคราะห์การใช้ Token แบบ read-only (`mod.rs` models/aggregation/filter, `proto.rs` protobuf/model aliases, `pricing.rs` ราคา API + cache savings, `readers.rs` อ่าน `conversations/*.db` / `conversation_summaries.db` / `transcript.jsonl`, `scanner.rs` incremental `mtime`/`-wal` cache, `insights.rs` วิเคราะห์แชทบวม/Cache-Hit/โมเดลหรือโปรเจ็กต์กินงบสูงสุด, `worker.rs` background scan thread, `tests.rs` unit tests)
- `src/dashboard_ui/` — หน้าต่าง Token Usage Dashboard (`mod.rs` layout/state, `i18n.rs` ข้อความ TH/EN, `widgets.rs` tokens/formatters/header/ปุ่ม `TH | EN`/filter bar, `insights_card.rs` กล่องคำแนะนำประหยัด Token / Actionable Insights, `kpi.rs` 6 KPI cards + Cache Savings bar, `charts.rs` Stacked Bar Daily/Monthly, `ring.rs` Orbital Cache-Hit Ring + 4-category breakdown, `tables.rs` Project/Model breakdowns + Conversations Explorer, `export.rs` UTF-8 BOM CSV export ลง `Downloads` + disclaimer)
- `fonts/` — ฟอนต์ `IBMPlexSansThai-Regular.ttf` และ `IBMPlexSansThai-Bold.ttf` (ฝังเข้า binary ด้วย `include_bytes!`)
- `assets/` — ไอคอน `app.ico` และภาพหน้าจอ `preview.png`
- `README.md` — คู่มือ Build/ใช้งาน และวิธีวาง Shortcut ใน `shell:startup`
- `AGENTS.md` — กฎการทำงานของ AI ในโปรเจ็กต์นี้
- `workflow/` — เอกสารงาน (`CONTEXT.md`, `TASKS.md`, `ARCHIVE.md`, `RULES.md`)

## ผู้ให้บริการที่รองรับ
- **Antigravity (`agy`):** ดึงจริงผ่าน `agy usage --json` (fallback: `agy -p "/usage" --output-format json`)
- **GitHub Copilot:** ดึงจริงผ่าน `gh api /copilot_internal/user`
- **OpenAI / Codex:** อ่านจาก `~/.codex/sessions/**/*.jsonl` (`rate_limits`) ถ้ามี ไม่งั้นแสดง `N/A`
- **Claude / Claude Code:** ตรวจ `~/.claude` / `claude` CLI ถ้าไม่มีแสดง `N/A`
