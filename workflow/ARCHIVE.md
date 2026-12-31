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
