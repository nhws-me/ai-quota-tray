# TASKS — ai-quota-tray

## Pending (P0 / P2)
### P0
- [ ] Phase 4 (Token Dashboard) — เชื่อม background worker + Dashboard Viewport ใน `src/main.rs`, เพิ่มแถบสรุป 1 บรรทัด (`Today: XX.XM (~$X.XX) · Cache XX%` + `Dashboard ↗`) ใต้แท็บ `agy` ใน `src/popup_ui/mod.rs`, เพิ่มเมนูคลิกขวา Tray ใน `src/win_tray.rs`, build release และอัปเดต `workflow/CONTEXT.md` + `README.md`

### P2 (ความเนียนเพิ่มเติม / Nice-to-have)
*(ว่าง)*

## In Progress
*(ว่าง)*

## Done (ล่าสุด)
- [x] Phase 3 (Token Dashboard) — สร้าง `src/dashboard_ui/tables.rs` (362 บรรทัด) และ `src/dashboard_ui/export.rs` (148 บรรทัด) เชื่อมเข้า `src/dashboard_ui/mod.rs` (288 บรรทัด): ส่วนกลาง 2 คอลัมน์ `Usage by Project` (ranked bars + Cache% + Est. $ + คลิกกรอง/คลิกซ้ำยกเลิก) และ `Usage by Model`, ส่วนล่าง `Conversations Explorer` (Search + Sort: `Tokens` / `Est. $` / `Date`), `Privacy Mode` ซ่อนชื่อโปรเจ็กต์/แชทสอดคล้องทั้ง dropdown/ตาราง/ค้นหา/CSV, ปุ่ม `Export CSV` บันทึกลงโฟลเดอร์ `Downloads` พร้อม UTF-8 BOM และแจ้ง path ใน header, ข้อความ disclaimer ท้ายหน้า (`cargo check` 0 warnings, `cargo test` 39 passed)
- [x] Phase 2 (Token Dashboard) — สร้างโมดูล `src/dashboard_ui/` (`mod.rs`, `widgets.rs`, `kpi.rs`, `charts.rs`, `ring.rs` ทุกไฟล์ ≤ 358 บรรทัด) โทนมืดเดียวกับ `src/theme.rs` ภาษาอังกฤษล้วน: Header bar (`Privacy: OFF/ON`, `Refresh`, `Export CSV`), Filter bar (`All Time`/`Last 30d`/`Last 7d`/`Today`, Project, Model), 6 KPI Cards + แถบ `Saved by Prompt Caching`, กราฟ Stacked Bar (`Daily`/`Monthly` + hover tooltip) และวงแหวน Orbital Cache-Hit Ring + สัดส่วน 4 หมวด (`cargo check` 0 warnings, `cargo test` 36 passed)
- [x] Phase 1 (Token Dashboard) — เพิ่ม `rusqlite` (`bundled`) และสร้าง `src/analytics/` (`proto.rs`, `pricing.rs`, `scanner.rs`, `readers.rs`, `mod.rs`, `tests.rs` ทุกไฟล์ ≤ 364 บรรทัด) อ่าน `conversations/*.db`, `conversation_summaries.db`, `transcript.jsonl` แบบ read-only พร้อม `mtime`/`wal` cache, ตารางราคา API (รองรับ >200K + Cache Savings) และ unit tests (`cargo test` 29 passed)
- [x] Phase 2 (CheckPro) — บันทึกรูปหน้าจอแอปจริงไว้ที่ `assets/preview.png` และแทรกแสดงใน `README.md` ใต้ชื่อและคำอธิบายโปรเจ็กต์
- [x] Phase 1 (CheckPro) — แก้ `README.md` (`tray-icon` → Native Win32 System Tray / `windows-sys`), แก้ `workflow/CONTEXT.md` (GitHub Repo เป็น `Public`), เพิ่ม panic hook (`install_panic_hook`) ใน `src/main.rs` ให้เขียนลง `agy_tray.log`, สร้าง `.github/workflows/ci.yml` (`cargo check` + `cargo test` บน `windows-latest`) และผ่าน `cargo check` / `cargo test` (21 passed)
- [x] ขยายตัวเลขบนไอคอน System Tray ให้ใหญ่เต็มกรอบมากที่สุด (`src/icon_render/mod.rs`), เพิ่ม `LICENSE` (MIT), เปิด Repo เป็น Public และปล่อย GitHub Release `v0.1.0` พร้อมแนบ `ai-quota-tray.exe`
- [x] Phase 1 — ปรับโฉมหน้า Popup รายละเอียด AI ให้มินิมอลขึ้น: แท็บทรงแคปซูลรวม (Segmented Pill `#26262B` / active `#3A3A42`), ซ่อนปุ่ม `✕`, ตัดแถบชื่อค่ายซ้ำใต้แท็บ, ลดเส้นคั่นระหว่างแถวใช้ช่องว่างแทน, คง 2 คอลัมน์ + หลอดลายเฉียงเดิม และปรับกรอบนอกโค้งมน (14px พร้อมเปิดพื้นหลังโปร่งใสใน `src/main.rs`)
- [x] เพิ่ม metadata พื้นฐานใน `Cargo.toml` (`description`, `repository`, `license`) และผ่าน `cargo check` / `cargo test` (21 passed)
- [x] เพิ่มหัวข้อ "การปล่อยเวอร์ชัน (GitHub Releases)" ใน `README.md` อธิบายขั้นตอนแนบไฟล์ `ai-quota-tray.exe` สำหรับแจกจ่ายโดยไม่ต้องติดตั้ง Rust
- [x] แตกไฟล์ Rust ที่เกิน 500 บรรทัดให้เป็นไฟล์ย่อย (`src/setup_ui/`, `src/providers/`, `src/popup_ui/`, `src/icon_render/` ทุกไฟล์ ≤ 441 บรรทัด) และอัปเดตแผนที่ไฟล์ใน `workflow/CONTEXT.md`
- [x] เพิ่ม `settings.json` ลง `.gitignore` แล้ว `git commit` + `git push` งาน Phase 2–5 ที่ยังค้างอยู่ใน working tree เรียบร้อย
- [x] Phase 5 — Build release `.exe` (`target\release\ai-quota-tray.exe`), ลบไฟล์ Python เก่า (`agy_tray.py`, `theme.py`, `providers.py`, `icon_render.py`, `popup_ui.py`, `setup_ui.py`, `requirements.txt`, `tests/test_core.py`) และอัปเดต `README.md` / `workflow/CONTEXT.md`
- [x] Phase 4 — สร้างหน้าต่างตั้งค่าบริการ AI (`src/setup_ui.rs`) ตรวจสถานะ/ติดตั้งอัตโนมัติ/เปิดหน้าต่างเข้าสู่ระบบแบบ non-blocking (Antigravity, Copilot, OpenAI, Claude) + แก้ Windows pipe deadlock ใน `run_hidden_cmd`
- [x] Phase 3 — สร้างหน้าต่าง Popup รายละเอียดแบบ frameless dark (`src/popup_ui.rs`) รองรับ 4 แท็บ, หลอด progress ลายเฉียง, ฟอนต์ไทย (`IBM Plex Sans Thai`), มุมขวาล่างเหนือ Taskbar และปิดอัตโนมัติเมื่อคลิกนอกหน้าต่าง/กด Esc
- [x] Phase 2 — สร้างตัววาดไอคอน Meter 64×64 (`src/icon_render.rs`), Tooltip ≤ 127 ตัวอักษร, single-instance Windows Mutex และ System Tray + background refresh loop (`src/main.rs`)
