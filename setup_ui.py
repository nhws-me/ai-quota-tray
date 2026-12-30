"""Friendly one-click setup wizard for ai-quota-tray (plain Thai, no jargon)."""

from __future__ import annotations

import os
import pathlib
import shutil
import subprocess
import sys
import threading
from dataclasses import dataclass
from typing import Callable, Optional

from providers import find_agy_exe, find_exe, find_gh_exe
from theme import (
    CREATE_NO_WINDOW,
    HEX_BG,
    HEX_BORDER,
    HEX_CARD,
    HEX_GREEN,
    HEX_MUTED,
    HEX_ORANGE,
    HEX_RED,
    HEX_TEXT,
    HEX_YELLOW,
    POPUP_FONT_CHOICES,
    get_popup_font_family,
    log_error,
    register_bundled_fonts,
    resolve_popup_font,
    set_popup_font_family,
)

HEX_ACCENT = "#2563EB"
HEX_ACCENT_HOVER = "#1D4ED8"
HEX_BTN_SECONDARY = "#33333B"


@dataclass
class ServiceStatus:
    state: str  # "ready" | "needs_login" | "missing"
    label: str
    color: str
    detail: str
    missing_hint: str = ""
    exe_path: Optional[str] = None


def find_npm_exe() -> Optional[str]:
    candidates = [
        r"C:\Program Files\nodejs\npm.cmd",
        r"C:\Program Files (x86)\nodejs\npm.cmd",
    ]
    return find_exe("npm", candidates)


def find_codex_exe() -> Optional[str]:
    appdata = os.environ.get("APPDATA", "")
    candidates = [
        os.path.join(appdata, "npm", "codex.cmd"),
        os.path.join(appdata, "npm", "codex.exe"),
    ]
    return find_exe("codex", candidates)


def find_winget_exe() -> Optional[str]:
    return shutil.which("winget")


def _check_gh_logged_in(gh_exe: str) -> bool:
    try:
        proc = subprocess.run(
            [gh_exe, "auth", "status"],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=15,
            creationflags=CREATE_NO_WINDOW,
        )
        return proc.returncode == 0
    except Exception:
        return False


def _has_codex_session_data() -> bool:
    sessions_dir = pathlib.Path.home() / ".codex" / "sessions"
    if not sessions_dir.exists():
        return False
    try:
        return any(sessions_dir.rglob("*.jsonl"))
    except Exception:
        return False


def check_antigravity_status() -> ServiceStatus:
    exe = find_agy_exe()
    if exe:
        return ServiceStatus(
            state="ready",
            label="พร้อมใช้งานแล้ว",
            color=HEX_GREEN,
            detail="เชื่อมต่อ Antigravity เรียบร้อย แสดงตัวเลขบนมุมขวาล่างได้ทันที",
            exe_path=exe,
        )
    return ServiceStatus(
        state="missing",
        label="ยังไม่ได้ติดตั้ง",
        color=HEX_YELLOW,
        detail="เป็นตัวหลักสำหรับแสดงตัวเลขโควต้าบนแถบมุมขวาล่าง",
        missing_hint="ยังไม่มีตัวเชื่อม Antigravity ในเครื่องนี้ (กดติดตั้งอัตโนมัติได้เลย)",
    )


def check_copilot_status() -> ServiceStatus:
    gh_exe = find_gh_exe()
    if not gh_exe:
        hint = "ยังไม่มีตัวเชื่อม GitHub ในเครื่องนี้"
        if not find_winget_exe():
            hint = "ไม่พบตัวติดตั้งอัตโนมัติของ Windows ในเครื่องนี้"
        return ServiceStatus(
            state="missing",
            label="ยังไม่ได้ติดตั้ง",
            color=HEX_MUTED,
            detail="สำหรับผู้ที่สมัคร GitHub Copilot และต้องการดูโควต้า",
            missing_hint=hint,
        )
    if not _check_gh_logged_in(gh_exe):
        return ServiceStatus(
            state="needs_login",
            label="รอเข้าสู่ระบบ",
            color=HEX_YELLOW,
            detail="ติดตั้งตัวเชื่อมเรียบร้อยแล้ว เหลือแค่กดเข้าสู่ระบบผ่านเบราว์เซอร์",
            exe_path=gh_exe,
        )
    return ServiceStatus(
        state="ready",
        label="พร้อมใช้งานแล้ว",
        color=HEX_GREEN,
        detail="เข้าสู่ระบบ GitHub แล้ว ระบบจะดึงโควต้า Copilot ให้อัตโนมัติ",
        exe_path=gh_exe,
    )


