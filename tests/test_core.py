"""Core unit tests for ai-quota-tray."""

from __future__ import annotations

import datetime as dt
import os
import tempfile
import unittest
from unittest.mock import patch

import icon_render
import providers
import theme


class TestColorThresholds(unittest.TestCase):
    def test_color_for_percent_all_tiers_and_none(self) -> None:
        self.assertEqual(theme.color_for_percent(None), theme.COLOR_GRAY)
        for pct in (100, 75):
            self.assertEqual(theme.color_for_percent(pct), theme.COLOR_GREEN)
        for pct in (74, 50):
            self.assertEqual(theme.color_for_percent(pct), theme.COLOR_YELLOW)
        for pct in (49, 25):
            self.assertEqual(theme.color_for_percent(pct), theme.COLOR_ORANGE)
        for pct in (24, 0):
            self.assertEqual(theme.color_for_percent(pct), theme.COLOR_RED)

    def test_hex_for_percent_all_tiers_and_none(self) -> None:
        self.assertEqual(theme.hex_for_percent(None), theme.HEX_GRAY)
        for pct in (100, 75):
            self.assertEqual(theme.hex_for_percent(pct), theme.HEX_GREEN)
        for pct in (74, 50):
            self.assertEqual(theme.hex_for_percent(pct), theme.HEX_YELLOW)
        for pct in (49, 25):
            self.assertEqual(theme.hex_for_percent(pct), theme.HEX_ORANGE)
        for pct in (24, 0):
            self.assertEqual(theme.hex_for_percent(pct), theme.HEX_RED)


class TestFormatResetTime(unittest.TestCase):
    def test_none_and_empty(self) -> None:
        self.assertEqual(providers.format_reset_time(None), "ไม่ระบุ")
        self.assertEqual(providers.format_reset_time(""), "ไม่ระบุ")

    def test_invalid_string_returns_original(self) -> None:
        self.assertEqual(providers.format_reset_time("not-a-timestamp"), "not-a-timestamp")

    def test_past_time_shows_resetting(self) -> None:
        past = (dt.datetime.now(dt.timezone.utc) - dt.timedelta(minutes=5)).isoformat()
        res = providers.format_reset_time(past)
        self.assertIn("กำลังรีเซ็ต", res)

    def test_future_normal_and_compact(self) -> None:
        future_min = (dt.datetime.now(dt.timezone.utc) + dt.timedelta(minutes=45)).isoformat()
        self.assertIn("อีก ", providers.format_reset_time(future_min))
        compact_min = providers.format_reset_time(future_min, compact=True)
        self.assertNotIn("อีก", compact_min)
        self.assertIn(":", compact_min)

        future_day = (dt.datetime.now(dt.timezone.utc) + dt.timedelta(days=2, hours=3)).isoformat()
        normal_day = providers.format_reset_time(future_day)
        self.assertIn("d ", normal_day)
        compact_day = providers.format_reset_time(future_day, compact=True)
        self.assertIn("/", compact_day)
        self.assertNotIn("อีก", compact_day)


class TestTooltip(unittest.TestCase):
    def test_truncate_tooltip(self) -> None:
        short = "สั้นๆ"
        self.assertEqual(icon_render.truncate_tooltip(short), short)

        exact = "a" * theme.MAX_TOOLTIP_LEN
        self.assertEqual(icon_render.truncate_tooltip(exact), exact)
        self.assertEqual(len(icon_render.truncate_tooltip(exact)), theme.MAX_TOOLTIP_LEN)

        too_long = "ก" * (theme.MAX_TOOLTIP_LEN + 50)
        truncated = icon_render.truncate_tooltip(too_long)
        self.assertEqual(len(truncated), theme.MAX_TOOLTIP_LEN)
        self.assertTrue(truncated.endswith("…"))

    def test_build_combined_tooltip_length_limit(self) -> None:
        err_snap = providers.UsageSnapshot(agy_error="boom")
        err_tip = icon_render.build_combined_tooltip(err_snap)
        self.assertLessEqual(len(err_tip), theme.MAX_TOOLTIP_LEN)
        self.assertIn("โหลดไม่ได้", err_tip)

        future = (dt.datetime.now(dt.timezone.utc) + dt.timedelta(days=3)).isoformat()
        snap = providers.UsageSnapshot(
            agy_5h=providers.QuotaItem(label="Gemini 5H", pct=82, reset_time=future),
            agy_wk=providers.QuotaItem(label="Gemini WK", pct=64, reset_time=future),
            providers=[
                providers.ProviderQuota(
                    name="GitHub Copilot",
                    available=True,
                    items=[
                        providers.QuotaItem(label="Chat", pct=100),
                        providers.QuotaItem(label="Completions", pct=95),
                    ],
                ),
                providers.ProviderQuota(
                    name="OpenAI / Codex",
                    available=True,
                    items=[providers.QuotaItem(label="5H Limit", pct=50)],
                ),
                providers.ProviderQuota(
                    name="Claude / Claude Code",
                    available=True,
                    items=[providers.QuotaItem(label="5H", pct=20)],
                ),
            ],
            updated_at=dt.datetime.now(),
        )
        tip = icon_render.build_combined_tooltip(snap)
        self.assertLessEqual(len(tip), theme.MAX_TOOLTIP_LEN)
        self.assertIn("82%", tip)
        self.assertIn("64%", tip)


