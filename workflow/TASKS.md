# TASKS — ai-quota-tray

## Pending (P0 / P2)
*(ว่าง)*

## In Progress
*(ว่าง)*

## Done (ล่าสุด)
- [x] ทำความสะอาดโปรเจ็กต์ (CheckClean): แตก `agy_tray.py` เป็น `theme.py` / `providers.py` / `icon_render.py` / `popup_ui.py`, ลบ dead fields (`agy_other_5h_pct`/`agy_other_wk_pct`), ย้ายงานเก่าไป `ARCHIVE.md`, และอัปเดตเอกสารให้ตรงปัจจุบัน
- [x] เปลี่ยนไอคอน Tray เป็นกรอบสี่เหลี่ยม Meter ใช้พื้นที่เต็มช่อง (`5H` ตัวเลขขาวใหญ่เต็มกรอบ + ขอบ `WK` วิ่ง ล่าง→ขวา→บน→ซ้าย เปลี่ยนสีทั้งกรอบ 4 ระดับ: เขียว 75–100 / เหลือง 50–74 / ส้ม 25–49 / แดง 0–24)
- [x] ดาวน์โหลด `IBM Plex Sans Thai` (`Regular`/`Bold`) ไว้ใน `fonts/` และโหลดเข้า process ด้วย `AddFontResourceExW(FR_PRIVATE)` ให้ Popup แสดงฟอนต์จริงได้ทันทีโดยไม่ต้องติดตั้งลง Windows
- [x] แยก 2 ไอคอน Tray (`5H` / `WK`) ตัวเลขสีขาวใหญ่เต็มช่องพร้อมเงาบาง + แถบสีด้านล่าง (`5H` แถบเต็ม / `WK` แถบแบ่ง 2 ท่อน) และแก้เลข `100` ไม่ให้ถูกตัดขอบ
- [x] เปลี่ยนฟอนต์หน้าต่าง Popup รายละเอียดเป็น `IBM Plex Sans Thai` (พร้อม fallback เป็น `Segoe UI` หากระบบยังไม่เห็นฟอนต์ใน `tkinter`)
