"""Frameless dark tabbed tkinter popup window for ai-quota-tray."""

from __future__ import annotations

import ctypes
import ctypes.wintypes
import datetime as dt
import sys
from typing import Callable, Optional

from PIL import Image, ImageDraw, ImageTk

from providers import ProviderQuota, UsageSnapshot
from theme import (
    HEX_BG,
    HEX_BORDER,
    HEX_CARD,
    HEX_MUTED,
    HEX_TEXT,
    get_last_popup_tab,
    hex_for_percent,
    log_error,
    register_bundled_fonts,
    resolve_popup_font,
    set_last_popup_tab,
)

POPUP_WIDTH = 400
HEX_TRACK_BG = "#2D2D35"
HEX_TRACK_STRIPE = "#3B3B45"
HEX_TAB_ACTIVE = "#32323A"
HEX_DIVIDER = "#2E2E36"

TAB_DEFS = (
    ("agy", "agy", "antigravity"),
    ("copilot", "Copilot", "copilot"),
    ("openai", "OpenAI", "openai"),
    ("claude", "Claude", "claude"),
)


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


def _format_reset_thai(iso_str: Optional[str]) -> str:
    if not iso_str:
        return ""
    try:
        utc_dt = dt.datetime.fromisoformat(iso_str.replace("Z", "+00:00"))
        local_dt = utc_dt.astimezone()
        now = dt.datetime.now(local_dt.tzinfo)
        total_sec = int((local_dt - now).total_seconds())
        thai_days = ("จ.", "อ.", "พ.", "พฤ.", "ศ.", "ส.", "อา.")
        if local_dt.date() != now.date():
            day_label = thai_days[local_dt.weekday()]
            clock = f"{day_label} {local_dt.strftime('%H:%M')}"
        else:
            clock = local_dt.strftime("%H:%M")
        if total_sec <= 0:
            return f"กำลังรีเซ็ต ({clock})"
        days, rem = divmod(total_sec, 86400)
        hours, rem = divmod(rem, 3600)
        minutes = rem // 60
        if days > 0:
            dur = f"{days}d {hours}h" if hours > 0 else f"{days}d"
        elif hours > 0:
            dur = f"{hours}h {minutes}m" if minutes > 0 else f"{hours}h"
        else:
            dur = f"{minutes}m"
        return f"รีเซ็ตอีก {dur} ({clock})"
    except ValueError:
        return f"รีเซ็ต: {iso_str}"


def _hex_to_rgba(hex_color: str, alpha: int = 255) -> tuple[int, int, int, int]:
    h = hex_color.lstrip("#")
    return int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), alpha


def _render_striped_bar_image(
    width: int,
    height: int,
    pct: int,
    fill_hex: str,
    bg_hex: str = HEX_BG,
) -> Image.Image:
    """Render an anti-aliased rounded progress bar with diagonal striped track (2x supersampled)."""
    scale = 2
    w = max(20, width) * scale
    h = max(8, height) * scale
    r = max(4, int(5 * scale))

    # Base rounded track mask
    mask = Image.new("L", (w, h), 0)
    mask_draw = ImageDraw.Draw(mask)
    mask_draw.rounded_rectangle((0, 0, w - 1, h - 1), radius=r, fill=255)

    # Track with subtle diagonal stripes
    track = Image.new("RGBA", (w, h), _hex_to_rgba(HEX_TRACK_BG))
    track_draw = ImageDraw.Draw(track)
    stripe_color = _hex_to_rgba(HEX_TRACK_STRIPE)
    stripe_gap = 12 * scale
    stripe_w = 5 * scale
    for x in range(-h, w + h, stripe_gap):
        poly = [
            (x, h),
            (x + stripe_w, h),
            (x + stripe_w + h, 0),
            (x + h, 0),
        ]
        track_draw.polygon(poly, fill=stripe_color)

    # Composite track through rounded mask onto background
    canvas = Image.new("RGBA", (w, h), _hex_to_rgba(bg_hex))
    canvas.paste(track, (0, 0), mask)

    # Filled portion with rounded corners
    clamped = max(0, min(100, pct))
    if clamped > 0:
        fill_w = max(r * 2, int(w * clamped / 100))
        fill_w = min(w, fill_w)
        fill_layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        fill_draw = ImageDraw.Draw(fill_layer)
        fill_draw.rounded_rectangle(
            (0, 0, fill_w - 1, h - 1),
            radius=r,
            fill=_hex_to_rgba(fill_hex),
        )
        canvas = Image.alpha_composite(canvas, Image.composite(fill_layer, Image.new("RGBA", (w, h), (0, 0, 0, 0)), mask))

    return canvas.resize((max(20, width), max(8, height)), Image.Resampling.LANCZOS)


def _find_provider(snap: UsageSnapshot, match_token: str) -> Optional[ProviderQuota]:
    token = match_token.lower()
    for prov in snap.providers:
        if token in prov.name.lower():
            return prov
    return None


