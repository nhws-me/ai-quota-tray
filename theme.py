"""Design tokens, font registration, color helpers, and logging for ai-quota-tray."""

from __future__ import annotations

import ctypes
import datetime as dt
import json
import os
import sys
from typing import Optional

from PIL import ImageFont

REFRESH_INTERVAL_SECONDS = 300  # 5 minutes
SUBPROCESS_TIMEOUT_SECONDS = 30
CREATE_NO_WINDOW = 0x08000000 if sys.platform == "win32" else 0
MAX_TOOLTIP_LEN = 127  # Windows NOTIFYICONDATA.szTip limit

# Tray icon RGBA palette
COLOR_GREEN = (74, 222, 128, 255)   # #4ADE80 (75-100%)
COLOR_YELLOW = (250, 204, 21, 255)  # #FACC15 (50-74%)
COLOR_ORANGE = (251, 146, 60, 255)  # #FB923C (25-49%)
COLOR_RED = (248, 113, 113, 255)    # #F87171 (0-24%)
COLOR_GRAY = (156, 163, 175, 255)   # #9CA3AF (unavailable)
COLOR_VALUE_WHITE = (255, 255, 255, 255)
COLOR_CIRCLE_BG = (17, 24, 39, 255)     # #111827
COLOR_RING_TRACK = (55, 65, 81, 255)    # #374151

# Popup UI palette
POPUP_FONT_FAMILY = "IBM Plex Sans Thai"
POPUP_FONT_FALLBACK = "Segoe UI"
POPUP_FONT_CHOICES = (
    "IBM Plex Sans Thai",
    "Leelawadee UI",
    "Tahoma",
    "Segoe UI",
)

HEX_BG = "#1C1C1F"
HEX_CARD = "#26262B"
HEX_BORDER = "#3A3A42"
HEX_TEXT = "#F4F4F5"
HEX_MUTED = "#A1A1AA"
HEX_BAR_BG = "#33333B"
HEX_GREEN = "#22C55E"
HEX_YELLOW = "#FACC15"
HEX_ORANGE = "#FB923C"
HEX_RED = "#EF4444"
HEX_GRAY = "#9CA3AF"

ICON_SIZE = 64
FONT_CANDIDATES = [
    r"C:\Windows\Fonts\segoeuib.ttf",
    r"C:\Windows\Fonts\segoeui.ttf",
    r"C:\Windows\Fonts\arialbd.ttf",
]

BASE_DIR = os.path.dirname(os.path.abspath(__file__))
FONTS_DIR = os.path.join(BASE_DIR, "fonts")
BUNDLED_FONT_FILES = [
    os.path.join(FONTS_DIR, "IBMPlexSansThai-Regular.ttf"),
    os.path.join(FONTS_DIR, "IBMPlexSansThai-Bold.ttf"),
]
LOG_PATH = os.path.join(BASE_DIR, "agy_tray.log")
SETTINGS_PATH = os.path.join(BASE_DIR, "settings.json")
MAX_LOG_BYTES = 256 * 1024  # 256 KB

_fonts_registered = False


def load_settings() -> dict:
    try:
        if os.path.isfile(SETTINGS_PATH):
            with open(SETTINGS_PATH, "r", encoding="utf-8") as f:
                data = json.load(f)
                if isinstance(data, dict):
                    return data
    except Exception as exc:
        log_error(f"Failed to load settings: {exc}")
    return {}


def save_settings(updates: dict) -> None:
    try:
        data = load_settings()
        data.update(updates)
        with open(SETTINGS_PATH, "w", encoding="utf-8") as f:
            json.dump(data, f, ensure_ascii=False, indent=2)
    except Exception as exc:
        log_error(f"Failed to save settings: {exc}")


def get_popup_font_family() -> str:
    chosen = load_settings().get("font_family")
    if isinstance(chosen, str) and chosen in POPUP_FONT_CHOICES:
        return chosen
    return POPUP_FONT_FAMILY


def set_popup_font_family(font_name: str) -> None:
    if font_name in POPUP_FONT_CHOICES:
        save_settings({"font_family": font_name})


def resolve_popup_font(available_fonts: set[str], preferred: Optional[str] = None) -> str:
    target = preferred if preferred in POPUP_FONT_CHOICES else get_popup_font_family()
    if target in available_fonts:
        return target
    if POPUP_FONT_FALLBACK in available_fonts:
        return POPUP_FONT_FALLBACK
    return target


def _trim_log_if_needed(incoming_bytes: int = 0) -> None:
    """Keep only the most recent portion of agy_tray.log when exceeding MAX_LOG_BYTES."""
    if not os.path.isfile(LOG_PATH):
        return
    if os.path.getsize(LOG_PATH) + incoming_bytes <= MAX_LOG_BYTES:
        return
    keep_bytes = max(1, (MAX_LOG_BYTES // 2) - incoming_bytes)
    with open(LOG_PATH, "rb") as f:
        data = f.read()
    tail = data[-keep_bytes:]
    newline_idx = tail.find(b"\n")
    if newline_idx != -1 and newline_idx + 1 < len(tail):
        tail = tail[newline_idx + 1 :]
    with open(LOG_PATH, "wb") as f:
        f.write(tail)


def log_error(message: str) -> None:
    try:
        ts = dt.datetime.now().strftime("%Y-%m-%d %H:%M:%S")
        line = f"[{ts}] {message}\n"
        _trim_log_if_needed(len(line.encode("utf-8")))
        with open(LOG_PATH, "a", encoding="utf-8") as f:
            f.write(line)
    except Exception:
        pass


def register_bundled_fonts() -> None:
    """Register bundled TTF fonts privately for this process on Windows (FR_PRIVATE)."""
    global _fonts_registered
    if _fonts_registered or sys.platform != "win32":
        return
    _fonts_registered = True
    try:
        fr_private = 0x10
        gdi = ctypes.windll.gdi32
        for path in BUNDLED_FONT_FILES:
            if os.path.isfile(path):
                gdi.AddFontResourceExW(path, fr_private, 0)
    except Exception as exc:
        log_error(f"Failed to register bundled fonts: {exc}")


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
    if pct >= 75:
        return COLOR_GREEN
    if pct >= 50:
        return COLOR_YELLOW
    if pct >= 25:
        return COLOR_ORANGE
    return COLOR_RED


def hex_for_percent(pct: Optional[int]) -> str:
    if pct is None:
        return HEX_GRAY
    if pct >= 75:
        return HEX_GREEN
    if pct >= 50:
        return HEX_YELLOW
    if pct >= 25:
        return HEX_ORANGE
    return HEX_RED
