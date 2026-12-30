"""Frameless dark compact tkinter popup window for ai-quota-tray."""

from __future__ import annotations

import ctypes
import ctypes.wintypes
import sys
from typing import Callable, Optional

from providers import UsageSnapshot, format_reset_short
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
    hex_for_percent,
    log_error,
    register_bundled_fonts,
    resolve_popup_font,
)

POPUP_WIDTH = 440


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
        popup_font = resolve_popup_font(available_fonts)

        outer = tk.Frame(root, bg=HEX_BG, padx=10, pady=8)
        outer.pack(fill="both", expand=True, padx=1, pady=1)

        # Compact header
        header = tk.Frame(outer, bg=HEX_BG)
        header.pack(fill="x", pady=(0, 6))

        tk.Label(
            header,
            text="โควต้า AI",
            font=(popup_font, 11, "bold"),
            fg=HEX_TEXT,
            bg=HEX_BG,
        ).pack(side="left")

        close_btn = tk.Label(
            header,
            text="✕",
            font=(popup_font, 10),
            fg=HEX_MUTED,
            bg=HEX_BG,
            cursor="hand2",
            padx=4,
        )
        close_btn.pack(side="right")
        close_btn.bind("<Button-1>", lambda e: root.destroy())

        refresh_btn = tk.Label(
            header,
            text="↻",
            font=(popup_font, 9),
            fg=HEX_TEXT,
            bg=HEX_CARD,
            cursor="hand2",
            padx=7,
            pady=1,
        )
        refresh_btn.pack(side="right", padx=(0, 5))

        if on_open_setup is not None:
            setup_btn = tk.Label(
                header,
                text="⚙ ตั้งค่า",
                font=(popup_font, 8),
                fg=HEX_TEXT,
                bg=HEX_CARD,
                cursor="hand2",
                padx=7,
                pady=1,
            )
            setup_btn.pack(side="right", padx=(0, 5))

            def _click_setup(event=None) -> None:
                if root is not None:
                    root.destroy()
                on_open_setup()

            setup_btn.bind("<Button-1>", _click_setup)

        body = tk.Frame(outer, bg=HEX_BG)
        body.pack(fill="both", expand=True)

        # Single-line compact footer: color dots + updated time
        footer = tk.Frame(outer, bg=HEX_BG)
        footer.pack(fill="x", pady=(3, 0))

        for dot_color, tier_label in (
            (HEX_GREEN, "75+"),
            (HEX_YELLOW, "50+"),
            (HEX_ORANGE, "25+"),
            (HEX_RED, "0+"),
        ):
            tk.Label(
                footer,
                text="●",
                font=(popup_font, 7),
                fg=dot_color,
                bg=HEX_BG,
            ).pack(side="left")
            tk.Label(
                footer,
                text=tier_label,
                font=(popup_font, 7),
                fg=HEX_MUTED,
                bg=HEX_BG,
            ).pack(side="left", padx=(1, 5))

        footer_var = tk.StringVar(value="")
        tk.Label(
            footer,
            textvariable=footer_var,
            font=(popup_font, 7),
            fg=HEX_MUTED,
            bg=HEX_BG,
            anchor="e",
        ).pack(side="right")

        def render_body() -> None:
            for child in body.winfo_children():
                child.destroy()

            snap = get_snapshot()
            if not snap.providers:
                tk.Label(
                    body,
                    text="กำลังโหลด...",
                    font=(popup_font, 9),
                    fg=HEX_MUTED,
                    bg=HEX_BG,
                ).pack(anchor="w", pady=4)
            else:
                for prov in snap.providers:
                    card = tk.Frame(body, bg=HEX_CARD, padx=9, pady=6)
                    card.pack(fill="x", pady=(0, 5))

                    tk.Label(
                        card,
                        text=prov.name,
                        font=(popup_font, 9, "bold"),
                        fg=HEX_TEXT,
                        bg=HEX_CARD,
                        anchor="w",
                    ).pack(fill="x", pady=(0, 2 if prov.items else 0))

                    if not prov.available or not prov.items:
                        tk.Label(
                            card,
                            text=prov.note or "N/A",
                            font=(popup_font, 8),
                            fg=HEX_MUTED,
                            bg=HEX_CARD,
                            anchor="w",
                        ).pack(fill="x")
                        continue

                    table = tk.Frame(card, bg=HEX_CARD)
                    table.pack(fill="x")
                    table.columnconfigure(0, minsize=150)
                    table.columnconfigure(1, weight=1)
                    table.columnconfigure(2, minsize=44)
                    table.columnconfigure(3, minsize=56)

                    for r_idx, item in enumerate(prov.items):
                        left_txt = item.label
                        if item.detail:
                            left_txt += f" ({item.detail})"
                        if len(left_txt) > 26:
                            left_txt = left_txt[:25] + "…"

                        tk.Label(
                            table,
                            text=left_txt,
                            font=(popup_font, 8),
                            fg=HEX_TEXT,
                            bg=HEX_CARD,
                            anchor="w",
                        ).grid(row=r_idx, column=0, sticky="w", padx=(0, 6), pady=1)

                        val_txt = item.status_text if item.pct is None else f"{item.pct}%"
                        val_color = hex_for_percent(item.pct)

                        if item.pct is not None:
                            bar = tk.Canvas(table, height=6, bg=HEX_BAR_BG, highlightthickness=0, bd=0)
                            bar.grid(row=r_idx, column=1, sticky="ew", padx=(0, 6), pady=1)
                            pct_val = item.pct
                            bar.bind(
                                "<Configure>",
                                lambda e, c=bar, p=pct_val, col=val_color: (
                                    c.delete("all"),
                                    c.create_rectangle(
                                        0, 0, max(2, int(e.width * p / 100)), e.height, fill=col, width=0
                                    ),
                                ),
                            )
                        else:
                            tk.Frame(table, bg=HEX_CARD, height=6).grid(row=r_idx, column=1, sticky="ew")

                        tk.Label(
                            table,
                            text=val_txt,
                            font=(popup_font, 8, "bold"),
                            fg=val_color,
                            bg=HEX_CARD,
                            anchor="e",
                        ).grid(row=r_idx, column=2, sticky="e", padx=(0, 6), pady=1)

                        reset_txt = format_reset_short(item.reset_time) if item.reset_time else ""
                        tk.Label(
                            table,
                            text=reset_txt,
                            font=(popup_font, 8),
                            fg=HEX_MUTED,
                            bg=HEX_CARD,
                            anchor="e",
                        ).grid(row=r_idx, column=3, sticky="e", pady=1)

            if snap.updated_at:
                footer_var.set(f"อัปเดต {snap.updated_at.strftime('%H:%M')}")
            else:
                footer_var.set("")

            root.update_idletasks()
            width = POPUP_WIDTH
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
