# CONTEXT — ai-quota-tray

สคริปต์ Python แสดงโควต้า AI บน Windows 11 System Tray แบบมินิมอล

## Tech Stack
- Python 3.12 (`pythonw.exe` สำหรับรันแบบไม่มีหน้าต่างคอนโซล)
- `pystray` + `pillow` (วาดและแสดงไอคอน System Tray)
- `tkinter` (หน้าต่าง Popup สีเข้มแบบ frameless)
- CLI ภายนอก: `agy` (`%LOCALAPPDATA%\agy\bin\agy.exe`), `gh` (`GitHub CLI` สำหรับ Copilot quota)
- GitHub Repo (Private): `https://github.com/nhws-me/ai-quota-tray` (branch `main`)

## โครงสร้างไฟล์
- `agy_tray.py` — โปรแกรมหลัก (ดึงโควต้า, วาดไอคอนรวม `5H`/`WK`, Tooltip, เมนูคลิกขวา, หน้าต่าง Popup)
- `requirements.txt` — รายการไลบรารี Python (`pystray`, `pillow`)
- `README.md` — คู่มือติดตั้ง/ใช้งาน และวิธีวาง Shortcut ใน `shell:startup`
- `AGENTS.md` — กฎการทำงานของ AI ในโปรเจ็กต์นี้
- `workflow/` — เอกสารงาน (`CONTEXT.md`, `TASKS.md`, `RULES.md`)

## ผู้ให้บริการที่รองรับ
- **Antigravity (`agy`):** ดึงจริงผ่าน `agy usage --json` (fallback: `agy -p "/usage" --output-format json`)
- **GitHub Copilot:** ดึงจริงผ่าน `gh api /copilot_internal/user`
- **OpenAI / Codex:** อ่านจาก `~/.codex/sessions/**/*.jsonl` (`rate_limits`) ถ้ามี ไม่งั้นแสดง `N/A`
- **Claude / Claude Code:** ตรวจ `~/.claude` / `claude` CLI ถ้าไม่มีแสดง `N/A`
