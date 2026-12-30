# agy-quota-tray

สคริปต์ Python แสดงโควต้า AI แบบมินิมอลบน **Windows 11 System Tray**

## ฟีเจอร์
- แสดง **2 ไอคอนตัวเลขของ `agy`** คู่กันที่ System Tray: `5H` (ราย 5 ชั่วโมง) และ `WK` (รายสัปดาห์) พื้นหลังโปร่งใส ฟอนต์ Segoe UI Bold
- สีตัวเลขตามโควต้าคงเหลือ: เขียว (`>= 50%`), เหลือง (`>= 20%`), แดง (`< 20%`), เทา (โหลดไม่ได้)
- **Tooltip:** แสดง `%` และเวลารีเซ็ตของ `agy` พร้อมสรุปย่อของ Copilot / OpenAI / Claude (ตัดไม่เกิน 127 ตัวอักษรตามข้อจำกัดของ Windows)
- **หน้าต่างรายละเอียด (คลิกขวา → `ดูรายละเอียดทั้งหมด`):** การ์ดสีเข้ม frameless มุมขวาล่างเหนือ Taskbar แสดงโควต้าของ `agy`, GitHub Copilot, OpenAI/Codex และ Claude/Claude Code พร้อมหลอดสถานะและเวลารีเซ็ต
- เรียก subprocess ด้วย `CREATE_NO_WINDOW` ไม่มีหน้าต่างดำกระพริบ
- อัปเดตอัตโนมัติทุก 5 นาที

## ข้อกำหนด
- Windows 11 + Python 3.10+
- `agy` CLI (`%LOCALAPPDATA%\agy\bin\agy.exe`) — ติดตั้งได้ด้วย `irm https://antigravity.google/cli/install.ps1 | iex`
- (ตัวเลือก) GitHub CLI (`gh`) ที่ล็อกอินแล้ว สำหรับดึงโควต้า GitHub Copilot

## การติดตั้งและใช้งาน
```powershell
pip install -r requirements.txt
pythonw agy_tray.py
```

## เปิดอัตโนมัติพร้อม Windows (`shell:startup`)
1. กด `Win + R` พิมพ์ `shell:startup` แล้วกด Enter
2. คลิกขวา → **New** → **Shortcut**
3. ใส่ตำแหน่งไฟล์ (ปรับ path ตามเครื่องของคุณ):
   ```text
   "C:\Path\To\pythonw.exe" "C:\Path\To\agy_tray.py"
   ```
4. กด Next → ตั้งชื่อ → Finish
