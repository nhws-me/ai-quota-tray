"""Minimal Windows 11 System Tray AI quota monitor.

System Tray (always visible):
  - Two transparent icons for Antigravity (agy): 5H and WK
  - Font: Segoe UI Bold
  - Color: Green (>= 50%), Yellow (>= 20%), Red (< 20%), Gray (unavailable)

Tooltip (<= 127 chars):
  - agy % and reset time + brief summary of Copilot / OpenAI / Claude if available

Popup window (right-click -> "ดูรายละเอียดทั้งหมด"):
  - Minimal frameless dark tkinter card at bottom-right above the Taskbar
  - Shows agy, GitHub Copilot, OpenAI/Codex, and Claude/Claude Code
  - Auto-closes when clicking outside or pressing Esc
"""

from __future__ import annotations

import ctypes
import ctypes.wintypes
import datetime as dt
import json
import os
import pathlib
import shutil
import subprocess
import sys
import threading
import time
from dataclasses import dataclass, field
from typing import Optional

from PIL import Image, ImageDraw, ImageFont
import pystray

REFRESH_INTERVAL_SECONDS = 300  # 5 minutes
SUBPROCESS_TIMEOUT_SECONDS = 30
CREATE_NO_WINDOW = 0x08000000 if sys.platform == "win32" else 0
MAX_TOOLTIP_LEN = 127  # Windows NOTIFYICONDATA.szTip limit

COLOR_GREEN = (34, 197, 94, 255)
COLOR_YELLOW = (250, 204, 21, 255)
COLOR_RED = (239, 68, 68, 255)
COLOR_GRAY = (156, 163, 175, 255)
COLOR_LABEL = (229, 231, 235, 255)
COLOR_STROKE = (0, 0, 0, 180)

HEX_BG = "#1C1C1F"
HEX_CARD = "#26262B"
HEX_BORDER = "#3A3A42"
HEX_TEXT = "#F4F4F5"
HEX_MUTED = "#A1A1AA"
HEX_BAR_BG = "#33333B"
HEX_GREEN = "#22C55E"
HEX_YELLOW = "#FACC15"
HEX_RED = "#EF4444"
HEX_GRAY = "#9CA3AF"

ICON_SIZE = 64
FONT_CANDIDATES = [
    r"C:\Windows\Fonts\segoeuib.ttf",
    r"C:\Windows\Fonts\segoeui.ttf",
    r"C:\Windows\Fonts\arialbd.ttf",
]

LOG_PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)), "agy_tray.log")


def log_error(message: str) -> None:
    try:
        ts = dt.datetime.now().strftime("%Y-%m-%d %H:%M:%S")
        with open(LOG_PATH, "a", encoding="utf-8") as f:
            f.write(f"[{ts}] {message}\n")
    except Exception:
        pass


def find_exe(name: str, extra_paths: list[str] | None = None) -> Optional[str]:
    for path in extra_paths or []:
        if path and os.path.isfile(path):
            return path
    return shutil.which(name)


def find_agy_exe() -> Optional[str]:
    local_app_data = os.environ.get("LOCALAPPDATA", "")
    return find_exe("agy", [os.path.join(local_app_data, "agy", "bin", "agy.exe")])


def find_gh_exe() -> Optional[str]:
    return find_exe("gh", [r"C:\Program Files\GitHub CLI\gh.exe"])


def load_font(size: int) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    for path in FONT_CANDIDATES:
        if os.path.isfile(path):
            try:
                return ImageFont.truetype(path, size)
            except OSError:
                continue
    return ImageFont.load_default()


def color_for_percent(pct: Optional[int]) -> tuple[int, int, int, int]:
    if pct is None:
        return COLOR_GRAY
    if pct >= 50:
        return COLOR_GREEN
    if pct >= 20:
        return COLOR_YELLOW
    return COLOR_RED


def hex_for_percent(pct: Optional[int]) -> str:
    if pct is None:
        return HEX_GRAY
    if pct >= 50:
        return HEX_GREEN
    if pct >= 20:
        return HEX_YELLOW
    return HEX_RED


