# ai-quota-tray

สคริปต์ Python แสดงโควต้า AI แบบมินิมอลบน **Windows 11 System Tray**

## ฟีเจอร์
- แสดง **1 ไอคอนกรอบสี่เหลี่ยม Meter** พื้นเข้ม (`#111827`) ที่ System Tray: ตัวเลขขาวใหญ่ตรงกลางคือ `5H` (ราย 5 ชั่วโมง) และขอบสีรอบกรอบคือ `WK` (รายสัปดาห์) วิ่ง ล่าง→ขวา→บน→ซ้าย (ด้านละ 25%)
- สีขอบตามโควต้า `WK` คงเหลือ (4 ระดับ): เขียว (`75–100%`), เหลือง (`50–74%`), ส้ม (`25–49%`), แดง (`0–24%`), เทา (โหลดไม่ได้)
- **Tooltip:** แสดง `%` และเวลารีเซ็ตของ `agy` พร้อมสรุปย่อของ Copilot / OpenAI / Claude (ตัดไม่เกิน 127 ตัวอักษรตามข้อจำกัดของ Windows)
- **หน้าต่างรายละเอียด (คลิกขวา → `ดูรายละเอียดทั้งหมด`):** การ์ดสีเข้ม frameless มุมขวาล่างเหนือ Taskbar ใช้ฟอนต์ `IBM Plex Sans Thai` (บันเดิลไว้ในโฟลเดอร์ `fonts/` พร้อม fallback เป็น Segoe UI) แสดงโควต้าของ `agy`, GitHub Copilot, OpenAI/Codex และ Claude/Claude Code พร้อมหลอดสถานะและเวลารีเซ็ต
- เรียก subprocess ด้วย `CREATE_NO_WINDOW` ไม่มีหน้าต่างดำกระพริบ
- อัปเดตอัตโนมัติทุก 5 นาที

## ข้อกำหนด
- Windows 11 + Python 3.10+
- `agy` CLI (`%LOCALAPPDATA%\agy\bin\agy.exe`) — ติดตั้งได้ด้วย `irm https://antigravity.google/cli/install.ps1 | iex`
- (ตัวเลือก) GitHub CLI (`gh`) ที่ล็อกอินแล้ว สำหรับดึงโควต้า GitHub Copilot

## ติดตั้งด่วนบนเครื่องอื่น (วางคำสั่งนี้ใน `agy` ได้เลย)
```text
ช่วยติดตั้งและเปิดใช้งานโปรเจ็กต์ ai-quota-tray (https://github.com/nhws-me/ai-quota-tray) บนเครื่องนี้ให้พร้อมใช้งานหน่อย:
1. เช็กว่ามี Python 3.10+, `git`, `gh` (ล็อกอินหรือยัง) และ `agy` CLI (`%LOCALAPPDATA%\agy\bin\agy.exe`) หรือไม่ ถ้าไม่มี `agy` ให้ติดตั้งด้วย `irm https://antigravity.google/cli/install.ps1 | iex` (ถ้า `gh` ยังไม่ล็อกอิน ให้แจ้งผมให้ล็อกอินก่อน)
2. Clone repo `nhws-me/ai-quota-tray` ลงโฟลเดอร์ `C:\Users\%USERNAME%\ai-quota-tray` (ถ้ามีอยู่แล้วให้ `git pull` แทน)
3. รัน `pip install -r requirements.txt`
4. รันโปรแกรมแบบซ่อนหน้าต่างด้วย `pythonw agy_tray.py` แล้วตรวจว่า process ทำงานและไม่มี error ใน `agy_tray.log`
5. สร้าง Shortcut ชื่อ `AI Quota Tray` ไปวางใน `shell:startup` เพื่อให้เปิดอัตโนมัติพร้อม Windows
```

## การติดตั้งและใช้งาน (ทำเอง)
```powershell
gh repo clone nhws-me/ai-quota-tray
cd ai-quota-tray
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
5. *(ตัวเลือก) เปลี่ยนไอคอนให้ Shortcut:* คลิกขวาที่ Shortcut → **Properties** → แท็บ **Shortcut** → ปุ่ม **Change Icon...** → กด **Browse...** แล้วเลือกไฟล์ `assets\app.ico` ในโฟลเดอร์โปรเจ็กต์ → กด **OK** ทั้งสองหน้าต่าง
