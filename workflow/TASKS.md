# TASKS — ai-quota-tray

## Pending (P0 / P2)
### P0
*(ว่าง)*

### P2 (ความเนียนเพิ่มเติม / Nice-to-have)
*(ว่าง)*

## In Progress
*(ว่าง)*

## Done (ล่าสุด)
- [x] Phase 4 (Token Dashboard) — สร้าง `src/analytics/worker.rs` (85 บรรทัด) และแยก `src/runtime.rs` (134 บรรทัด) คุมขนาด `src/main.rs` (468 บรรทัด), เชื่อม background scan worker + Dashboard Viewport (`1080×720`) ใน `src/main.rs`, เพิ่มแถบสรุป 1 บรรทัด (`Today: XX.XM (~$X.XX) · Cache XX%` + `Dashboard ↗`) ใต้แท็บ `agy` ใน `src/popup_ui/mod.rs`, เพิ่มเมนูคลิกขวา `Token Usage Dashboard...` ใน `src/win_tray.rs`, ผ่าน `cargo test` (39 passed) และ `cargo build --release` (`5.38 MB`, เปิดใช้งานจริง PID ทำงานปกติ), อัปเดต `workflow/CONTEXT.md` และ `README.md` (ย้ายงานเก่า 11 งานไป `workflow/ARCHIVE.md` ตามกฎ Auto-Archive)
- [x] Phase 3 (Token Dashboard) — สร้าง `src/dashboard_ui/tables.rs` (362 บรรทัด) และ `src/dashboard_ui/export.rs` (148 บรรทัด) เชื่อมเข้า `src/dashboard_ui/mod.rs` (288 บรรทัด): ส่วนกลาง 2 คอลัมน์ `Usage by Project` (ranked bars + Cache% + Est. $ + คลิกกรอง/คลิกซ้ำยกเลิก) และ `Usage by Model`, ส่วนล่าง `Conversations Explorer` (Search + Sort: `Tokens` / `Est. $` / `Date`), `Privacy Mode` ซ่อนชื่อโปรเจ็กต์/แชทสอดคล้องทั้ง dropdown/ตาราง/ค้นหา/CSV, ปุ่ม `Export CSV` บันทึกลงโฟลเดอร์ `Downloads` พร้อม UTF-8 BOM และแจ้ง path ใน header, ข้อความ disclaimer ท้ายหน้า (`cargo check` 0 warnings, `cargo test` 39 passed)
- [x] Phase 2 (Token Dashboard) — สร้างโมดูล `src/dashboard_ui/` (`mod.rs`, `widgets.rs`, `kpi.rs`, `charts.rs`, `ring.rs` ทุกไฟล์ ≤ 358 บรรทัด) โทนมืดเดียวกับ `src/theme.rs` ภาษาอังกฤษล้วน: Header bar (`Privacy: OFF/ON`, `Refresh`, `Export CSV`), Filter bar (`All Time`/`Last 30d`/`Last 7d`/`Today`, Project, Model), 6 KPI Cards + แถบ `Saved by Prompt Caching`, กราฟ Stacked Bar (`Daily`/`Monthly` + hover tooltip) และวงแหวน Orbital Cache-Hit Ring + สัดส่วน 4 หมวด (`cargo check` 0 warnings, `cargo test` 36 passed)
- [x] Phase 1 (Token Dashboard) — เพิ่ม `rusqlite` (`bundled`) และสร้าง `src/analytics/` (`proto.rs`, `pricing.rs`, `scanner.rs`, `readers.rs`, `mod.rs`, `tests.rs` ทุกไฟล์ ≤ 364 บรรทัด) อ่าน `conversations/*.db`, `conversation_summaries.db`, `transcript.jsonl` แบบ read-only พร้อม `mtime`/`wal` cache, ตารางราคา API (รองรับ >200K + Cache Savings) และ unit tests (`cargo test` 29 passed)
- [x] Phase 2 (CheckPro) — บันทึกรูปหน้าจอแอปจริงไว้ที่ `assets/preview.png` และแทรกแสดงใน `README.md` ใต้ชื่อและคำอธิบายโปรเจ็กต์