def check_openai_status() -> ServiceStatus:
    codex_exe = find_codex_exe()
    has_data = _has_codex_session_data()
    if codex_exe and has_data:
        return ServiceStatus(
            state="ready",
            label="พร้อมใช้งานแล้ว",
            color=HEX_GREEN,
            detail="พบข้อมูลการใช้งาน OpenAI / Codex ในเครื่องแล้ว",
            exe_path=codex_exe,
        )
    if codex_exe:
        return ServiceStatus(
            state="needs_login",
            label="รอเข้าสู่ระบบ / ใช้งานครั้งแรก",
            color=HEX_YELLOW,
            detail="ติดตั้งเรียบร้อยแล้ว ต้องเปิดเข้าสู่ระบบและลองคุย 1 ครั้งเพื่อให้มีข้อมูลโควต้า",
            exe_path=codex_exe,
        )
    npm_exe = find_npm_exe()
    if not npm_exe:
        hint = "ยังไม่มีตัวช่วยพื้นฐาน (Node.js) และตัวเชื่อม OpenAI — กดติดตั้งได้เลย ระบบจะลงให้ครบทีเดียว"
        if not find_winget_exe():
            hint = "ไม่พบตัวติดตั้งอัตโนมัติของ Windows ในเครื่องนี้"
        return ServiceStatus(
            state="missing",
            label="ยังไม่ได้ติดตั้ง",
            color=HEX_MUTED,
            detail="สำหรับผู้ที่ใช้งาน ChatGPT / Codex และต้องการดูโควต้า",
            missing_hint=hint,
        )
    return ServiceStatus(
        state="missing",
        label="ยังไม่ได้ติดตั้ง",
        color=HEX_MUTED,
        detail="สำหรับผู้ที่ใช้งาน ChatGPT / Codex และต้องการดูโควต้า",
        missing_hint="ยังไม่มีตัวเชื่อม OpenAI ในเครื่องนี้ (กดติดตั้งอัตโนมัติได้เลย)",
    )


def _run_hidden(cmd: list[str], timeout: int = 300) -> subprocess.CompletedProcess:
    return subprocess.run(
        cmd,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=timeout,
        creationflags=CREATE_NO_WINDOW,
    )


def _install_antigravity(on_status: Callable[[str], None]) -> tuple[bool, str]:
    on_status("กำลังดาวน์โหลดและติดตั้งตัวเชื่อม Antigravity... กรุณารอสักครู่")
    try:
        proc = _run_hidden(
            [
                "powershell",
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                "irm https://antigravity.google/cli/install.ps1 | iex",
            ],
            timeout=240,
        )
        if proc.returncode != 0:
            log_error(f"Antigravity install failed: {proc.stderr or proc.stdout}")
            return False, "ติดตั้ง Antigravity ไม่สำเร็จ กรุณาตรวจสอบอินเทอร์เน็ตแล้วลองใหม่อีกครั้ง"
        if find_agy_exe():
            return True, "ติดตั้ง Antigravity เรียบร้อยแล้ว"
        return True, "ติดตั้งเสร็จแล้ว หากยังไม่ขึ้นอาจต้องปิดแล้วเปิดโปรแกรมใหม่อีกครั้ง"
    except Exception as exc:
        log_error(f"Antigravity install error: {exc}")
        return False, "เกิดข้อผิดพลาดระหว่างติดตั้ง Antigravity กรุณาลองใหม่อีกครั้ง"


