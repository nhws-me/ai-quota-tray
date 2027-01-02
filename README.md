# ai-quota-tray

แอป Native Rust (Pure Rust: `eframe`/`egui` + Native Win32 System Tray / `windows-sys`) แสดงโควต้า AI แบบมินิมอลบน **Windows 11 System Tray**

![AI Quota Tray Preview](assets/preview.png)

## ฟีเจอร์
- แสดง **1 ไอคอนกรอบสี่เหลี่ยม Meter** พื้นเข้ม (`#111827`) ที่ System Tray: ตัวเลขขาวใหญ่ตรงกลางคือ `5H` (ราย 5 ชั่วโมง) และขอบสีรอบกรอบคือ `WK` (รายสัปดาห์) วิ่ง ล่าง→ขวา→บน→ซ้าย (ด้านละ 25%)
- สีขอบตามโควต้า `WK` คงเหลือ (4 ระดับ): เขียว (`75–100%`), เหลือง (`50–74%`), ส้ม (`25–49%`), แดง (`0–24%`), เทา (โหลดไม่ได้)
- **Tooltip:** แสดง `%` และเวลารีเซ็ตของ `agy` พร้อมสรุปย่อของ Copilot / OpenAI / Claude (ตัดไม่เกิน 127 ตัวอักษรตามข้อจำกัดของ Windows)
- **หน้าต่างรายละเอียด (คลิกซ้าย หรือ คลิกขวา → `ดูรายละเอียดทั้งหมด`):** การ์ดสีเข้ม frameless มุมขวาล่างเหนือ Taskbar ใช้ฟอนต์ `IBM Plex Sans Thai` ที่ฝังมากับไฟล์ `.exe` แสดง 4 แท็บ (`agy`, `Copilot`, `OpenAI`, `Claude`) พร้อมหลอดสถานะลายเฉียง เวลารีเซ็ตภาษาไทย และแถบสรุป Token 1 บรรทัด (`Today: XX.XM (~$X.XX) · Cache XX%` + ปุ่ม `Dashboard ↗` + บรรทัดเตือนภาษาไทยสีส้มเมื่อมีแชทบวม) ด้านล่างแท็บ `agy` ปิดอัตโนมัติเมื่อคลิกนอกหน้าต่างหรือกด `Esc`
- **เมนูคลิกขวา (System Tray):** `ดูรายละเอียดทั้งหมด`, `รีเฟรช`, `ตั้งค่าบริการ AI...`, และ `ออกจากโปรแกรม` (เปิด Dashboard ผ่านปุ่ม `Dashboard ↗` ในแท็บ `agy`)
- **Token Usage Dashboard (ปุ่ม `Dashboard ↗` ในแท็บ `agy`):** อ่านประวัติการใช้ Token จาก Antigravity (`conversations/*.db`, `conversation_summaries.db`, `transcript.jsonl`) แบบ read-only ใน background thread พร้อมปุ่มสลับภาษา **`TH | EN`** บนแถบหัว (ค่าเริ่มต้น TH และจำค่าลง `settings.json`), กล่อง **`คำแนะนำประหยัด Token` / `Actionable Insights`** (เตือนแชทบวม, Cache-Hit ต่ำพร้อมประมาณ `$`, และโมเดล/โปรเจ็กต์กินงบสูงสุด พร้อมปุ่มกรองไปดูแชท), ตัวกรอง (`All Time`/`Last 30d`/`Last 7d`/`Today`, Project, Model), 6 KPI Cards + `Saved by Prompt Caching`, กราฟ Stacked Bar (`Daily`/`Monthly`), วงแหวน Orbital Cache-Hit Ring, ตารางแยกตาม Project/Model, `Conversations Explorer` (Search/Sort), `Privacy Mode` และปุ่ม `Export CSV` (บันทึกลงโฟลเดอร์ `Downloads` พร้อม UTF-8 BOM)
- **หน้าต่างตั้งค่าบริการ AI (คลิกขวา → `ตั้งค่าบริการ AI...`):** ตรวจสถานะ ติดตั้ง และเปิดหน้าต่างเข้าสู่ระบบแบบไม่ค้างหน้าจอ
- ซ่อนหน้าต่างคอนโซลอัตโนมัติ (`windows_subsystem = "windows"`), กันเปิดโปรแกรมซ้ำด้วย Windows Mutex (`Local\ai_quota_tray_single_instance`) และอัปเดตอัตโนมัติทุก 5 นาที

## ข้อกำหนด
- Windows 11
- Rust toolchain (`cargo` / `rustc`) สำหรับ Build จากซอร์สโค้ด
- `agy` CLI (`%LOCALAPPDATA%\agy\bin\agy.exe`) — ติดตั้งได้จากหน้า `ตั้งค่าบริการ AI...` หรือ `irm https://antigravity.google/cli/install.ps1 | iex`
- (ตัวเลือก) GitHub CLI (`gh`) ที่ล็อกอินแล้ว สำหรับดึงโควต้า GitHub Copilot

## การ Build และใช้งาน (Rust)
```powershell
gh repo clone nhws-me/ai-quota-tray
cd ai-quota-tray
cargo test
cargo build --release
```
ไฟล์โปรแกรมจะอยู่ที่:
```text
target\release\ai-quota-tray.exe
```
รันได้ทันทีโดยดับเบิลคลิก `target\release\ai-quota-tray.exe` หรือสั่งผ่าน PowerShell:
```powershell
Start-Process .\target\release\ai-quota-tray.exe
```

## เปิดอัตโนมัติพร้อม Windows (`shell:startup`)
1. กด `Win + R` พิมพ์ `shell:startup` แล้วกด Enter
2. คลิกขวา → **New** → **Shortcut**
3. เลือกไฟล์ `ai-quota-tray.exe` (เช่น `C:\Path\To\ai-quota-tray\target\release\ai-quota-tray.exe`)
4. กด Next → ตั้งชื่อ `AI Quota Tray` → Finish *(ไอคอน `assets\app.ico` ถูกฝังไว้ใน `.exe` แล้ว)*

## การปล่อยเวอร์ชัน (GitHub Releases)
กรณีต้องการแจกจ่ายให้ผู้อื่นดาวน์โหลดไฟล์ `ai-quota-tray.exe` ไปใช้งานได้ทันทีโดยไม่ต้องติดตั้ง Rust:
1. Build ไฟล์เวอร์ชัน Release ล่าสุด (หากมีการแก้ไขโค้ดหรือเพิ่มเลข `version` ใน `Cargo.toml`):
   ```powershell
   cargo test
   cargo build --release
   ```
   ไฟล์ที่ได้จะอยู่ที่ `target\release\ai-quota-tray.exe`
2. เปิดหน้า GitHub Repository (`https://github.com/nhws-me/ai-quota-tray`) → เมนู **Releases** → **Draft a new release**
3. ตั้ง **Tag version** ให้ตรงกับ `version` ใน `Cargo.toml` (เช่น `v0.1.0`) และใส่ชื่อ/รายละเอียดการเปลี่ยนแปลงสั้นๆ
4. ลากไฟล์ `target\release\ai-quota-tray.exe` ไปวางในช่อง **Attach binaries**
5. กด **Publish release** — ผู้ใช้คนอื่นสามารถกดโหลด `ai-quota-tray.exe` ไปดับเบิลคลิกใช้งานได้ทันที *(หรือสร้างผ่าน CLI ด้วย `gh release create v0.1.0 target\release\ai-quota-tray.exe --title "v0.1.0" --notes "Initial release"`)*
