# TASKS — ai-quota-tray

## Pending (P0 / P2)
*(ว่าง)*

## In Progress
*(ว่าง)*

## Done (ล่าสุด)
- [x] เปลี่ยนไอคอน Tray เป็นกรอบสี่เหลี่ยม Meter ใช้พื้นที่เต็มช่อง (`5H` ตัวเลขขาวใหญ่เต็มกรอบ + ขอบ `WK` วิ่ง ล่าง→ขวา→บน→ซ้าย เปลี่ยนสีทั้งกรอบ 4 ระดับ: เขียว 75–100 / เหลือง 50–74 / ส้ม 25–49 / แดง 0–24)
- [x] ดาวน์โหลด `IBM Plex Sans Thai` (`Regular`/`Bold`) ไว้ใน `fonts/` และโหลดเข้า process ด้วย `AddFontResourceExW(FR_PRIVATE)` ให้ Popup แสดงฟอนต์จริงได้ทันทีโดยไม่ต้องติดตั้งลง Windows
- [x] แยก 2 ไอคอน Tray (`5H` / `WK`) ตัวเลขสีขาวใหญ่เต็มช่องพร้อมเงาบาง + แถบสีด้านล่าง (`5H` แถบเต็ม / `WK` แถบแบ่ง 2 ท่อน) และแก้เลข `100` ไม่ให้ถูกตัดขอบ
- [x] เปลี่ยนฟอนต์หน้าต่าง Popup รายละเอียดเป็น `IBM Plex Sans Thai` (พร้อม fallback เป็น `Segoe UI` หากระบบยังไม่เห็นฟอนต์ใน `tkinter`)
- [x] ติดตั้ง/ตรวจสอบ `agy` CLI (`%LOCALAPPDATA%\agy\bin\agy.exe`), `gh` CLI และไลบรารี `pystray`, `pillow`
- [x] สร้าง `agy_tray.py` พร้อมเมนูคลิกขวา (`ดูรายละเอียดทั้งหมด`, `รีเฟรชทันที`, `ออกจากโปรแกรม`) และรองรับ `agy`, Copilot, OpenAI/Codex, Claude
- [x] สร้าง private GitHub repository `nhws-me/ai-quota-tray` และ push ขึ้น `main`
- [x] รวมไอคอน `5H`/`WK` เป็นการ์ดสีเข้มมุมโค้งอันเดียว (`#111827`) เพื่ออ่านชัดบนพื้นหลังฟ้า และขยายฟอนต์หน้าต่าง Popup
- [x] นำกฎ Playbook (`AGENTS.md` และ `workflow/`) มาใส่ในโปรเจ็กต์