def _install_winget_pkg(pkg_id: str, friendly_name: str, on_status: Callable[[str], None]) -> tuple[bool, str]:
    winget = find_winget_exe()
    if not winget:
        return False, f"ไม่สามารถติดตั้ง {friendly_name} อัตโนมัติได้ เพราะไม่พบตัวติดตั้งของ Windows"
    on_status(f"กำลังติดตั้ง {friendly_name}... (อาจใช้เวลา 1–2 นาที กรุณาอย่าปิดหน้าต่างนี้)")
    try:
        proc = _run_hidden(
            [
                winget,
                "install",
                "-e",
                "--id",
                pkg_id,
                "--accept-source-agreements",
                "--accept-package-agreements",
                "--silent",
            ],
            timeout=360,
        )
        if proc.returncode != 0:
            log_error(f"winget install {pkg_id} failed ({proc.returncode}): {proc.stderr or proc.stdout}")
            return False, f"ติดตั้ง {friendly_name} ไม่สำเร็จ กรุณาตรวจสอบอินเทอร์เน็ตหรือกดยินยอมหน้าต่างสิทธิ์ของ Windows"
        return True, f"ติดตั้ง {friendly_name} เรียบร้อยแล้ว"
    except Exception as exc:
        log_error(f"winget install {pkg_id} error: {exc}")
        return False, f"เกิดข้อผิดพลาดระหว่างติดตั้ง {friendly_name}"


def _open_interactive_powershell(title: str, lines: list[str], command: str) -> None:
    """Open a visible PowerShell window with friendly Thai guidance."""
    banner_cmds = [f"Write-Host '{line}' -ForegroundColor Cyan" for line in lines]
    script = (
        f"$Host.UI.RawUI.WindowTitle = '{title}'; "
        "Clear-Host; "
        + "; ".join(banner_cmds)
        + "; Write-Host ''; "
        + command
        + "; Write-Host ''; "
        + "Write-Host 'เสร็จเรียบร้อยแล้ว กดปุ่ม Enter เพื่อปิดหน้าต่างนี้' -ForegroundColor Green; "
        + "Read-Host | Out-Null"
    )
    creation = 0 if sys.platform != "win32" else subprocess.CREATE_NEW_CONSOLE
    subprocess.Popen(
        ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script],
        creationflags=creation,
    )


def _launch_github_login(gh_exe: str, on_status: Callable[[str], None]) -> None:
    on_status("เปิดหน้าต่างเข้าสู่ระบบ GitHub แล้ว — กรุณาทำตามขั้นตอนในหน้าต่างที่เด้งขึ้นมา")
    safe_exe = gh_exe.replace("'", "''")
    _open_interactive_powershell(
        "เข้าสู่ระบบ GitHub สำหรับ AI Quota Tray",
        [
            "=== เข้าสู่ระบบ GitHub (สำหรับดูโควต้า Copilot) ===",
            "1. กดปุ่ม Enter เพื่อเปิดเบราว์เซอร์ (หรือคัดลอกรหัสที่แสดงไปใส่ในเว็บ)",
            "2. กดยินยอมเชื่อมต่อบัญชี GitHub ของคุณ",
            "3. เสร็จแล้วกลับมาที่หน้าตั้งค่า แล้วกดปุ่ม ตรวจสอบอีกครั้ง",
        ],
        f"& '{safe_exe}' auth login --web",
    )


def _launch_codex_login(codex_exe: str, on_status: Callable[[str], None]) -> None:
    on_status("เปิดหน้าต่างเข้าสู่ระบบ OpenAI / Codex แล้ว — กรุณาเข้าสู่ระบบและลองส่งข้อความ 1 ครั้ง")
    safe_exe = codex_exe.replace("'", "''")
    _open_interactive_powershell(
        "เข้าสู่ระบบ OpenAI / Codex สำหรับ AI Quota Tray",
        [
            "=== เข้าสู่ระบบ OpenAI / Codex ===",
            "1. เลือกเข้าสู่ระบบด้วยบัญชี ChatGPT / OpenAI ของคุณ",
            "2. ลองส่งข้อความสั้นๆ 1 ครั้ง (เช่น hello) เพื่อให้ระบบสร้างข้อมูลโควต้า",
            "3. เสร็จแล้วกลับมาที่หน้าตั้งค่า แล้วกดปุ่ม ตรวจสอบอีกครั้ง",
        ],
        f"& '{safe_exe}'",
    )