class TestRenderMeterIcon(unittest.TestCase):
    def test_icon_size_and_mode_for_key_values(self) -> None:
        for pct_5h, pct_wk in ((None, None), (0, 0), (50, 50), (100, 100)):
            img = icon_render.render_meter_icon(pct_5h, pct_wk)
            self.assertEqual(img.size, (64, 64))
            self.assertEqual(img.mode, "RGBA")


class TestProvidersMock(unittest.TestCase):
    def test_fetch_agy_provider_success(self) -> None:
        mock_payload = {
            "command": {
                "data": {
                    "groups": [
                        {
                            "name": "Gemini Models",
                            "buckets": [
                                {"id": "gem-5h", "window": "5h", "remaining_fraction": 0.84, "reset_time": "2026-12-30T15:00:00Z"},
                                {"id": "gem-weekly", "window": "weekly", "remaining_fraction": 0.42, "reset_time": "2027-01-03T00:00:00Z"},
                            ],
                        },
                        {
                            "name": "Claude and GPT",
                            "buckets": [
                                {"id": "other-5h", "window": "5h", "remaining_fraction": 0.6},
                                {"id": "other-weekly", "window": "weekly", "remaining_fraction": 0.1},
                            ],
                        },
                    ]
                }
            }
        }
        with patch.object(providers, "find_agy_exe", return_value="C:/mock/agy.exe"), patch.object(
            providers, "run_json_cmd", return_value=mock_payload
        ):
            prov, agy_5h, agy_wk, err = providers.fetch_agy_provider()

        self.assertTrue(prov.available)
        self.assertIsNone(err)
        self.assertEqual(agy_5h.pct, 84)
        self.assertEqual(agy_wk.pct, 42)
        self.assertEqual(len(prov.items), 4)
        self.assertEqual(prov.items[2].pct, 60)
        self.assertEqual(prov.items[3].pct, 10)

    def test_fetch_agy_provider_missing_exe(self) -> None:
        with patch.object(providers, "find_agy_exe", return_value=None):
            prov, agy_5h, agy_wk, err = providers.fetch_agy_provider()
        self.assertFalse(prov.available)
        self.assertIsNone(agy_5h.pct)
        self.assertIsNone(agy_wk.pct)
        self.assertIsNotNone(err)

    def test_fetch_copilot_provider_success(self) -> None:
        mock_payload = {
            "quota_reset_date_utc": "2027-01-01T00:00:00Z",
            "quota_snapshots": {
                "chat": {"unlimited": True},
                "completions": {"has_quota": True, "percent_remaining": 73.6, "remaining": 736, "entitlement": 1000},
                "premium_interactions": {"has_quota": True, "percent_remaining": 24.2, "remaining": 12, "entitlement": 50},
            },
        }
        with patch.object(providers, "find_gh_exe", return_value="C:/mock/gh.exe"), patch.object(
            providers, "run_json_cmd", return_value=mock_payload
        ):
            prov = providers.fetch_copilot_provider()

        self.assertTrue(prov.available)
        self.assertEqual(len(prov.items), 3)
        self.assertEqual(prov.items[0].status_text, "ไม่จำกัด")
        self.assertEqual(prov.items[1].pct, 74)
        self.assertEqual(prov.items[1].detail, "736/1000")
        self.assertEqual(prov.items[2].pct, 24)
        self.assertEqual(prov.items[2].detail, "12/50")

    def test_fetch_copilot_provider_missing_exe(self) -> None:
        with patch.object(providers, "find_gh_exe", return_value=None):
            prov = providers.fetch_copilot_provider()
        self.assertFalse(prov.available)


class TestLogTrimming(unittest.TestCase):
    def test_log_error_caps_file_size(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            log_file = os.path.join(tmp, "test.log")
            with open(log_file, "w", encoding="utf-8") as f:
                f.write(("X" * 100 + "\n") * 3000)  # > 300 KB
            with patch.object(theme, "LOG_PATH", log_file):
                theme.log_error("latest entry")
            size = os.path.getsize(log_file)
            self.assertLessEqual(size, theme.MAX_LOG_BYTES)
            with open(log_file, "r", encoding="utf-8") as f:
                content = f.read()
            self.assertTrue(content.endswith("latest entry\n"))


if __name__ == "__main__":
    unittest.main()
