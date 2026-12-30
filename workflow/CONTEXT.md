# CONTEXT — ai-quota-tray

สคริปต์ Python แสดงโควต้า AI บน Windows 11 System Tray แบบมินิมอล

## Tech Stack
- Python 3.12 (`pythonw.exe` สำหรับรันแบบไม่มีหน้าต่างคอนโซล)
- `pystray` + `pillow` (วาดและแสดงไอคอน System Tray กรอบ Meter 64×64)
- `tkinter` (หน้าต่าง Popup สีเข้มแบบ frameless ใช้ฟอนต์ `IBM Plex Sans Thai` ที่บันเดิลมาใน `fonts/`)
- CLI ภายนอก: `agy` (`%LOCALAPPDATA%\agy\bin\agy.exe`), `gh` (`GitHub CLI` สำหรับ Copilot quota)
- GitHub Repo (Private): `https://github.com/nhws-me/ai-quota-tray` (branch `main`)

## โครงสร้างไฟล์
- `agy_tray.py` — โปรแกรมหลัก (tray icon, เมนูคลิกขวา, background refresh loop, เชื่อมโมดูลย่อย)
- `theme.py` — Design Tokens (สี, ฟอนต์, ขนาดไอคอน, timeout), ลงทะเบียนฟอนต์ `fonts/`, helper สี และ log
- `providers.py` — Data models และตัวดึงโควต้า (`agy`, GitHub Copilot, OpenAI/Codex, Claude/Claude Code)
- `icon_render.py` — วาดไอคอนสี่เหลี่ยม Meter (`5H` ตัวเลขขาวตรงกลาง + ขอบ `WK` วิ่ง 4 ด้าน สี 4 ระดับ) และสร้าง Tooltip (≤127 ตัวอักษร)
- `popup_ui.py` — หน้าต่าง Popup `tkinter` มุมขวาล่างเหนือ Taskbar (auto-close เมื่อคลิกนอกหน้าต่าง/กด Esc)
- `fonts/` — ฟอนต์ `IBMPlexSansThai-Regular.ttf` และ `IBMPlexSansThai-Bold.ttf`
- `assets/` — ไอคอน `app.ico` สำหรับใช้กับ Shortcut ใน Start Menu / `shell:startup`
- `requirements.txt` — รายการไลบรารี Python (`pystray`, `pillow`)
- `README.md` — คู่มือติดตั้ง/ใช้งาน และวิธีวาง Shortcut ใน `shell:startup`
- `AGENTS.md` — กฎการทำงานของ AI ในโปรเจ็กต์นี้
- `workflow/` — เอกสารงาน (`CONTEXT.md`, `TASKS.md`, `ARCHIVE.md`, `RULES.md`)

## ผู้ให้บริการที่รองรับ
- **Antigravity (`agy`):** ดึงจริงผ่าน `agy usage --json` (fallback: `agy -p "/usage" --output-format json`)
- **GitHub Copilot:** ดึงจริงผ่าน `gh api /copilot_internal/user`
- **OpenAI / Codex:** อ่านจาก `~/.codex/sessions/**/*.jsonl` (`rate_limits`) ถ้ามี ไม่งั้นแสดง `N/A`
- **Claude / Claude Code:** ตรวจ `~/.claude` / `claude` CLI ถ้าไม่มีแสดง `N/A`
