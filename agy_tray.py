"""Minimal Windows 11 System Tray AI quota monitor.

System Tray (always visible):
  - Single square meter badge for Antigravity (agy):
      Center:       5H remaining quota (%) in large bold white
      Outer border: WK remaining quota (%) filling Bottom -> Right -> Top -> Left
  - Color tiers: Green (75-100%), Yellow (50-74%), Orange (25-49%), Red (0-24%), Gray (unavailable)

Tooltip (<= 127 chars):
  - agy 5H/WK % and reset time + brief summary of Copilot / OpenAI / Claude

Popup window (right-click -> "ดูรายละเอียดทั้งหมด"):
  - Minimal frameless dark tkinter card at bottom-right above the Taskbar
  - Font: IBM Plex Sans Thai (bundled in fonts/, falls back to Segoe UI)
  - Shows agy, GitHub Copilot, OpenAI/Codex, and Claude/Claude Code
  - Auto-closes when clicking outside or pressing Esc
"""

from __future__ import annotations

import threading
import time

import pystray

from icon_render import build_combined_tooltip, render_meter_icon
from popup_ui import run_popup
from providers import UsageSnapshot, fetch_all_usage
from theme import REFRESH_INTERVAL_SECONDS, log_error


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

        self.icon = pystray.Icon(
            "ai_quota_tray",
            render_meter_icon(None, None),
            "agy: กำลังโหลด...",
            self._make_menu(),
        )

    def _make_menu(self) -> pystray.Menu:
        return pystray.Menu(
            pystray.MenuItem("ดูรายละเอียดทั้งหมด", self._on_show_details, default=True),
            pystray.MenuItem("รีเฟรชทันที", self._on_refresh),
            pystray.Menu.SEPARATOR,
            pystray.MenuItem("ออกจากโปรแกรม", self._on_quit),
        )

    def _on_refresh(self, icon=None, item=None) -> None:
        self._refresh_event.set()

    def _get_snapshot(self) -> UsageSnapshot:
        with self._state_lock:
            return self._snapshot

    def _set_popup_root(self, root: object) -> None:
        self._popup_root = root

    def _on_popup_close(self) -> None:
        self._popup_root = None
        with self._popup_lock:
            self._popup_open = False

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

        threading.Thread(
            target=run_popup,
            args=(
                self._get_snapshot,
                self._refresh_event.set,
                self._refresh_lock.locked,
                self._set_popup_root,
                self._on_popup_close,
            ),
            name="agy-popup",
            daemon=True,
        ).start()

    def _on_quit(self, icon=None, item=None) -> None:
        self._stop_event.set()
        self._refresh_event.set()
        if self._popup_root is not None:
            try:
                self._popup_root.after(0, self._popup_root.destroy)
            except Exception:
                pass
        try:
            self.icon.stop()
        except Exception as exc:
            log_error(f"Error stopping icon {self.icon.name}: {exc}")

    def _apply_snapshot(self, snap: UsageSnapshot) -> None:
        with self._state_lock:
            self._snapshot = snap

        try:
            self.icon.icon = render_meter_icon(snap.agy_5h.pct, snap.agy_wk.pct)
            self.icon.title = build_combined_tooltip(snap)
        except Exception as exc:
            log_error(f"Error updating tray icon: {exc}")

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
        # Wait until tray icon is ready before mutating icon/title
        for _ in range(20):
            if self._stop_event.is_set():
                return
            if getattr(self.icon, "_running", False):
                break
            time.sleep(0.1)
        while not self._stop_event.is_set():
            self._refresh_once()
            self._refresh_event.wait(timeout=REFRESH_INTERVAL_SECONDS)
            self._refresh_event.clear()

    def run(self) -> None:
        worker = threading.Thread(target=self._worker_loop, name="agy-refresh", daemon=True)
        worker.start()

        self.icon.run()
        self._stop_event.set()
        self._refresh_event.set()


def main() -> None:
    app = AgyTrayApp()
    app.run()


if __name__ == "__main__":
    main()