def render_icon(label: str, pct: Optional[int]) -> Image.Image:
    """Render a transparent 64x64 RGBA icon with a small label and big percentage number."""
    img = Image.new("RGBA", (ICON_SIZE, ICON_SIZE), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    color = color_for_percent(pct)

    # Top label ("5H" or "WK")
    label_font = load_font(18)
    l_bbox = draw.textbbox((0, 0), label, font=label_font, stroke_width=1)
    l_w = l_bbox[2] - l_bbox[0]
    l_x = (ICON_SIZE - l_w) // 2 - l_bbox[0]
    l_y = 2 - l_bbox[1]
    draw.text(
        (l_x, l_y),
        label,
        font=label_font,
        fill=COLOR_LABEL,
        stroke_width=1,
        stroke_fill=COLOR_STROKE,
    )

    # Main value ("94", "100", "--")
    value_text = "--" if pct is None else str(pct)
    if len(value_text) >= 3:
        font_size = 34
    elif len(value_text) == 2:
        font_size = 42
    else:
        font_size = 44

    value_font = load_font(font_size)
    v_bbox = draw.textbbox((0, 0), value_text, font=value_font, stroke_width=2)
    v_w = v_bbox[2] - v_bbox[0]
    v_h = v_bbox[3] - v_bbox[1]
    v_x = (ICON_SIZE - v_w) // 2 - v_bbox[0]
    area_top = 19
    area_height = ICON_SIZE - area_top - 2
    v_y = area_top + (area_height - v_h) // 2 - v_bbox[1]

    draw.text(
        (v_x, v_y),
        value_text,
        font=value_font,
        fill=color,
        stroke_width=2,
        stroke_fill=COLOR_STROKE,
    )
    return img


@dataclass
class QuotaItem:
    label: str
    pct: Optional[int] = None
    detail: str = ""
    reset_time: Optional[str] = None
    status_text: str = "N/A"


@dataclass
class ProviderQuota:
    name: str
    items: list[QuotaItem] = field(default_factory=list)
    note: str = ""
    available: bool = False


@dataclass
class UsageSnapshot:
    agy_5h: QuotaItem = field(default_factory=lambda: QuotaItem(label="Gemini 5H"))
    agy_wk: QuotaItem = field(default_factory=lambda: QuotaItem(label="Gemini WK"))
    agy_other_5h_pct: Optional[int] = None
    agy_other_wk_pct: Optional[int] = None
    providers: list[ProviderQuota] = field(default_factory=list)
    updated_at: Optional[dt.datetime] = None
    agy_error: Optional[str] = None


def format_reset_time(iso_str: Optional[str], compact: bool = False) -> str:
    if not iso_str:
        return "ไม่ระบุ"
    try:
        utc_dt = dt.datetime.fromisoformat(iso_str.replace("Z", "+00:00"))
        local_dt = utc_dt.astimezone()
        now = dt.datetime.now(local_dt.tzinfo)
        delta = local_dt - now
        total_sec = int(delta.total_seconds())
        time_str = local_dt.strftime("%d/%m %H:%M") if local_dt.date() != now.date() else local_dt.strftime("%H:%M")
        if compact:
            return time_str
        if total_sec <= 0:
            return f"{time_str} (กำลังรีเซ็ต)"
        days, rem = divmod(total_sec, 86400)
        hours, rem = divmod(rem, 3600)
        minutes = rem // 60
        if days > 0:
            return f"{time_str} (อีก {days}d {hours}h)"
        if hours > 0:
            return f"{time_str} (อีก {hours}h {minutes}m)"
        return f"{time_str} (อีก {minutes}m)"
    except ValueError:
        return iso_str


def truncate_tooltip(text: str) -> str:
    if len(text) <= MAX_TOOLTIP_LEN:
        return text
    return text[: MAX_TOOLTIP_LEN - 1] + "…"


def run_json_cmd(cmd: list[str]) -> dict:
    proc = subprocess.run(
        cmd,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=SUBPROCESS_TIMEOUT_SECONDS,
        creationflags=CREATE_NO_WINDOW,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"exit {proc.returncode}: {proc.stderr.strip() or proc.stdout.strip()}")
    raw = proc.stdout.strip()
    if not raw:
        raise RuntimeError("empty output")
    return json.loads(raw)


def fetch_agy_provider() -> tuple[ProviderQuota, QuotaItem, QuotaItem, Optional[int], Optional[int], Optional[str]]:
    agy_exe = find_agy_exe()
    if not agy_exe:
        msg = "ไม่พบ agy CLI"
        return (
            ProviderQuota(name="Antigravity (agy)", items=[], note=msg, available=False),
            QuotaItem(label="Gemini 5H"),
            QuotaItem(label="Gemini WK"),
            None,
            None,
            msg,
        )

    errors: list[str] = []
    payload: Optional[dict] = None
    for args in (["usage", "--json"], ["-p", "/usage", "--output-format", "json"]):
        try:
            payload = run_json_cmd([agy_exe, *args])
            break
        except Exception as exc:
            errors.append(f"{' '.join(args)} -> {exc}")

    if payload is None:
        err_msg = " | ".join(errors)
        log_error(f"Failed to fetch agy usage: {err_msg}")
        return (
            ProviderQuota(name="Antigravity (agy)", items=[], note="โหลดข้อมูลไม่ได้", available=False),
            QuotaItem(label="Gemini 5H"),
            QuotaItem(label="Gemini WK"),
            None,
            None,
            err_msg,
        )

    groups = payload.get("command", {}).get("data", {}).get("groups", [])
    agy_5h = QuotaItem(label="Gemini 5H")
    agy_wk = QuotaItem(label="Gemini WK")
    other_5h: Optional[int] = None
    other_wk: Optional[int] = None
    other_5h_reset: Optional[str] = None
    other_wk_reset: Optional[str] = None

    for group in groups:
        gname = str(group.get("name", ""))
        is_gemini = "gemini" in gname.lower()
        for bucket in group.get("buckets", []):
            window = str(bucket.get("window", "")).lower()
            bid = str(bucket.get("id", "")).lower()
            frac = bucket.get("remaining_fraction")
            pct: Optional[int] = None
            if isinstance(frac, (int, float)):
                pct = max(0, min(100, round(frac * 100)))
            reset_time = bucket.get("reset_time")

            if is_gemini:
                if window == "5h" or bid.endswith("-5h"):
                    agy_5h = QuotaItem(label="Gemini 5H", pct=pct, reset_time=reset_time)
                elif window == "weekly" or bid.endswith("-weekly"):
                    agy_wk = QuotaItem(label="Gemini WK", pct=pct, reset_time=reset_time)
            else:
                if window == "5h" or bid.endswith("-5h"):
                    other_5h = pct
                    other_5h_reset = reset_time
                elif window == "weekly" or bid.endswith("-weekly"):
                    other_wk = pct
                    other_wk_reset = reset_time

    items: list[QuotaItem] = [agy_5h, agy_wk]
    if other_5h is not None or other_wk is not None:
        if other_5h is not None:
            items.append(QuotaItem(label="Claude/GPT 5H", pct=other_5h, reset_time=other_5h_reset))
        if other_wk is not None:
            items.append(QuotaItem(label="Claude/GPT WK", pct=other_wk, reset_time=other_wk_reset))

    provider = ProviderQuota(name="Antigravity (agy)", items=items, available=True)
    return provider, agy_5h, agy_wk, other_5h, other_wk, None


def fetch_copilot_provider() -> ProviderQuota:
    gh_exe = find_gh_exe()
    if not gh_exe:
        return ProviderQuota(name="GitHub Copilot", note="ไม่พบ gh CLI", available=False)
    try:
        data = run_json_cmd([gh_exe, "api", "/copilot_internal/user"])
    except Exception as exc:
        log_error(f"Copilot quota unavailable: {exc}")
        return ProviderQuota(name="GitHub Copilot", note="ไม่ได้ล็อกอิน / โหลดไม่ได้", available=False)

    snapshots = data.get("quota_snapshots", {}) or {}
    reset_date = data.get("quota_reset_date_utc") or data.get("quota_reset_date")
    items: list[QuotaItem] = []

    for key, label in (
        ("chat", "Chat"),
        ("completions", "Completions"),
        ("premium_interactions", "Premium"),
    ):
        snap = snapshots.get(key)
        if not isinstance(snap, dict):
            continue
        if snap.get("unlimited"):
            items.append(QuotaItem(label=label, pct=100, status_text="ไม่จำกัด", reset_time=reset_date))
            continue
        if not snap.get("has_quota", False):
            continue
        pct_raw = snap.get("percent_remaining")
        pct = max(0, min(100, round(float(pct_raw)))) if isinstance(pct_raw, (int, float)) else None
        rem = snap.get("remaining")
        ent = snap.get("entitlement")
        detail = f"{rem}/{ent}" if rem is not None and ent else ""
        items.append(QuotaItem(label=label, pct=pct, detail=detail, reset_time=reset_date))

    if not items:
        return ProviderQuota(name="GitHub Copilot", note="ไม่มีข้อมูลโควต้า", available=False)

    return ProviderQuota(name="GitHub Copilot", items=items, available=True)


def fetch_openai_provider() -> ProviderQuota:
    codex_dir = pathlib.Path.home() / ".codex"
    auth_file = codex_dir / "auth.json"
    sessions_dir = codex_dir / "sessions"

    if not codex_dir.exists() and not os.environ.get("OPENAI_API_KEY"):
        return ProviderQuota(name="OpenAI / Codex", note="N/A (ไม่ได้ติดตั้ง/ล็อกอิน)", available=False)

    # Read latest local Codex session rate_limits if present (never reads/prints secrets)
    if sessions_dir.exists():
        try:
            files = sorted(sessions_dir.rglob("*.jsonl"), key=lambda p: p.stat().st_mtime, reverse=True)
            for fpath in files[:5]:
                for line in reversed(fpath.read_text("utf-8", errors="ignore").splitlines()):
                    if "rate_limits" not in line:
                        continue
                    obj = json.loads(line)
                    rl = (obj.get("payload") or {}).get("rate_limits") or obj.get("rate_limits")
                    if not isinstance(rl, dict):
                        continue
                    items: list[QuotaItem] = []
                    for key, label in (("primary", "5H Limit"), ("secondary", "Weekly")):
                        window = rl.get(key)
                        if not isinstance(window, dict):
                            continue
                        used = window.get("used_percent")
                        if isinstance(used, (int, float)):
                            pct = max(0, min(100, round(100 - float(used))))
                            reset_ts = window.get("resets_at")
                            reset_iso = (
                                dt.datetime.fromtimestamp(reset_ts, tz=dt.timezone.utc).isoformat()
                                if isinstance(reset_ts, (int, float))
                                else None
                            )
                            items.append(QuotaItem(label=label, pct=pct, reset_time=reset_iso))
                    if items:
                        return ProviderQuota(name="OpenAI / Codex", items=items, available=True)
        except Exception as exc:
            log_error(f"OpenAI/Codex local session parse error: {exc}")

    if auth_file.exists():
        return ProviderQuota(name="OpenAI / Codex", note="N/A (ล็อกอินแล้ว ไม่มีข้อมูลโควต้า)", available=False)
    return ProviderQuota(name="OpenAI / Codex", note="N/A (ไม่มีข้อมูลโควต้า)", available=False)


def fetch_claude_provider() -> ProviderQuota:
    claude_dir = pathlib.Path.home() / ".claude"
    claude_exe = find_exe("claude")
    if not claude_dir.exists() and not claude_exe and not os.environ.get("ANTHROPIC_API_KEY"):
        return ProviderQuota(name="Claude / Claude Code", note="N/A (ไม่ได้ติดตั้ง/ล็อกอิน)", available=False)
    return ProviderQuota(name="Claude / Claude Code", note="N/A (ไม่มีข้อมูลโควต้า)", available=False)


def fetch_all_usage() -> UsageSnapshot:
    agy_prov, agy_5h, agy_wk, other_5h, other_wk, agy_err = fetch_agy_provider()
    copilot_prov = fetch_copilot_provider()
    openai_prov = fetch_openai_provider()
    claude_prov = fetch_claude_provider()

    return UsageSnapshot(
        agy_5h=agy_5h,
        agy_wk=agy_wk,
        agy_other_5h_pct=other_5h,
        agy_other_wk_pct=other_wk,
        providers=[agy_prov, copilot_prov, openai_prov, claude_prov],
        updated_at=dt.datetime.now(),
        agy_error=agy_err,
    )


def _brief_other_summary(snap: UsageSnapshot) -> str:
    parts: list[str] = []
    for prov in snap.providers:
        if prov.name == "GitHub Copilot" and prov.available:
            c_parts = []
            for item in prov.items:
                if item.pct is None:
                    continue
                short = "Chat" if item.label == "Chat" else ("Comp" if item.label == "Completions" else "Prem")
                c_parts.append(f"{short} {item.pct}%")
            if c_parts:
                parts.append("Copilot: " + " ".join(c_parts[:2]))
        elif prov.name == "OpenAI / Codex" and prov.available and prov.items:
            p0 = prov.items[0]
            if p0.pct is not None:
                parts.append(f"OAI: {p0.pct}%")
        elif prov.name == "Claude / Claude Code" and prov.available and prov.items:
            p0 = prov.items[0]
            if p0.pct is not None:
                parts.append(f"Claude: {p0.pct}%")
    return "\n".join(parts)


def build_tooltip(label: str, bucket: QuotaItem, snap: UsageSnapshot) -> str:
    if snap.agy_error or bucket.pct is None:
        return truncate_tooltip(f"agy {label}: โหลดไม่ได้\nคลิกขวาเพื่อลองรีเฟรช")
    lines = [f"agy {label}: {bucket.pct}% (รีเซ็ต {format_reset_time(bucket.reset_time, compact=True)})"]
    summary = _brief_other_summary(snap)
    if summary:
        lines.append(summary)
    if snap.updated_at:
        lines.append(f"อัปเดต {snap.updated_at.strftime('%H:%M')}")
    return truncate_tooltip("\n".join(lines))


def get_work_area() -> tuple[int, int, int, int]:
    """Return (left, top, right, bottom) of the primary monitor work area (excluding Taskbar)."""
    if sys.platform == "win32":
        try:
            rect = ctypes.wintypes.RECT()
            SPI_GETWORKAREA = 48
            if ctypes.windll.user32.SystemParametersInfoW(SPI_GETWORKAREA, 0, ctypes.byref(rect), 0):
                return rect.left, rect.top, rect.right, rect.bottom
        except Exception:
            pass
    return 0, 0, 1920, 1032


class AgyTrayApp:
    def __init__(self) -> None:
        self._stop_event = threading.Event()
        self._refresh_event = threading.Event()
        self._refresh_lock = threading.Lock()
        self._state_lock = threading.Lock()
        self._snapshot: UsageSnapshot = UsageSnapshot()
        self._popup_lock = threading.Lock()
        self._popup_open = False
        self._popup_root = None

        menu = pystray.Menu(
            pystray.MenuItem("ดูรายละเอียดทั้งหมด", self._on_show_details, default=True),
            pystray.MenuItem("รีเฟรชทันที", self._on_refresh),
            pystray.Menu.SEPARATOR,
            pystray.MenuItem("ออกจากโปรแกรม", self._on_quit),
        )

        self.icon_5h = pystray.Icon(
            "agy_quota_5h",
            render_icon("5H", None),
            "agy 5H: กำลังโหลด...",
            menu,
        )
        self.icon_wk = pystray.Icon(
            "agy_quota_wk",
            render_icon("WK", None),
            "agy WK: กำลังโหลด...",
            menu,
        )

    def _on_refresh(self, icon=None, item=None) -> None:
        self._refresh_event.set()

    def _on_show_details(self, icon=None, item=None) -> None:
        with self._popup_lock:
            if self._popup_open and self._popup_root is not None:
                try:
                    self._popup_root.after(0, self._popup_root.lift)
                    self._popup_root.after(0, self._popup_root.focus_force)
                except Exception:
                    pass
                return
            self._popup_open = True

        threading.Thread(target=self._run_popup, name="agy-popup", daemon=True).start()

    def _run_popup(self) -> None:
        import tkinter as tk

        root: Optional[tk.Tk] = None
        try:
            root = tk.Tk()
            self._popup_root = root
            root.overrideredirect(True)
            root.attributes("-topmost", True)
            root.configure(bg=HEX_BORDER)

            outer = tk.Frame(root, bg=HEX_BG, padx=14, pady=12)
            outer.pack(fill="both", expand=True, padx=1, pady=1)

            # Header
            header = tk.Frame(outer, bg=HEX_BG)
            header.pack(fill="x", pady=(0, 8))

            tk.Label(
                header,
                text="โควต้า AI",
                font=("Segoe UI", 11, "bold"),
                fg=HEX_TEXT,
                bg=HEX_BG,
            ).pack(side="left")

            close_btn = tk.Label(
                header,
                text="✕",
                font=("Segoe UI", 10),
                fg=HEX_MUTED,
                bg=HEX_BG,
                cursor="hand2",
                padx=4,
            )
            close_btn.pack(side="right")
            close_btn.bind("<Button-1>", lambda e: root.destroy())

            refresh_btn = tk.Label(
                header,
                text="↻ รีเฟรช",
                font=("Segoe UI", 8),
                fg=HEX_MUTED,
                bg=HEX_CARD,
                cursor="hand2",
                padx=8,
                pady=2,
            )
            refresh_btn.pack(side="right", padx=(0, 6))

            body = tk.Frame(outer, bg=HEX_BG)
            body.pack(fill="both", expand=True)

            footer_var = tk.StringVar(value="")
            tk.Label(
                outer,
                textvariable=footer_var,
                font=("Segoe UI", 8),
                fg=HEX_MUTED,
                bg=HEX_BG,
                anchor="w",
            ).pack(fill="x", pady=(8, 0))

            def render_body() -> None:
                for child in body.winfo_children():
                    child.destroy()

                with self._state_lock:
                    snap = self._snapshot

                if not snap.providers:
                    tk.Label(
                        body,
                        text="กำลังโหลดข้อมูล...",
                        font=("Segoe UI", 9),
                        fg=HEX_MUTED,
                        bg=HEX_BG,
                    ).pack(anchor="w", pady=8)
                else:
                    for prov in snap.providers:
                        card = tk.Frame(body, bg=HEX_CARD, padx=10, pady=7)
                        card.pack(fill="x", pady=(0, 6))

                        tk.Label(
                            card,
                            text=prov.name,
                            font=("Segoe UI", 9, "bold"),
                            fg=HEX_TEXT,
                            bg=HEX_CARD,
                            anchor="w",
                        ).pack(fill="x", pady=(0, 3 if prov.items else 0))

                        if not prov.available or not prov.items:
                            tk.Label(
                                card,
                                text=prov.note or "N/A",
                                font=("Segoe UI", 8),
                                fg=HEX_MUTED,
                                bg=HEX_CARD,
                                anchor="w",
                            ).pack(fill="x")
                            continue

                        for item in prov.items:
                            row = tk.Frame(card, bg=HEX_CARD)
                            row.pack(fill="x", pady=(2, 0))

                            top_row = tk.Frame(row, bg=HEX_CARD)
                            top_row.pack(fill="x")

                            left_txt = item.label
                            if item.detail:
                                left_txt += f"  ({item.detail})"
                            tk.Label(
                                top_row,
                                text=left_txt,
                                font=("Segoe UI", 8),
                                fg=HEX_TEXT,
                                bg=HEX_CARD,
                                anchor="w",
                            ).pack(side="left")

                            val_txt = item.status_text if item.pct is None else f"{item.pct}%"
                            val_color = hex_for_percent(item.pct)
                            tk.Label(
                                top_row,
                                text=val_txt,
                                font=("Segoe UI", 8, "bold"),
                                fg=val_color,
                                bg=HEX_CARD,
                                anchor="e",
                            ).pack(side="right")

                            # Progress bar
                            if item.pct is not None:
                                bar = tk.Canvas(row, height=4, bg=HEX_BAR_BG, highlightthickness=0, bd=0)
                                bar.pack(fill="x", pady=(2, 1))
                                pct_val = item.pct
                                bar.bind(
                                    "<Configure>",
                                    lambda e, c=bar, p=pct_val, col=val_color: (
                                        c.delete("all"),
                                        c.create_rectangle(0, 0, max(2, int(e.width * p / 100)), e.height, fill=col, width=0),
                                    ),
                                )

                            if item.reset_time:
                                tk.Label(
                                    row,
                                    text=f"รีเซ็ต: {format_reset_time(item.reset_time)}",
                                    font=("Segoe UI", 7),
                                    fg=HEX_MUTED,
                                    bg=HEX_CARD,
                                    anchor="w",
                                ).pack(fill="x")

                if snap.updated_at:
                    footer_var.set(f"อัปเดตล่าสุด {snap.updated_at.strftime('%H:%M:%S')} · คลิกข้างนอกหรือ Esc เพื่อปิด")
                else:
                    footer_var.set("คลิกข้างนอกหรือ Esc เพื่อปิด")

                root.update_idletasks()
                width = 330
                height = root.winfo_reqheight()
                _, _, right, bottom = get_work_area()
                x = right - width - 12
                y = bottom - height - 12
                root.geometry(f"{width}x{height}+{x}+{y}")

            def on_manual_refresh(event=None) -> None:
                footer_var.set("กำลังรีเฟรช...")
                self._refresh_event.set()
                def _poll(tries: int = 0) -> None:
                    if tries > 20 or root is None:
                        return
                    try:
                        if not self._refresh_lock.locked():
                            render_body()
                            return
                        root.after(250, lambda: _poll(tries + 1))
                    except Exception:
                        pass
                root.after(300, _poll)

            refresh_btn.bind("<Button-1>", on_manual_refresh)

            def check_focus_out(event=None) -> None:
                def _close_if_unfocused() -> None:
                    try:
                        if root is not None and root.focus_get() is None:
                            root.destroy()
                    except Exception:
                        pass
                if root is not None:
                    root.after(120, _close_if_unfocused)

            root.bind("<Escape>", lambda e: root.destroy())
            root.bind("<FocusOut>", check_focus_out)

            render_body()
            root.deiconify()
            root.lift()
            root.focus_force()
            root.mainloop()
        except Exception as exc:
            log_error(f"Popup error: {exc}")
        finally:
            self._popup_root = None
            with self._popup_lock:
                self._popup_open = False

    def _on_quit(self, icon=None, item=None) -> None:
        self._stop_event.set()
        self._refresh_event.set()
        if self._popup_root is not None:
            try:
                self._popup_root.after(0, self._popup_root.destroy)
            except Exception:
                pass
        for tray_icon in (self.icon_5h, self.icon_wk):
            try:
                tray_icon.stop()
            except Exception as exc:
                log_error(f"Error stopping icon {tray_icon.name}: {exc}")

    def _apply_snapshot(self, snap: UsageSnapshot) -> None:
        with self._state_lock:
            self._snapshot = snap

        try:
            self.icon_5h.icon = render_icon("5H", snap.agy_5h.pct)
            self.icon_5h.title = build_tooltip("5H", snap.agy_5h, snap)
        except Exception as exc:
            log_error(f"Error updating 5H icon: {exc}")

        try:
            self.icon_wk.icon = render_icon("WK", snap.agy_wk.pct)
            self.icon_wk.title = build_tooltip("WK", snap.agy_wk, snap)
        except Exception as exc:
            log_error(f"Error updating WK icon: {exc}")

    def _refresh_once(self) -> None:
        if not self._refresh_lock.acquire(blocking=False):
            return
        try:
            snap = fetch_all_usage()
            if not self._stop_event.is_set():
                self._apply_snapshot(snap)
        finally:
            self._refresh_lock.release()

    def _worker_loop(self) -> None:
        time.sleep(0.3)
        while not self._stop_event.is_set():
            self._refresh_once()
            self._refresh_event.wait(timeout=REFRESH_INTERVAL_SECONDS)
            self._refresh_event.clear()

    def run(self) -> None:
        worker = threading.Thread(target=self._worker_loop, name="agy-refresh", daemon=True)
        worker.start()

        wk_thread = threading.Thread(target=self.icon_wk.run, name="agy-icon-wk", daemon=True)
        wk_thread.start()

        self.icon_5h.run()
        self._stop_event.set()
        self._refresh_event.set()
        wk_thread.join(timeout=2.0)


def main() -> None:
    app = AgyTrayApp()
    app.run()


if __name__ == "__main__":
    main()
