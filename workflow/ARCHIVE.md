# ARCHIVE — ai-quota-tray

งานที่เสร็จแล้วซึ่งถูกย้ายมาจาก `workflow/TASKS.md` เพื่อประหยัด Token

- [x] ติดตั้ง/ตรวจสอบ `agy` CLI (`%LOCALAPPDATA%\agy\bin\agy.exe`), `gh` CLI และไลบรารี `pystray`, `pillow`
- [x] สร้าง `agy_tray.py` พร้อมเมนูคลิกขวา (`ดูรายละเอียดทั้งหมด`, `รีเฟรชทันที`, `ออกจากโปรแกรม`) และรองรับ `agy`, Copilot, OpenAI/Codex, Claude
- [x] สร้าง private GitHub repository `nhws-me/ai-quota-tray` และ push ขึ้น `main`
- [x] รวมไอคอน `5H`/`WK` เป็นการ์ดสีเข้มมุมโค้งอันเดียว (`#111827`) เพื่ออ่านชัดบนพื้นหลังฟ้า และขยายฟอนต์หน้าต่าง Popup
- [x] Phase 1 — วางโครง Cargo project (`Cargo.toml`, `build.rs` ฝัง `assets/app.ico`, `src/theme.rs`, `src/providers.rs`) + ย้าย logic ดึงโควต้า (`agy`, Copilot, OpenAI/Codex, Claude), settings/log rotation และ unit tests (`cargo test` ผ่าน 11/11)
- [x] เพิ่มคำอธิบายสั้นๆ ท้ายหน้าต่าง Popup บอกความหมาย `5H`/`WK` และเกณฑ์สี 4 ระดับ (`75–100` เขียว / `50–74` เหลือง / `25–49` ส้ม / `0–24` แดง)
- [x] สร้างไฟล์ไอคอน `assets/app.ico` (และสคริปต์/วิธีผูกกับ Shortcut) เพื่อใช้เป็นไอคอนของ Shortcut ใน Start Menu / `shell:startup`
- [x] เพิ่มชุดทดสอบอัตโนมัติ (`tests/test_core.py`) ครอบคลุมเกณฑ์สี 4 ระดับ, `format_reset_time`, ตัด Tooltip ≤ 127 ตัวอักษร, `render_meter_icon` (`64×64`), และการอ่าน JSON ของ `agy`/Copilot (mock)
- [x] เพิ่มระบบกันเปิดโปรแกรมซ้ำ 2 ตัว (single-instance lock ด้วย Windows Mutex) ใน `agy_tray.py`
- [x] จำกัดขนาดไฟล์ `agy_tray.log` ใน `theme.py` (หมุนไฟล์/ตัดเก็บเฉพาะช่วงล่าสุดเมื่อไฟล์เกิน 256 KB)
- [x] ทำความสะอาดโปรเจ็กต์ (CheckClean): แตก `agy_tray.py` เป็น `theme.py` / `providers.py` / `icon_render.py` / `popup_ui.py`, ลบ dead fields (`agy_other_5h_pct`/`agy_other_wk_pct`), ย้ายงานเก่าไป `ARCHIVE.md`, และอัปเดตเอกสารให้ตรงปัจจุบัน
- [x] เปลี่ยนไอคอน Tray เป็นกรอบสี่เหลี่ยม Meter ใช้พื้นที่เต็มช่อง (`5H` ตัวเลขขาวใหญ่เต็มกรอบ + ขอบ `WK` วิ่ง ล่าง→ขวา→บน→ซ้าย เปลี่ยนสีทั้งกรอบ 4 ระดับ: เขียว 75–100 / เหลือง 50–74 / ส้ม 25–49 / แดง 0–24)
- [x] ดาวน์โหลด `IBM Plex Sans Thai` (`Regular`/`Bold`) ไว้ใน `fonts/` และโหลดเข้า process ด้วย `AddFontResourceExW(FR_PRIVATE)` ให้ Popup แสดงฟอนต์จริงได้ทันทีโดยไม่ต้องติดตั้งลง Windows
- [x] แยก 2 ไอคอน Tray (`5H` / `WK`) ตัวเลขสีขาวใหญ่เต็มช่องพร้อมเงาบาง + แถบสีด้านล่าง (`5H` แถบเต็ม / `WK` แถบแบ่ง 2 ท่อน) และแก้เลข `100` ไม่ให้ถูกตัดขอบ
- [x] เปลี่ยนฟอนต์หน้าต่าง Popup รายละเอียดเป็น `IBM Plex Sans Thai` (พร้อม fallback เป็น `Segoe UI` หากระบบยังไม่เห็นฟอนต์ใน `tkinter`)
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