def _install_openai(on_status: Callable[[str], None]) -> tuple[bool, str]:
    npm_exe = find_npm_exe()
    if not npm_exe:
        ok, msg = _install_winget_pkg("OpenJS.NodeJS.LTS", "ตัวช่วยพื้นฐาน (Node.js)", on_status)
        if not ok:
            return False, msg
        npm_exe = find_npm_exe()
        if not npm_exe:
            return (
                False,
                "ติดตั้งตัวช่วยพื้นฐานเสร็จแล้ว แต่ต้องปิดแล้วเปิดโปรแกรม AI Quota Tray ใหม่ 1 ครั้งก่อนกดติดตั้ง OpenAI ต่อ",
            )

    on_status("กำลังติดตั้งตัวเชื่อม OpenAI / Codex... กรุณารอสักครู่")
    try:
        proc = _run_hidden([npm_exe, "install", "-g", "@openai/codex"], timeout=300)
        if proc.returncode != 0:
            log_error(f"npm install @openai/codex failed: {proc.stderr or proc.stdout}")
            return False, "ติดตั้งตัวเชื่อม OpenAI ไม่สำเร็จ กรุณาตรวจสอบอินเทอร์เน็ตแล้วลองใหม่อีกครั้ง"
        return True, "ติดตั้งตัวเชื่อม OpenAI เรียบร้อยแล้ว"
    except Exception as exc:
        log_error(f"npm install @openai/codex error: {exc}")
        return False, "เกิดข้อผิดพลาดระหว่างติดตั้งตัวเชื่อม OpenAI"


