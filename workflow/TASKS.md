# TASKS — ai-quota-tray

## Pending (P0 / P2)
### P0
*(ว่าง)*

### P2 (ความเนียนเพิ่มเติม / Nice-to-have)
- [ ] แตกไฟล์ Rust ที่เกิน 500 บรรทัดให้เป็นไฟล์ย่อย (`src/setup_ui.rs` 1,212 บรรทัด, `src/providers.rs` 705 บรรทัด, `src/popup_ui.rs` 680 บรรทัด, `src/icon_render.rs` 547 บรรทัด) และอัปเดตแผนที่ไฟล์ใน `workflow/CONTEXT.md`
- [ ] เพิ่ม metadata พื้นฐานใน `Cargo.toml` (`description`, `repository`, `license`) สำหรับข้อมูลไฟล์ `.exe` ตอน Build / แจกจ่าย
- [ ] จัดทำขั้นตอนปล่อยไฟล์ `ai-quota-tray.exe` ผ่าน GitHub Releases (กรณีแจกให้ใช้งานโดยไม่ต้องติดตั้ง Rust)

## In Progress
*(ว่าง)*

## Done (ล่าสุด)
- [x] เพิ่ม `settings.json` ลง `.gitignore` แล้ว `git commit` + `git push` งาน Phase 2–5 ที่ยังค้างอยู่ใน working tree เรียบร้อย
- [x] Phase 5 — Build release `.exe` (`target\release\ai-quota-tray.exe`), ลบไฟล์ Python เก่า (`agy_tray.py`, `theme.py`, `providers.py`, `icon_render.py`, `popup_ui.py`, `setup_ui.py`, `requirements.txt`, `tests/test_core.py`) และอัปเดต `README.md` / `workflow/CONTEXT.md`
- [x] Phase 4 — สร้างหน้าต่างตั้งค่าบริการ AI (`src/setup_ui.rs`) ตรวจสถานะ/ติดตั้งอัตโนมัติ/เปิดหน้าต่างเข้าสู่ระบบแบบ non-blocking (Antigravity, Copilot, OpenAI, Claude) + แก้ Windows pipe deadlock ใน `run_hidden_cmd`
- [x] Phase 3 — สร้างหน้าต่าง Popup รายละเอียดแบบ frameless dark (`src/popup_ui.rs`) รองรับ 4 แท็บ, หลอด progress ลายเฉียง, ฟอนต์ไทย (`IBM Plex Sans Thai`), มุมขวาล่างเหนือ Taskbar และปิดอัตโนมัติเมื่อคลิกนอกหน้าต่าง/กด Esc
- [x] Phase 2 — สร้างตัววาดไอคอน Meter 64×64 (`src/icon_render.rs`), Tooltip ≤ 127 ตัวอักษร, single-instance Windows Mutex และ System Tray + background refresh loop (`src/main.rs`)
