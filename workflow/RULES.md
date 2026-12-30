# RULES — ai-quota-tray

1. **ห้ามมีหน้าต่างดำกระพริบ:** ทุกคำสั่ง `subprocess.run` บน Windows ต้องใส่ `creationflags=CREATE_NO_WINDOW`
2. **ห้ามหลุด Secret ขึ้น Git:** ห้าม hardcode token, รหัสผ่าน หรือพิมพ์ค่าจาก `~/.codex/auth.json` / `gh auth` ลงโค้ดหรือ log
3. **จำกัด Tooltip ไม่เกิน 127 ตัวอักษร:** ตามข้อกำหนด Windows `NOTIFYICONDATA.szTip`
4. **ไม่พังเมื่อค่ายอื่นไม่มีข้อมูล:** ถ้า Copilot / OpenAI / Claude ไม่ได้ล็อกอินหรือไม่มีข้อมูล ให้แสดง `N/A` เสมอ
5. **ไอคอน System Tray ต้องอ่านชัดบนทุกสี Taskbar:** ใช้กรอบสี่เหลี่ยม Meter พื้นเข้ม (`#111827`) ตัวเลข `5H` สีขาวใหญ่ตรงกลาง + ขอบ `WK` วิ่ง 4 ด้าน (ล่าง→ขวา→บน→ซ้าย) สี 4 ระดับ (เขียว/เหลือง/ส้ม/แดง)
6. **อัปเดตอัตโนมัติทุก 5 นาที** และไม่เปิดหน้าต่าง Popup ซ้อนกันหลายอัน
7. **ไม่เก็บไฟล์ log ใน Git:** `agy_tray.log` ถูก ignore ด้วย `.gitignore`
