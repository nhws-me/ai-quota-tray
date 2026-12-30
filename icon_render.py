"""Tray icon meter rendering and tooltip formatting for ai-quota-tray."""

from __future__ import annotations

from typing import Optional

from PIL import Image, ImageDraw

from providers import UsageSnapshot, format_reset_time
from theme import (
    COLOR_CIRCLE_BG,
    COLOR_RING_TRACK,
    COLOR_VALUE_WHITE,
    ICON_SIZE,
    MAX_TOOLTIP_LEN,
    color_for_percent,
    load_font,
)


def render_meter_icon(pct_5h: Optional[int], pct_wk: Optional[int]) -> Image.Image:
    """Render a smooth 64x64 square meter badge (supersampled from 256x256).

    - Dark filled square background (#111827) for maximum digit area & contrast
    - Outer square border representing WK remaining %:
        fills Bottom -> Right -> Top -> Left (25% per side)
        entire active border uses 4-tier color (75-100 green, 50-74 yellow,
        25-49 orange, 0-24 red)
    - Maximized bold white center number representing 5H remaining %
    """
    scale = 4
    size = ICON_SIZE * scale
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)

    bw = 18  # Border thickness at 256x256 (~4.5px at 64x64)

    # Dark filled square background
    draw.rectangle((0, 0, size - 1, size - 1), fill=COLOR_CIRCLE_BG)

    # Unfilled track border (dark gray) on all 4 sides
    draw.rectangle((0, size - bw, size - 1, size - 1), fill=COLOR_RING_TRACK)  # Bottom
    draw.rectangle((size - bw, 0, size - 1, size - 1), fill=COLOR_RING_TRACK)  # Right
    draw.rectangle((0, 0, size - 1, bw - 1), fill=COLOR_RING_TRACK)            # Top
    draw.rectangle((0, 0, bw - 1, size - 1), fill=COLOR_RING_TRACK)            # Left

    # Active WK border filling Bottom -> Right -> Top -> Left
    if pct_wk is not None and pct_wk > 0:
        clamped = max(0, min(100, pct_wk))
        bc = color_for_percent(clamped)

        # 1) Bottom: 0-25% (left -> right)
        f_bot = min(1.0, clamped / 25.0)
        if f_bot > 0:
            x_end = int(round((size - 1) * f_bot))
            draw.rectangle((0, size - bw, x_end, size - 1), fill=bc)

        # 2) Right: 25-50% (bottom -> top)
        if clamped > 25:
            f_right = min(1.0, (clamped - 25) / 25.0)
            y_start = int(round((size - 1) * (1.0 - f_right)))
            draw.rectangle((size - bw, y_start, size - 1, size - 1), fill=bc)

        # 3) Top: 50-75% (right -> left)
        if clamped > 50:
            f_top = min(1.0, (clamped - 50) / 25.0)
            x_start = int(round((size - 1) * (1.0 - f_top)))
            draw.rectangle((x_start, 0, size - 1, bw - 1), fill=bc)

        # 4) Left: 75-100% (top -> bottom)
        if clamped > 75:
            f_left = min(1.0, (clamped - 75) / 25.0)
            y_end = int(round((size - 1) * f_left))
            draw.rectangle((0, 0, bw - 1, y_end), fill=bc)

    # Center bold white 5H value (maximized inside square border)
    text = "--" if pct_5h is None else str(pct_5h)
    max_text_w = size - bw * 2 - 14
    max_text_h = size - bw * 2 - 16
    font_size = 128 if len(text) >= 3 else 188
    font = load_font(font_size)
    bbox = draw.textbbox((0, 0), text, font=font)
    while font_size > 56 and ((bbox[2] - bbox[0]) > max_text_w or (bbox[3] - bbox[1]) > max_text_h):
        font_size -= 4
        font = load_font(font_size)
        bbox = draw.textbbox((0, 0), text, font=font)
    tw = bbox[2] - bbox[0]
    th = bbox[3] - bbox[1]
    x = (size - tw) // 2 - bbox[0]
    y = (size - th) // 2 - bbox[1]
    draw.text((x, y), text, font=font, fill=COLOR_VALUE_WHITE)

    return img.resize((ICON_SIZE, ICON_SIZE), Image.Resampling.LANCZOS)


def truncate_tooltip(text: str) -> str:
    if len(text) <= MAX_TOOLTIP_LEN:
        return text
    return text[: MAX_TOOLTIP_LEN - 1] + "…"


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


def build_combined_tooltip(snap: UsageSnapshot) -> str:
    if snap.agy_error or (snap.agy_5h.pct is None and snap.agy_wk.pct is None):
        return truncate_tooltip("agy: โหลดไม่ได้\nคลิกขวาเพื่อลองรีเฟรช")
    r5 = format_reset_time(snap.agy_5h.reset_time, compact=True)
    rw = format_reset_time(snap.agy_wk.reset_time, compact=True)
    p5 = "--" if snap.agy_5h.pct is None else f"{snap.agy_5h.pct}%"
    pw = "--" if snap.agy_wk.pct is None else f"{snap.agy_wk.pct}%"
    lines = [
        f"5H (ตัวเลข): {p5} (รีเซ็ต {r5})",
        f"WK (กรอบ): {pw} (รีเซ็ต {rw})",
    ]
    summary = _brief_other_summary(snap)
    if summary:
        lines.append(summary)
    if snap.updated_at:
        lines.append(f"อัปเดต {snap.updated_at.strftime('%H:%M')}")
    return truncate_tooltip("\n".join(lines))
