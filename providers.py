"""Quota provider fetchers and data models for ai-quota-tray."""

from __future__ import annotations

import datetime as dt
import json
import os
import pathlib
import shutil
import subprocess
from dataclasses import dataclass, field
from typing import Optional

from theme import CREATE_NO_WINDOW, SUBPROCESS_TIMEOUT_SECONDS, log_error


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
    providers: list[ProviderQuota] = field(default_factory=list)
    updated_at: Optional[dt.datetime] = None
    agy_error: Optional[str] = None


def find_exe(name: str, extra_paths: list[str] | None = None) -> Optional[str]:
    for path in extra_paths or []:
        if path and os.path.isfile(path):
            return path
    return shutil.which(name)


def find_agy_exe() -> Optional[str]:
    local_app_data = os.environ.get("LOCALAPPDATA", "")
    home_dir = os.path.expanduser("~")
    return find_exe(
        "agy",
        [
            os.path.join(local_app_data, "agy", "bin", "agy.exe"),
            os.path.join(home_dir, ".gemini", "bin", "agy.exe"),
        ],
    )


def find_gh_exe() -> Optional[str]:
    return find_exe("gh", [r"C:\Program Files\GitHub CLI\gh.exe"])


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


def format_reset_short(iso_str: Optional[str]) -> str:
    """Compact relative reset duration for single-row popup table (e.g. '2h15m', '3d4h', '45m')."""
    if not iso_str:
        return ""
    try:
        utc_dt = dt.datetime.fromisoformat(iso_str.replace("Z", "+00:00"))
        local_dt = utc_dt.astimezone()
        now = dt.datetime.now(local_dt.tzinfo)
        total_sec = int((local_dt - now).total_seconds())
        if total_sec <= 0:
            return "รีเซ็ต"
        days, rem = divmod(total_sec, 86400)
        hours, rem = divmod(rem, 3600)
        minutes = rem // 60
        if days > 0:
            return f"{days}d{hours}h" if hours > 0 else f"{days}d"
        if hours > 0:
            return f"{hours}h{minutes:02d}m" if minutes > 0 else f"{hours}h"
        return f"{minutes}m"
    except ValueError:
        return iso_str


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


def fetch_agy_provider() -> tuple[ProviderQuota, QuotaItem, QuotaItem, Optional[str]]:
    agy_exe = find_agy_exe()
    if not agy_exe:
        msg = "ไม่พบ agy CLI"
        return (
            ProviderQuota(name="Antigravity (agy)", items=[], note=msg, available=False),
            QuotaItem(label="Gemini 5H"),
            QuotaItem(label="Gemini WK"),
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
    if other_5h is not None:
        items.append(QuotaItem(label="Claude/GPT 5H", pct=other_5h, reset_time=other_5h_reset))
    if other_wk is not None:
        items.append(QuotaItem(label="Claude/GPT WK", pct=other_wk, reset_time=other_wk_reset))

    provider = ProviderQuota(name="Antigravity (agy)", items=items, available=True)
    return provider, agy_5h, agy_wk, None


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
    agy_prov, agy_5h, agy_wk, agy_err = fetch_agy_provider()
    copilot_prov = fetch_copilot_provider()
    openai_prov = fetch_openai_provider()
    claude_prov = fetch_claude_provider()

    return UsageSnapshot(
        agy_5h=agy_5h,
        agy_wk=agy_wk,
        providers=[agy_prov, copilot_prov, openai_prov, claude_prov],
        updated_at=dt.datetime.now(),
        agy_error=agy_err,
    )