def run_popup(
    get_snapshot: Callable[[], UsageSnapshot],
    trigger_refresh: Callable[[], None],
    is_refreshing: Callable[[], bool],
    on_root_ready: Callable[[object], None],
    on_close: Callable[[], None],
    on_open_setup: Optional[Callable[[], None]] = None,
) -> None:
    import tkinter as tk
    import tkinter.font as tkfont

    root: Optional[tk.Tk] = None
    bar_images: list[ImageTk.PhotoImage] = []

    try:
        register_bundled_fonts()
        root = tk.Tk()
        on_root_ready(root)
        root.overrideredirect(True)
        root.attributes("-topmost", True)
        root.configure(bg=HEX_BORDER)

        available_fonts = set(tkfont.families())
        popup_font = resolve_popup_font(available_fonts)

        outer = tk.Frame(root, bg=HEX_BG)
        outer.pack(fill="both", expand=True, padx=1, pady=1)

        active_tab = {"key": get_last_popup_tab()}
        tab_labels: dict[str, tk.Label] = {}

        # Tab bar header
        tab_bar = tk.Frame(outer, bg=HEX_BG, padx=10, pady=8)
        tab_bar.pack(fill="x")

        close_btn = tk.Label(
            tab_bar,
            text="✕",
            font=(popup_font, 10),
            fg=HEX_MUTED,
            bg=HEX_BG,
            cursor="hand2",
            padx=6,
            pady=2,
        )
        close_btn.pack(side="right")
        close_btn.bind("<Button-1>", lambda e: root.destroy())

        def _update_tab_styles() -> None:
            for key, lbl in tab_labels.items():
                is_active = key == active_tab["key"]
                lbl.configure(
                    bg=HEX_TAB_ACTIVE if is_active else HEX_BG,
                    fg=HEX_TEXT if is_active else HEX_MUTED,
                    font=(popup_font, 9, "bold") if is_active else (popup_font, 9),
                )

        def _select_tab(key: str) -> None:
            active_tab["key"] = key
            set_last_popup_tab(key)
            _update_tab_styles()
            render_body()

        for key, label_text, _token in TAB_DEFS:
            lbl = tk.Label(
                tab_bar,
                text=label_text,
                font=(popup_font, 9),
                fg=HEX_MUTED,
                bg=HEX_BG,
                cursor="hand2",
                padx=10,
                pady=4,
            )
            lbl.pack(side="left", padx=(0, 4))
            lbl.bind("<Button-1>", lambda e, k=key: _select_tab(k))
            tab_labels[key] = lbl

        _update_tab_styles()

        # Divider below tabs
        tk.Frame(outer, bg=HEX_DIVIDER, height=1).pack(fill="x")

        # Dynamic body for the active provider tab
        body = tk.Frame(outer, bg=HEX_BG)
        body.pack(fill="x")

        # Divider above footer
        tk.Frame(outer, bg=HEX_DIVIDER, height=1).pack(fill="x")

        # Footer: updated time left, refresh & settings icons right
        footer = tk.Frame(outer, bg=HEX_BG, padx=14, pady=8)
        footer.pack(fill="x")

        footer_var = tk.StringVar(value="")
        tk.Label(
            footer,
            textvariable=footer_var,
            font=(popup_font, 8),
            fg=HEX_MUTED,
            bg=HEX_BG,
            anchor="w",
        ).pack(side="left")

        if on_open_setup is not None:
            setup_btn = tk.Label(
                footer,
                text="⚙",
                font=(popup_font, 11),
                fg=HEX_MUTED,
                bg=HEX_BG,
                cursor="hand2",
                padx=6,
            )
            setup_btn.pack(side="right")

            def _click_setup(event=None) -> None:
                if root is not None:
                    root.destroy()
                on_open_setup()

            setup_btn.bind("<Button-1>", _click_setup)

        refresh_btn = tk.Label(
            footer,
            text="↻",
            font=(popup_font, 11),
            fg=HEX_MUTED,
            bg=HEX_BG,
            cursor="hand2",
            padx=6,
        )
        refresh_btn.pack(side="right")

        def render_body() -> None:
            bar_images.clear()
            for child in body.winfo_children():
                child.destroy()

            snap = get_snapshot()
            token = next((t for k, _lbl, t in TAB_DEFS if k == active_tab["key"]), "antigravity")
            prov = _find_provider(snap, token)

            if not snap.providers:
                empty = tk.Frame(body, bg=HEX_BG, padx=16, pady=18)
                empty.pack(fill="x")
                tk.Label(
                    empty,
                    text="กำลังโหลดข้อมูล...",
                    font=(popup_font, 9),
                    fg=HEX_MUTED,
                    bg=HEX_BG,
                    anchor="w",
                ).pack(fill="x")
            elif prov is None or not prov.available or not prov.items:
                empty = tk.Frame(body, bg=HEX_BG, padx=16, pady=16)
                empty.pack(fill="x")
                title_txt = prov.name if prov is not None else active_tab["key"]
                tk.Label(
                    empty,
                    text=title_txt,
                    font=(popup_font, 10, "bold"),
                    fg=HEX_TEXT,
                    bg=HEX_BG,
                    anchor="w",
                ).pack(fill="x")
                note_txt = prov.note if (prov is not None and prov.note) else "ยังไม่มีข้อมูลโควต้าสำหรับค่ายนี้"
                tk.Label(
                    empty,
                    text=note_txt,
                    font=(popup_font, 9),
                    fg=HEX_MUTED,
                    bg=HEX_BG,
                    anchor="w",
                    wraplength=POPUP_WIDTH - 40,
                    justify="left",
                ).pack(fill="x", pady=(4, 0))
            else:
                # Provider subtitle bar (subtle, shows full name + count)
                sub = tk.Frame(body, bg=HEX_CARD, padx=14, pady=6)
                sub.pack(fill="x")
                tk.Label(
                    sub,
                    text=prov.name,
                    font=(popup_font, 9, "bold"),
                    fg=HEX_TEXT,
                    bg=HEX_CARD,
                    anchor="w",
                ).pack(side="left")

                tk.Frame(body, bg=HEX_DIVIDER, height=1).pack(fill="x")

                bar_width = POPUP_WIDTH - 140
                bar_height = 14

                for idx, item in enumerate(prov.items):
                    if idx > 0:
                        tk.Frame(body, bg=HEX_DIVIDER, height=1).pack(fill="x")

                    row = tk.Frame(body, bg=HEX_BG, padx=14, pady=11)
                    row.pack(fill="x")
                    row.columnconfigure(0, minsize=98)
                    row.columnconfigure(1, weight=1)

                    # Left column: label + big bold % left
                    left = tk.Frame(row, bg=HEX_BG)
                    left.grid(row=0, column=0, sticky="nw", padx=(0, 12))

                    lbl_text = item.label
                    if item.detail:
                        lbl_text = f"{item.label}"
                    tk.Label(
                        left,
                        text=lbl_text,
                        font=(popup_font, 9, "bold"),
                        fg=HEX_TEXT,
                        bg=HEX_BG,
                        anchor="w",
                    ).pack(anchor="w")

                    pct_row = tk.Frame(left, bg=HEX_BG)
                    pct_row.pack(anchor="w", pady=(1, 0))

                    val_color = hex_for_percent(item.pct)
                    if item.pct is not None:
                        tk.Label(
                            pct_row,
                            text=f"{item.pct}%",
                            font=(popup_font, 18, "bold"),
                            fg=HEX_TEXT,
                            bg=HEX_BG,
                        ).pack(side="left", anchor="s")
                        tk.Label(
                            pct_row,
                            text="เหลือ",
                            font=(popup_font, 8),
                            fg=HEX_MUTED,
                            bg=HEX_BG,
                        ).pack(side="left", anchor="s", padx=(4, 0), pady=(0, 4))
                    else:
                        tk.Label(
                            pct_row,
                            text=item.status_text or "N/A",
                            font=(popup_font, 12, "bold"),
                            fg=val_color,
                            bg=HEX_BG,
                        ).pack(side="left", anchor="s")

                    # Right column: thick rounded striped bar + reset text below
                    right = tk.Frame(row, bg=HEX_BG)
                    right.grid(row=0, column=1, sticky="ew", pady=(6, 0))

                    if item.pct is not None:
                        pil_img = _render_striped_bar_image(bar_width, bar_height, item.pct, val_color, HEX_BG)
                        tk_img = ImageTk.PhotoImage(pil_img)
                        bar_images.append(tk_img)
                        bar_lbl = tk.Label(right, image=tk_img, bg=HEX_BG, bd=0, highlightthickness=0)
                        bar_lbl.pack(anchor="w")

                    meta_parts: list[str] = []
                    if item.reset_time:
                        meta_parts.append(_format_reset_thai(item.reset_time))
                    if item.detail:
                        meta_parts.append(item.detail)
                    if meta_parts:
                        tk.Label(
                            right,
                            text=" · ".join(meta_parts),
                            font=(popup_font, 8),
                            fg=HEX_MUTED,
                            bg=HEX_BG,
                            anchor="w",
                            wraplength=bar_width,
                            justify="left",
                        ).pack(anchor="w", pady=(5, 0))

            if snap.updated_at:
                footer_var.set(f"อัปเดต {snap.updated_at.strftime('%H:%M')}")
            else:
                footer_var.set("กำลังโหลด...")

            root.update_idletasks()
            width = POPUP_WIDTH
            height = root.winfo_reqheight()
            _, _, right_edge, bottom_edge = get_work_area()
            x = right_edge - width - 12
            y = bottom_edge - height - 12
            root.geometry(f"{width}x{height}+{x}+{y}")

        def on_manual_refresh(event=None) -> None:
            footer_var.set("กำลังรีเฟรช...")
            trigger_refresh()

            def _poll(tries: int = 0) -> None:
                if tries > 20 or root is None:
                    return
                try:
                    if not is_refreshing():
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
        on_close()
