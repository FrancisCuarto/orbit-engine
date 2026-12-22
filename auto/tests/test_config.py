"""Tests for configuration loading, command runner, and test fakes."""

from __future__ import annotations

from datetime import time
from pathlib import Path
import sys
import tempfile
import unittest

from orbit_auto.config import Config, RoleConfig, load_config
from orbit_auto.runner import CmdResult, Runner
from tests import fakes


class ConfigTests(unittest.TestCase):
    def test_defaults_without_file(self) -> None:
        cfg = load_config(Path("/nonexistent"))

        self.assertIsInstance(cfg, Config)
        self.assertEqual(cfg.tareas_por_dia, 3)
        self.assertFalse(cfg.hasta_funcionalidad)
        self.assertEqual(cfg.horario_inicio, time(2, 0))
        self.assertEqual(cfg.horario_fin, time(7, 0))
        self.assertEqual(cfg.turnos_por_tarea, 80)
        self.assertEqual(cfg.turnos_revision, 25)
        self.assertEqual(cfg.planificador_por_dia, 1)
        self.assertEqual(cfg.minutos_por_sesion, 90)
        self.assertEqual(cfg.trabajador.motor, "agy")
        self.assertIsNone(cfg.trabajador.alternativa)
        self.assertEqual(cfg.revisor.modelo, "claude-opus-5-5-high")
        self.assertEqual(cfg.revisor.alternativa, RoleConfig("claude", "opus", "high"))
        self.assertEqual(cfg.planificador.modelo, "claude-opus-5-5-high")
        self.assertIsNotNone(cfg.planificador.alternativa)
        self.assertEqual(cfg.planificador.alternativa.motor, "claude")
        self.assertEqual(cfg.reserva_agy_gemini, 20)
        self.assertEqual(cfg.reserva_agy_claude, 40)
        self.assertEqual(cfg.sesiones_suscripcion_por_dia, 4)
        self.assertEqual(cfg.max_sin_promocionar, 5)
        self.assertEqual(cfg.repo, "FrancisCuarto/orbit-engine")

    def test_partial_file_overrides_only_given_keys(self) -> None:
        toml_text = (
            "tareas_por_dia = 1\n"
            "\n"
            "[trabajador]\n"
            'esfuerzo = "xhigh"\n'
        )
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "config.toml"
            path.write_text(toml_text, encoding="utf-8")

            cfg = load_config(path)

        self.assertEqual(cfg.tareas_por_dia, 1)
        self.assertEqual(cfg.trabajador.esfuerzo, "xhigh")
        self.assertEqual(cfg.trabajador.motor, "agy")
        self.assertIsNone(cfg.trabajador.alternativa)
        self.assertEqual(cfg.minutos_por_sesion, 90)
        self.assertEqual(cfg.revisor.modelo, "claude-opus-5-5-high")
        self.assertEqual(cfg.revisor.alternativa, RoleConfig("claude", "opus", "high"))

    def test_rejects_bad_horario(self) -> None:
        bad_values = ["7-2", "07:00-07:00", "25:00-07:00", "invalid"]
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "config.toml"
            for raw in bad_values:
                with self.subTest(horario=raw):
                    path.write_text(f'horario = "{raw}"\n', encoding="utf-8")
                    with self.assertRaises(ValueError) as ctx:
                        load_config(path)
                    self.assertIn("horario", str(ctx.exception))

    def test_horario_may_cross_midnight(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "config.toml"
            path.write_text('horario = "19:00-07:00"\n', encoding="utf-8")
            cfg = load_config(path)
        self.assertEqual((cfg.horario_inicio, cfg.horario_fin), (time(19, 0), time(7, 0)))

    def test_tilde_expanded(self) -> None:
        home = str(Path.home())
        cfg = load_config(Path("/nonexistent"))
        self.assertTrue(str(cfg.informes).startswith(home))
        self.assertTrue(str(cfg.clon).startswith(home))
        self.assertTrue(str(cfg.estado).startswith(home))

        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "config.toml"
            path.write_text('informes = "~/custom-informes"\n', encoding="utf-8")
            custom = load_config(path)

        self.assertEqual(custom.informes, Path.home() / "custom-informes")

    def test_example_config_matches_defaults(self) -> None:
        example_path = Path(__file__).resolve().parents[1] / "config.ejemplo.toml"
        self.assertTrue(example_path.is_file())
        self.assertEqual(load_config(example_path), load_config(Path("/nonexistent")))


class RunnerTests(unittest.TestCase):
    def test_runner_captures_output_and_exit_code(self) -> None:
        runner = Runner()
        res = runner.run(
            [
                sys.executable,
                "-c",
                "import sys; print('out'); print('err', file=sys.stderr); sys.exit(3)",
            ]
        )
        self.assertEqual(res.code, 3)
        self.assertEqual(res.stdout, "out\n")
        self.assertEqual(res.stderr, "err\n")
        self.assertFalse(res.timed_out)

    def test_runner_passes_cwd_and_input(self) -> None:
        runner = Runner()
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp).resolve()
            res = runner.run(
                [
                    sys.executable,
                    "-c",
                    "import os, sys; print(os.getcwd()); print(sys.stdin.read().strip())",
                ],
                cwd=tmp_path,
                input="hello-stdin\n",
            )
        self.assertEqual(res.code, 0)
        self.assertEqual(res.stdout.splitlines(), [str(tmp_path), "hello-stdin"])
        self.assertFalse(res.timed_out)

    def test_runner_timeout_returns_minus_one(self) -> None:
        runner = Runner()
        res = runner.run(
            [
                sys.executable,
                "-c",
                "import time; print('partial', flush=True); time.sleep(5)",
            ],
            timeout=0.2,
        )
        self.assertTrue(res.timed_out)
        self.assertEqual(res.code, -1)
        self.assertIsInstance(res.stdout, str)
        self.assertIsInstance(res.stderr, str)


class FakeRunnerTests(unittest.TestCase):
    def test_prefix_matching_and_call_recording(self) -> None:
        first = CmdResult(0, "first", "", False)
        second = CmdResult(0, "second", "", False)
        fake = fakes.FakeRunner(
            [
                (["git", "status"], first),
                (["git"], second),
            ]
        )

        res1 = fake.run(["git", "status", "--short"])
        res2 = fake.run(["git", "fetch", "origin"])

        self.assertEqual(res1, first)
        self.assertEqual(res2, second)
        self.assertEqual(
            fake.calls,
            [
                ["git", "status", "--short"],
                ["git", "fetch", "origin"],
            ],
        )

    def test_callable_matcher(self) -> None:
        expected = CmdResult(0, "matched", "", False)
        fake = fakes.FakeRunner(
            [
                (lambda args: "--json" in args, expected),
            ]
        )
        res = fake.run(["gh", "issue", "list", "--json", "number"])
        self.assertEqual(res, expected)

    def test_unmatched_command_fails_test(self) -> None:
        fake = fakes.FakeRunner([(["git", "status"], CmdResult(0, "", "", False))])
        with self.assertRaises(AssertionError):
            fake.run(["gh", "pr", "list"])


if __name__ == "__main__":
    unittest.main()


class FeatureModeConfigTests(unittest.TestCase):
    def test_hasta_funcionalidad_read_from_file(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "c.toml"
            path.write_text("hasta_funcionalidad = true\n", encoding="utf-8")
            self.assertTrue(load_config(path).hasta_funcionalidad)
