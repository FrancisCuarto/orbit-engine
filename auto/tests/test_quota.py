"""Tests for agy usage parsing, quota reserves, and role selection."""

from __future__ import annotations

from dataclasses import replace
from pathlib import Path
import unittest

from orbit_auto.config import RoleConfig, load_config
from orbit_auto.quota import can_launch, pick_role, pool_for, read_agy_usage
from orbit_auto.runner import CmdResult
from tests.fakes import FakeRunner

SAMPLE_USAGE_OUTPUT = (
    "Gemini Models\tWeekly Limit Remaining\t99%\t2026-12-27T00:39:43Z\n"
    "Gemini Models\tFive Hour Limit Remaining\t100%\t2026-12-20T22:25:33Z\n"
    "Claude and GPT models\tWeekly Limit Remaining\t30%\t2026-12-26T13:42:30Z\n"
    "Claude and GPT models\tFive Hour Limit Remaining\t100%\n"
)


class QuotaTests(unittest.TestCase):
    def test_parse_usage_takes_min(self) -> None:
        runner = FakeRunner(
            [(["agy", "usage"], CmdResult(0, SAMPLE_USAGE_OUTPUT, "", False))]
        )

        usage = read_agy_usage(runner)

        self.assertEqual(usage, {"gemini": 99, "claude": 30})
        self.assertEqual(runner.calls, [["agy", "usage"]])

    def test_parse_usage_takes_five_hour_when_lower(self) -> None:
        output = (
            "Gemini Models\tWeekly Limit Remaining\t95%\t2026-12-27T00:39:43Z\n"
            "Gemini Models\tFive Hour Limit Remaining\t12%\t2026-12-20T22:25:33Z\n"
            "Claude and GPT models\tWeekly Limit Remaining\t80%\n"
            "Claude and GPT models\tFive Hour Limit Remaining\t55%\n"
        )
        runner = FakeRunner([(["agy", "usage"], CmdResult(0, output, "", False))])

        self.assertEqual(read_agy_usage(runner), {"gemini": 12, "claude": 55})

    def test_pool_for(self) -> None:
        self.assertEqual(pool_for("claude-opus-5-5-high"), "claude")
        self.assertEqual(pool_for("gpt-5-high"), "claude")
        self.assertEqual(pool_for("gemini-4-neon-xhigh"), "gemini")

    def test_reserve_blocks_claude_pool(self) -> None:
        cfg = load_config(Path("/nonexistent"))
        usage = {"gemini": 99, "claude": 30}

        allowed, reason = can_launch(cfg.revisor, cfg, usage)

        self.assertFalse(allowed)
        self.assertIn("30", reason)
        self.assertIn("40", reason)

    def test_can_launch_respects_gemini_reserve(self) -> None:
        cfg = load_config(Path("/nonexistent"))

        allowed_low, reason_low = can_launch(
            cfg.trabajador, cfg, {"gemini": 19, "claude": 50}
        )
        self.assertFalse(allowed_low)
        self.assertIn("19", reason_low)
        self.assertIn("20", reason_low)

        allowed_at_reserve, reason_ok = can_launch(
            cfg.trabajador, cfg, {"gemini": 20, "claude": 50}
        )
        self.assertTrue(allowed_at_reserve)
        self.assertEqual(reason_ok, "")

    def test_pick_role_uses_primary_when_above_reserve(self) -> None:
        cfg = load_config(Path("/nonexistent"))
        usage = {"gemini": 99, "claude": 60}

        picked, reason = pick_role(cfg.revisor, cfg, usage)
        self.assertEqual(picked, cfg.revisor)
        self.assertEqual(reason, "")

    def test_pick_role_falls_back_to_subscription(self) -> None:
        cfg = load_config(Path("/nonexistent"))
        usage = {"gemini": 99, "claude": 30}

        picked_default, reason_default = pick_role(cfg.revisor, cfg, usage)
        self.assertEqual(picked_default, cfg.revisor.alternativa)
        self.assertEqual(reason_default, "")

        picked_zero, reason_zero = pick_role(cfg.revisor, cfg, usage, subs_used_today=0)
        self.assertIsNotNone(picked_zero)
        assert picked_zero is not None
        self.assertEqual(picked_zero.motor, "claude")
        self.assertEqual(reason_zero, "")

        picked_exhausted, reason_exhausted = pick_role(
            cfg.revisor, cfg, usage, subs_used_today=4
        )
        self.assertIsNone(picked_exhausted)
        self.assertIn("suscripción", reason_exhausted.lower())

    def test_pick_role_never_gemini_for_decisions(self) -> None:
        cfg = replace(
            load_config(Path("/nonexistent")),
            sesiones_suscripcion_por_dia=0,
        )
        usage = {"gemini": 100, "claude": 0}

        picked, reason = pick_role(cfg.revisor, cfg, usage, subs_used_today=0)
        self.assertIsNone(picked)
        self.assertTrue(reason)

        # Even if a misconfigured Claude role lists a Gemini fallback, reject it.
        bad_role = RoleConfig(
            motor="agy",
            modelo="claude-opus-5-5-high",
            esfuerzo="high",
            alternativa=RoleConfig(
                motor="agy", modelo="gemini-4-neon-xhigh", esfuerzo="high"
            ),
        )
        picked_bad, _ = pick_role(bad_role, cfg, usage, subs_used_today=0)
        self.assertIsNone(picked_bad)

    def test_usage_unreadable_blocks(self) -> None:
        runner = FakeRunner([(["agy", "usage"], CmdResult(1, "", "auth error", False))])
        cfg = load_config(Path("/nonexistent"))

        usage = read_agy_usage(runner)
        self.assertIsNone(usage)

        allowed, reason = can_launch(cfg.trabajador, cfg, usage)
        self.assertFalse(allowed)
        self.assertEqual(reason, "no se pudo leer la cuota de agy")


if __name__ == "__main__":
    unittest.main()