def run_setup_wizard(
    trigger_refresh: Callable[[], None],
    on_root_ready: Callable[[object], None],
    on_close: Callable[[], None],
) -> None:
    import tkinter as tk
    import tkinter.font as tkfont

    root: Optional[tk.Tk] = None
    try:
        register_bundled_fonts()
        root = tk.Tk()
        on_root_ready(root)
        root.title("ตั้งค่าบริการ AI — AI Quota Tray")
        root.configure(bg=HEX_BG)
        root.resizable(False, False)

        icon_path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "assets", "app.ico")
        if os.path.isfile(icon_path):
            try:
                root.iconbitmap(icon_path)
            except Exception:
                pass

        available_fonts = set(tkfont.families())
        current_font_choice = {"value": get_popup_font_family()}
        font_family = resolve_popup_font(available_fonts, current_font_choice["value"])

        outer = tk.Frame(root, bg=HEX_BG, padx=22, pady=18)
        outer.pack(fill="both", expand=True)

        # Header
        tk.Label(
            outer,
            text="ตั้งค่าบริการ AI แบบง่าย",
            font=(font_family, 16, "bold"),
            fg=HEX_TEXT,
            bg=HEX_BG,
            anchor="w",
        ).pack(fill="x")
        tk.Label(
            outer,
            text="เลือกบริการที่คุณใช้งาน แล้วกดปุ่มสีฟ้าด้านล่าง ระบบจะช่วยติดตั้งและพาเข้าสู่ระบบให้ทีละขั้นตอน",
            font=(font_family, 10),
            fg=HEX_MUTED,
            bg=HEX_BG,
            anchor="w",
            wraplength=500,
            justify="left",
        ).pack(fill="x", pady=(4, 10))

        # Font selector bar (applies to both setup wizard and detail popup)
        font_bar = tk.Frame(outer, bg=HEX_BG)
        font_bar.pack(fill="x", pady=(0, 12))
        tk.Label(
            font_bar,
            text="ฟอนต์ UI:",
            font=(font_family, 9, "bold"),
            fg=HEX_MUTED,
            bg=HEX_BG,
        ).pack(side="left", padx=(0, 8))

        font_btns: dict[str, tk.Button] = {}

        def _apply_font_recursive(widget: tk.Widget, new_family: str) -> None:
            try:
                f_spec = widget.cget("font")
                if f_spec:
                    f_obj = tkfont.Font(font=f_spec)
                    actual = f_obj.actual()
                    size = actual.get("size", 10)
                    # Tk Font.actual() returns pixel size when negative; keep point sign consistent
                    weight = actual.get("weight", "normal")
                    style = ("bold",) if weight == "bold" else ()
                    widget.configure(font=(new_family, size, *style))
            except Exception:
                pass
            for child in widget.winfo_children():
                _apply_font_recursive(child, new_family)

        def _select_font(choice: str) -> None:
            set_popup_font_family(choice)
            current_font_choice["value"] = choice
            resolved = resolve_popup_font(available_fonts, choice)
            for name, btn in font_btns.items():
                is_active = name == choice
                btn.configure(
                    bg=HEX_ACCENT if is_active else HEX_BTN_SECONDARY,
                    fg="#FFFFFF" if is_active else HEX_TEXT,
                )
            _apply_font_recursive(outer, resolved)
            root.update_idletasks()
            w = max(560, root.winfo_reqwidth())
            h = root.winfo_reqheight()
            root.geometry(f"{w}x{h}")

        for choice in POPUP_FONT_CHOICES:
            is_active = choice == current_font_choice["value"]
            short_label = choice.replace(" Sans Thai", "")
            b = tk.Button(
                font_bar,
                text=short_label,
                command=lambda c=choice: _select_font(c),
                font=(resolve_popup_font(available_fonts, choice), 9),
                fg="#FFFFFF" if is_active else HEX_TEXT,
                bg=HEX_ACCENT if is_active else HEX_BTN_SECONDARY,
                activebackground=HEX_ACCENT_HOVER,
                activeforeground="#FFFFFF",
                relief="flat",
                bd=0,
                padx=10,
                pady=3,
                cursor="hand2",
            )
            b.pack(side="left", padx=(0, 6))
            font_btns[choice] = b

        # Checkboxes for batch install
        use_agy = tk.BooleanVar(value=True)
        use_copilot = tk.BooleanVar(value=True)
        use_openai = tk.BooleanVar(value=False)

        cards_frame = tk.Frame(outer, bg=HEX_BG)
        cards_frame.pack(fill="x")

        # Status area
        status_card = tk.Frame(outer, bg="#141821", padx=14, pady=10, highlightthickness=1, highlightbackground=HEX_BORDER)
        status_card.pack(fill="x", pady=(10, 14))

        status_title_var = tk.StringVar(value="สถานะการทำงาน")
        status_msg_var = tk.StringVar(value="พร้อมตรวจสอบ — กดปุ่มติดตั้งหรือเลือกจัดการทีละรายการได้เลย")
        status_color_bar = tk.Label(
            status_card,
            textvariable=status_title_var,
            font=(font_family, 9, "bold"),
            fg=HEX_MUTED,
            bg="#141821",
            anchor="w",
        )
        status_color_bar.pack(fill="x")
        status_label = tk.Label(
            status_card,
            textvariable=status_msg_var,
            font=(font_family, 10),
            fg=HEX_TEXT,
            bg="#141821",
            anchor="w",
            wraplength=490,
            justify="left",
        )
        status_label.pack(fill="x", pady=(2, 0))

        busy = {"running": False}
        action_buttons: list[tk.Button] = []

        def set_status(msg: str, tone: str = "info") -> None:
            color = HEX_TEXT
            title = "กำลังดำเนินการ..."
            if tone == "ok":
                color = HEX_GREEN
                title = "สำเร็จแล้ว"
            elif tone == "warn":
                color = HEX_YELLOW
                title = "ขั้นตอนถัดไป"
            elif tone == "err":
                color = HEX_RED
                title = "พบปัญหา"
            elif tone == "idle":
                color = HEX_TEXT
                title = "สถานะการทำงาน"

            def _apply() -> None:
                if root is None:
                    return
                try:
                    status_title_var.set(title)
                    status_msg_var.set(msg)
                    status_label.configure(fg=color)
                except Exception:
                    pass

            if root is not None:
                try:
                    root.after(0, _apply)
                except Exception:
                    pass

        def set_busy(is_busy: bool) -> None:
            busy["running"] = is_busy

            def _apply() -> None:
                state = "disabled" if is_busy else "normal"
                for btn in action_buttons:
                    try:
                        btn.configure(state=state)
                    except Exception:
                        pass

            if root is not None:
                try:
                    root.after(0, _apply)
                except Exception:
                    pass

        def run_bg(task: Callable[[], None]) -> None:
            if busy["running"]:
                return
            set_busy(True)

            def _wrapper() -> None:
                try:
                    task()
                finally:
                    set_busy(False)
                    if root is not None:
                        try:
                            root.after(0, refresh_cards)
                        except Exception:
                            pass
                    try:
                        trigger_refresh()
                    except Exception:
                        pass

            threading.Thread(target=_wrapper, daemon=True).start()

        def handle_single_agy() -> None:
            def _task() -> None:
                ok, msg = _install_antigravity(lambda s: set_status(s, "info"))
                set_status(msg, "ok" if ok else "err")

            run_bg(_task)

        def handle_single_copilot(status: ServiceStatus) -> None:
            def _task() -> None:
                gh_exe = status.exe_path or find_gh_exe()
                if not gh_exe:
                    ok, msg = _install_winget_pkg("GitHub.cli", "ตัวเชื่อม GitHub", lambda s: set_status(s, "info"))
                    if not ok:
                        set_status(msg, "err")
                        return
                    gh_exe = find_gh_exe()
                    if not gh_exe:
                        set_status(
                            "ติดตั้งตัวเชื่อม GitHub เสร็จแล้ว กรุณาปิดแล้วเปิดโปรแกรม AI Quota Tray ใหม่ 1 ครั้งแล้วกดเข้าสู่ระบบ",
                            "warn",
                        )
                        return
                _launch_github_login(gh_exe, lambda s: set_status(s, "warn"))

            run_bg(_task)

        def handle_single_openai(status: ServiceStatus) -> None:
            def _task() -> None:
                codex_exe = status.exe_path or find_codex_exe()
                if not codex_exe:
                    ok, msg = _install_openai(lambda s: set_status(s, "info"))
                    if not ok:
                        set_status(msg, "err")
                        return
                    codex_exe = find_codex_exe()
                    if not codex_exe:
                        set_status(
                            "ติดตั้งเสร็จแล้ว กรุณาปิดแล้วเปิดโปรแกรมใหม่ 1 ครั้งแล้วกดเปิดหน้าเข้าสู่ระบบ",
                            "warn",
                        )
                        return
                _launch_codex_login(codex_exe, lambda s: set_status(s, "warn"))

            run_bg(_task)

        def handle_run_all() -> None:
            if not (use_agy.get() or use_copilot.get() or use_openai.get()):
                set_status("กรุณาติ๊กเลือกบริการที่คุณต้องการตั้งค่าอย่างน้อย 1 รายการครับ", "warn")
                return

            def _task() -> None:
                notes: list[str] = []
                had_error = False

                if use_agy.get():
                    st = check_antigravity_status()
                    if st.state != "ready":
                        ok, msg = _install_antigravity(lambda s: set_status(s, "info"))
                        notes.append(f"Antigravity: {msg}")
                        if not ok:
                            had_error = True
                    else:
                        notes.append("Antigravity: พร้อมใช้งานอยู่แล้ว")

                if use_copilot.get():
                    st = check_copilot_status()
                    if st.state == "missing":
                        ok, msg = _install_winget_pkg("GitHub.cli", "ตัวเชื่อม GitHub", lambda s: set_status(s, "info"))
                        if not ok:
                            had_error = True
                            notes.append(f"GitHub Copilot: {msg}")
                        else:
                            gh_exe = find_gh_exe()
                            if gh_exe:
                                _launch_github_login(gh_exe, lambda s: set_status(s, "warn"))
                                notes.append("GitHub Copilot: เปิดหน้าต่างเข้าสู่ระบบให้แล้ว")
                            else:
                                notes.append("GitHub Copilot: ติดตั้งแล้ว กรุณาเปิดโปรแกรมใหม่ 1 ครั้งเพื่อเข้าสู่ระบบ")
                    elif st.state == "needs_login" and st.exe_path:
                        _launch_github_login(st.exe_path, lambda s: set_status(s, "warn"))
                        notes.append("GitHub Copilot: เปิดหน้าต่างเข้าสู่ระบบให้แล้ว")
                    else:
                        notes.append("GitHub Copilot: พร้อมใช้งานอยู่แล้ว")

                if use_openai.get():
                    st = check_openai_status()
                    if st.state == "missing":
                        ok, msg = _install_openai(lambda s: set_status(s, "info"))
                        if not ok:
                            had_error = True
                            notes.append(f"OpenAI / Codex: {msg}")
                        else:
                            codex_exe = find_codex_exe()
                            if codex_exe:
                                _launch_codex_login(codex_exe, lambda s: set_status(s, "warn"))
                                notes.append("OpenAI / Codex: เปิดหน้าต่างเข้าสู่ระบบให้แล้ว")
                            else:
                                notes.append("OpenAI / Codex: ติดตั้งแล้ว กรุณาเปิดโปรแกรมใหม่ 1 ครั้งเพื่อเข้าสู่ระบบ")
                    elif st.state == "needs_login" and st.exe_path:
                        _launch_codex_login(st.exe_path, lambda s: set_status(s, "warn"))
                        notes.append("OpenAI / Codex: เปิดหน้าต่างเข้าสู่ระบบให้แล้ว")
                    else:
                        notes.append("OpenAI / Codex: พร้อมใช้งานอยู่แล้ว")

                summary = "\n".join(f"• {n}" for n in notes)
                set_status(summary, "err" if had_error else "ok")

            run_bg(_task)

        def build_card(
            title: str,
            status: ServiceStatus,
            check_var: Optional[tk.BooleanVar],
            btn_text: Optional[str],
            btn_cmd: Optional[Callable[[], None]],
            info_only_note: str = "",
        ) -> None:
            card = tk.Frame(cards_frame, bg=HEX_CARD, padx=14, pady=11)
            card.pack(fill="x", pady=(0, 8))

            top = tk.Frame(card, bg=HEX_CARD)
            top.pack(fill="x")

            if check_var is not None:
                cb = tk.Checkbutton(
                    top,
                    variable=check_var,
                    bg=HEX_CARD,
                    fg=HEX_TEXT,
                    activebackground=HEX_CARD,
                    activeforeground=HEX_TEXT,
                    selectcolor=HEX_BG,
                    highlightthickness=0,
                    bd=0,
                    cursor="hand2",
                )
                cb.pack(side="left", padx=(0, 4))

            tk.Label(
                top,
                text=title,
                font=(font_family, 12, "bold"),
                fg=HEX_TEXT,
                bg=HEX_CARD,
            ).pack(side="left")

            tk.Label(
                top,
                text=f"● {status.label}",
                font=(font_family, 10, "bold"),
                fg=status.color,
                bg=HEX_CARD,
            ).pack(side="right")

            tk.Label(
                card,
                text=status.detail,
                font=(font_family, 9),
                fg=HEX_MUTED,
                bg=HEX_CARD,
                anchor="w",
                wraplength=460,
                justify="left",
            ).pack(fill="x", pady=(4, 0))

            if status.missing_hint:
                tk.Label(
                    card,
                    text=f"สิ่งที่ยังขาด: {status.missing_hint}",
                    font=(font_family, 9),
                    fg=HEX_ORANGE,
                    bg=HEX_CARD,
                    anchor="w",
                    wraplength=460,
                    justify="left",
                ).pack(fill="x", pady=(2, 0))

            if info_only_note:
                tk.Label(
                    card,
                    text=info_only_note,
                    font=(font_family, 9),
                    fg=HEX_MUTED,
                    bg=HEX_CARD,
                    anchor="w",
                    wraplength=460,
                    justify="left",
                ).pack(fill="x", pady=(2, 0))

            if btn_text and btn_cmd:
                btn_row = tk.Frame(card, bg=HEX_CARD)
                btn_row.pack(fill="x", pady=(8, 0))
                b = tk.Button(
                    btn_row,
                    text=btn_text,
                    command=btn_cmd,
                    font=(font_family, 9, "bold"),
                    fg=HEX_TEXT,
                    bg=HEX_BTN_SECONDARY,
                    activebackground="#44444E",
                    activeforeground=HEX_TEXT,
                    relief="flat",
                    bd=0,
                    padx=12,
                    pady=5,
                    cursor="hand2",
                )
                b.pack(side="left")
                action_buttons.append(b)

        def refresh_cards() -> None:
            action_buttons.clear()
            for w in cards_frame.winfo_children():
                w.destroy()

            agy_st = check_antigravity_status()
            cop_st = check_copilot_status()
            oai_st = check_openai_status()

            build_card(
                "Antigravity (ตัวหลัก)",
                agy_st,
                use_agy,
                "ติดตั้งให้อัตโนมัติ" if agy_st.state != "ready" else None,
                handle_single_agy if agy_st.state != "ready" else None,
            )

            cop_btn = None
            cop_cmd = None
            if cop_st.state == "missing":
                cop_btn = "ติดตั้งและเข้าสู่ระบบ"
                cop_cmd = lambda s=cop_st: handle_single_copilot(s)
            elif cop_st.state == "needs_login":
                cop_btn = "เข้าสู่ระบบ GitHub"
                cop_cmd = lambda s=cop_st: handle_single_copilot(s)
            build_card("GitHub Copilot", cop_st, use_copilot, cop_btn, cop_cmd)

            oai_btn = None
            oai_cmd = None
            if oai_st.state == "missing":
                oai_btn = "ติดตั้งและเตรียมใช้งาน"
                oai_cmd = lambda s=oai_st: handle_single_openai(s)
            elif oai_st.state == "needs_login":
                oai_btn = "เปิดหน้าเข้าสู่ระบบ"
                oai_cmd = lambda s=oai_st: handle_single_openai(s)
            build_card("OpenAI / Codex", oai_st, use_openai, oai_btn, oai_cmd)

            build_card(
                "Claude / Claude Code",
                ServiceStatus(
                    state="missing",
                    label="ยังไม่รองรับการดึงตัวเลขอัตโนมัติ",
                    color=HEX_MUTED,
                    detail="รุ่นนี้ยังดึงโควต้าจาก Claude โดยตรงไม่ได้ แต่โควต้า Claude ที่ใช้ผ่าน Antigravity จะแสดงอยู่ในช่อง Antigravity อยู่แล้วครับ",
                ),
                None,
                None,
                None,
            )

            action_buttons.extend([run_all_btn, recheck_btn])

        # Bottom action buttons
        btn_bar = tk.Frame(outer, bg=HEX_BG)
        btn_bar.pack(fill="x")

        run_all_btn = tk.Button(
            btn_bar,
            text="ติดตั้งและตั้งค่าที่เลือกทีเดียว",
            command=handle_run_all,
            font=(font_family, 10, "bold"),
            fg="#FFFFFF",
            bg=HEX_ACCENT,
            activebackground=HEX_ACCENT_HOVER,
            activeforeground="#FFFFFF",
            relief="flat",
            bd=0,
            padx=16,
            pady=8,
            cursor="hand2",
        )
        run_all_btn.pack(side="left")

        recheck_btn = tk.Button(
            btn_bar,
            text="ตรวจสอบอีกครั้ง",
            command=lambda: (
                set_status("กำลังตรวจสอบสถานะล่าสุด...", "info"),
                run_bg(lambda: set_status("ตรวจสอบเสร็จแล้วครับ", "idle")),
            ),
            font=(font_family, 10),
            fg=HEX_TEXT,
            bg=HEX_BTN_SECONDARY,
            activebackground="#44444E",
            activeforeground=HEX_TEXT,
            relief="flat",
            bd=0,
            padx=14,
            pady=8,
            cursor="hand2",
        )
        recheck_btn.pack(side="left", padx=(8, 0))

        close_btn = tk.Button(
            btn_bar,
            text="ปิดหน้าต่าง",
            command=root.destroy,
            font=(font_family, 10),
            fg=HEX_MUTED,
            bg=HEX_BG,
            activebackground=HEX_CARD,
            activeforeground=HEX_TEXT,
            relief="flat",
            bd=0,
            padx=12,
            pady=8,
            cursor="hand2",
        )
        close_btn.pack(side="right")

        refresh_cards()

        # Center on screen
        root.update_idletasks()
        w = max(560, root.winfo_reqwidth())
        h = root.winfo_reqheight()
        sw = root.winfo_screenwidth()
        sh = root.winfo_screenheight()
        root.geometry(f"{w}x{h}+{(sw - w) // 2}+{(sh - h) // 2}")

        root.deiconify()
        root.lift()
        root.focus_force()
        root.mainloop()
    except Exception as exc:
        log_error(f"Setup wizard error: {exc}")
    finally:
        try:
            trigger_refresh()
        except Exception:
            pass
        on_close()
