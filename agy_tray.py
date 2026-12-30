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

import ctypes
import sys
import threading
import time

import pystray

from icon_render import build_combined_tooltip, render_meter_icon
from popup_ui import run_popup
from providers import UsageSnapshot, fetch_all_usage
from setup_ui import run_setup_wizard
from theme import REFRESH_INTERVAL_SECONDS, log_error

MUTEX_NAME = r"Local\ai_quota_tray_single_instance"
ERROR_ALREADY_EXISTS = 183


def acquire_single_instance_lock(name: str = MUTEX_NAME) -> tuple[bool, int | None]:
    """Acquire a Windows named mutex to prevent duplicate tray instances.

    Returns (acquired, handle). On non-Windows platforms returns (True, None).
    """
    if sys.platform != "win32":
        return True, None
    try:
        kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
        kernel32.CreateMutexW.argtypes = [ctypes.c_void_p, ctypes.c_bool, ctypes.c_wchar_p]
        kernel32.CreateMutexW.restype = ctypes.c_void_p
        kernel32.CloseHandle.argtypes = [ctypes.c_void_p]
        kernel32.CloseHandle.restype = ctypes.c_bool

        handle = kernel32.CreateMutexW(None, False, name)
        if not handle:
            log_error(f"CreateMutexW failed with error {ctypes.get_last_error()}")
            return True, None
        if ctypes.get_last_error() == ERROR_ALREADY_EXISTS:
            kernel32.CloseHandle(handle)
            return False, None
        return True, handle
    except Exception as exc:
        log_error(f"Single-instance lock error: {exc}")
        return True, None


def release_single_instance_lock(handle: int | None) -> None:
    if sys.platform != "win32" or not handle:
        return
    try:
        kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
        kernel32.CloseHandle.argtypes = [ctypes.c_void_p]
        kernel32.CloseHandle.restype = ctypes.c_bool
        kernel32.CloseHandle(handle)
    except Exception:
        pass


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
        self._setup_lock = threading.Lock()
        self._setup_open = False
        self._setup_root = None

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
            pystray.MenuItem("ตั้งค่าบริการ AI...", self._on_open_setup),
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

    def _set_setup_root(self, root: object) -> None:
        self._setup_root = root

    def _on_setup_close(self) -> None:
        self._setup_root = None
        with self._setup_lock:
            self._setup_open = False

    def _on_open_setup(self, icon=None, item=None) -> None:
        with self._setup_lock:
            if self._setup_open and self._setup_root is not None:
                try:
                    self._setup_root.after(0, self._setup_root.lift)
                    self._setup_root.after(0, self._setup_root.focus_force)
                except Exception:
                    pass
                return
            self._setup_open = True

        threading.Thread(
            target=run_setup_wizard,
            args=(
                self._refresh_event.set,
                self._set_setup_root,
                self._on_setup_close,
            ),
            name="agy-setup",
            daemon=True,
        ).start()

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
                self._on_open_setup,
            ),
            name="agy-popup",
            daemon=True,
        ).start()

    def _on_quit(self, icon=None, item=None) -> None:
        self._stop_event.set()
        self._refresh_event.set()
        for win in (self._popup_root, self._setup_root):
            if win is not None:
                try:
                    win.after(0, win.destroy)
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
    acquired, mutex_handle = acquire_single_instance_lock()
    if not acquired:
        return
    try:
        app = AgyTrayApp()
        app.run()
    finally:
        release_single_instance_lock(mutex_handle)


if __name__ == "__main__":
    main()
