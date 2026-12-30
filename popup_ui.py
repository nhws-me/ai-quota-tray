"""Frameless dark tkinter popup window for ai-quota-tray."""

from __future__ import annotations

import ctypes
import ctypes.wintypes
import sys
from typing import Callable, Optional

from providers import UsageSnapshot, format_reset_time
from theme import (
    HEX_BAR_BG,
    HEX_BG,
    HEX_BORDER,
    HEX_CARD,
    HEX_GREEN,
    HEX_MUTED,
    HEX_ORANGE,
    HEX_RED,
    HEX_TEXT,
    HEX_YELLOW,
    POPUP_FONT_FALLBACK,
    POPUP_FONT_FAMILY,
    hex_for_percent,
    log_error,
    register_bundled_fonts,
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
    try:
        register_bundled_fonts()
        root = tk.Tk()
        on_root_ready(root)
        root.overrideredirect(True)
        root.attributes("-topmost", True)
        root.configure(bg=HEX_BORDER)

        available_fonts = set(tkfont.families())
        popup_font = POPUP_FONT_FAMILY if POPUP_FONT_FAMILY in available_fonts else POPUP_FONT_FALLBACK

        outer = tk.Frame(root, bg=HEX_BG, padx=18, pady=15)
        outer.pack(fill="both", expand=True, padx=1, pady=1)

        # Header
        header = tk.Frame(outer, bg=HEX_BG)
        header.pack(fill="x", pady=(0, 12))

        tk.Label(
            header,
            text="โควต้า AI",
            font=(popup_font, 15, "bold"),
            fg=HEX_TEXT,
            bg=HEX_BG,
        ).pack(side="left")

        close_btn = tk.Label(
            header,
            text="✕",
            font=(popup_font, 13),
            fg=HEX_MUTED,
            bg=HEX_BG,
            cursor="hand2",
            padx=6,
        )
        close_btn.pack(side="right")
        close_btn.bind("<Button-1>", lambda e: root.destroy())

        refresh_btn = tk.Label(
            header,
            text="↻ รีเฟรช",
            font=(popup_font, 10),
            fg=HEX_TEXT,
            bg=HEX_CARD,
            cursor="hand2",
            padx=10,
            pady=3,
        )
        refresh_btn.pack(side="right", padx=(0, 8))

        if on_open_setup is not None:
            setup_btn = tk.Label(
                header,
                text="⚙ ตั้งค่า",
                font=(popup_font, 10),
                fg=HEX_TEXT,
                bg=HEX_CARD,
                cursor="hand2",
                padx=10,
                pady=3,
            )
            setup_btn.pack(side="right", padx=(0, 6))

            def _click_setup(event=None) -> None:
                if root is not None:
                    root.destroy()
                on_open_setup()

            setup_btn.bind("<Button-1>", _click_setup)

        body = tk.Frame(outer, bg=HEX_BG)
        body.pack(fill="both", expand=True)

        # Divider + legend (5H / WK & 4-tier color key)
        tk.Frame(outer, bg=HEX_BORDER, height=1).pack(fill="x", pady=(4, 8))

        tk.Label(
            outer,
            text="ไอคอน Tray: ตัวเลข = 5H (5 ชม.) · กรอบ = WK (สัปดาห์)",
            font=(popup_font, 9),
            fg=HEX_MUTED,
            bg=HEX_BG,
            anchor="w",
        ).pack(fill="x")

        legend_row = tk.Frame(outer, bg=HEX_BG)
        legend_row.pack(fill="x", pady=(2, 0))
        tk.Label(
            legend_row,
            text="เกณฑ์สี:",
            font=(popup_font, 9),
            fg=HEX_MUTED,
            bg=HEX_BG,
        ).pack(side="left", padx=(0, 6))
        for dot_color, tier_label in (
            (HEX_GREEN, "75–100"),
            (HEX_YELLOW, "50–74"),
            (HEX_ORANGE, "25–49"),
            (HEX_RED, "0–24"),
        ):
            tk.Label(
                legend_row,
                text="●",
                font=(popup_font, 9),
                fg=dot_color,
                bg=HEX_BG,
            ).pack(side="left")
            tk.Label(
                legend_row,
                text=tier_label,
                font=(popup_font, 9),
                fg=HEX_MUTED,
                bg=HEX_BG,
            ).pack(side="left", padx=(2, 8))

        footer_var = tk.StringVar(value="")
        tk.Label(
            outer,
            textvariable=footer_var,
            font=(popup_font, 9),
            fg=HEX_MUTED,
            bg=HEX_BG,
            anchor="w",
        ).pack(fill="x", pady=(6, 0))

        def render_body() -> None:
            for child in body.winfo_children():
                child.destroy()

            snap = get_snapshot()
            if not snap.providers:
                tk.Label(
                    body,
                    text="กำลังโหลดข้อมูล...",
                    font=(popup_font, 11),
                    fg=HEX_MUTED,
                    bg=HEX_BG,
                ).pack(anchor="w", pady=10)
            else:
                for prov in snap.providers:
                    card = tk.Frame(body, bg=HEX_CARD, padx=14, pady=10)
                    card.pack(fill="x", pady=(0, 8))

                    tk.Label(
                        card,
                        text=prov.name,
                        font=(popup_font, 12, "bold"),
                        fg=HEX_TEXT,
                        bg=HEX_CARD,
                        anchor="w",
                    ).pack(fill="x", pady=(0, 5 if prov.items else 0))

                    if not prov.available or not prov.items:
                        tk.Label(
                            card,
                            text=prov.note or "N/A",
                            font=(popup_font, 10),
                            fg=HEX_MUTED,
                            bg=HEX_CARD,
                            anchor="w",
                        ).pack(fill="x")
                        continue

                    for item in prov.items:
                        row = tk.Frame(card, bg=HEX_CARD)
                        row.pack(fill="x", pady=(4, 0))

                        top_row = tk.Frame(row, bg=HEX_CARD)
                        top_row.pack(fill="x")

                        left_txt = item.label
                        if item.detail:
                            left_txt += f"  ({item.detail})"
                        tk.Label(
                            top_row,
                            text=left_txt,
                            font=(popup_font, 11),
                            fg=HEX_TEXT,
                            bg=HEX_CARD,
                            anchor="w",
                        ).pack(side="left")

                        val_txt = item.status_text if item.pct is None else f"{item.pct}%"
                        val_color = hex_for_percent(item.pct)
                        tk.Label(
                            top_row,
                            text=val_txt,
                            font=(popup_font, 11, "bold"),
                            fg=val_color,
                            bg=HEX_CARD,
                            anchor="e",
                        ).pack(side="right")

                        if item.pct is not None:
                            bar = tk.Canvas(row, height=6, bg=HEX_BAR_BG, highlightthickness=0, bd=0)
                            bar.pack(fill="x", pady=(3, 2))
                            pct_val = item.pct
                            bar.bind(
                                "<Configure>",
                                lambda e, c=bar, p=pct_val, col=val_color: (
                                    c.delete("all"),
                                    c.create_rectangle(0, 0, max(3, int(e.width * p / 100)), e.height, fill=col, width=0),
                                ),
                            )

                        if item.reset_time:
                            tk.Label(
                                row,
                                text=f"รีเซ็ต: {format_reset_time(item.reset_time)}",
                                font=(popup_font, 10),
                                fg=HEX_MUTED,
                                bg=HEX_CARD,
                                anchor="w",
                            ).pack(fill="x")

            if snap.updated_at:
                footer_var.set(f"อัปเดตล่าสุด {snap.updated_at.strftime('%H:%M:%S')} · คลิกข้างนอกหรือ Esc เพื่อปิด")
            else:
                footer_var.set("คลิกข้างนอกหรือ Esc เพื่อปิด")

            root.update_idletasks()
            width = 400
            height = root.winfo_reqheight()
            _, _, right, bottom = get_work_area()
            x = right - width - 12
            y = bottom - height - 12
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
