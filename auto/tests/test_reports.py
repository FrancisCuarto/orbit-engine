"""Tests for Markdown/plain-text reports and the orbit_auto CLI."""

from __future__ import annotations

from contextlib import redirect_stdout
from datetime import date, datetime, timedelta
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import types
import unittest
from unittest import mock

from orbit_auto.config import Config, load_config
from orbit_auto.reports import (
    publish_diario,
    roadmap_progress,
    write_diario,
    write_estado,
    write_semanal,
)
from orbit_auto.runner import CmdResult
from orbit_auto.state import DayState, SessionRecord, save_day
from tests.fakes import FakeRunner

ROADMAP_REL = Path("docs/superpowers/specs/2026-12-18-godot-parity-roadmap.md")


def _make_cfg(tmp: Path, *, max_sin_promocionar: int = 5) -> Config:
    cfg = load_config(Path("/nonexistent"))
    cfg.informes = tmp / "informes"
    cfg.estado = tmp / "estado"
    cfg.clon = tmp / "repo"
    cfg.max_sin_promocionar = max_sin_promocionar
    return cfg


def _session(
    *,
    papel: str = "trabajador",
    issue: int | None = 31,
    modelo: str = "gemini-4-neon-xhigh",
    ok: bool = True,
    turns: int = 10,
    input_tokens: int = 100_000,
    output_tokens: int = 10_000,
    seconds: float = 60.0,
) -> SessionRecord:
    return SessionRecord(
        papel=papel,
        issue=issue,
        modelo=modelo,
        ok=ok,
        turns=turns,
        input_tokens=input_tokens,
        output_tokens=output_tokens,
        seconds=seconds,
    )


class ReportsTests(unittest.TestCase):
    def test_diario_lists_merged_and_help(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            cfg = _make_cfg(Path(tmp))
            st = DayState(
                fecha="2026-12-21",
                sesiones=[
                    _session(turns=60, input_tokens=250_000, output_tokens=20_000),
                    _session(turns=52, input_tokens=260_000, output_tokens=20_000),
                    _session(turns=60, input_tokens=250_000, output_tokens=20_000),
                    _session(turns=60, input_tokens=250_000, output_tokens=20_000),
                    _session(turns=60, input_tokens=250_000, output_tokens=20_000),
                    _session(turns=60, input_tokens=250_000, output_tokens=20_000),
                    _session(turns=60, input_tokens=250_000, output_tokens=20_000),
                ],
                integrados=[
                    {
                        "pr": 40,
                        "issue": 31,
                        "titulo": "Cámaras que siguen al jugador",
                        "resumen_usuario": "Ahora puedes hacer que la cámara siga a un personaje.",
                    },
                    {
                        "pr": 41,
                        "issue": 32,
                        "titulo": "Límites de cámara 2D",
                        "resumen_usuario": "Ahora puedes limitar hasta dónde se mueve la cámara en 2D.",
                    },
                ],
                necesita_humano=[
                    {
                        "issue": 33,
                        "titulo": "Zoom con la rueda",
                        "motivo": "No pasó las pruebas en Windows después de 2 intentos.",
                    }
                ],
                tareas_hechas=2,
            )

            path = write_diario(
                cfg,
                st,
                proximo="#34 Sacudida de cámara",
                usage={"gemini": 81, "claude": 28},
                unpromoted=2,
            )

            self.assertEqual(path, cfg.informes / "diario" / "2026-12-21.md")
            text = path.read_text(encoding="utf-8")

        self.assertTrue(text.startswith("🛰 Orbit Engine · resumen del 2026-12-21\n"))
        self.assertIn("✅ Integrado en develop (2)", text)
        self.assertIn(
            "• #31 Cámaras que siguen al jugador — Ahora puedes hacer que la cámara siga a un personaje.",
            text,
        )
        self.assertIn(
            "• #32 Límites de cámara 2D — Ahora puedes limitar hasta dónde se mueve la cámara en 2D.",
            text,
        )
        self.assertIn("⚠️ Necesita tu ayuda (1)", text)
        self.assertIn(
            "• #33 Zoom con la rueda — No pasó las pruebas en Windows después de 2 intentos.",
            text,
        )
        self.assertIn("⏭ Mañana: #34 Sacudida de cámara", text)
        self.assertIn(
            "📊 Consumo: 7 sesiones · 412 turnos · 1,9 M tokens · Gemini 81 % libre · Claude 28 % libre",
            text,
        )

    def test_diario_explains_empty_night(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            cfg = _make_cfg(Path(tmp))
            st = DayState(fecha="2026-12-21")

            path = write_diario(cfg, st)
            text = path.read_text(encoding="utf-8")

        self.assertIn("no se trabajó", text)
        self.assertIn("😴", text)

    def test_diario_explains_pause_and_limit(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            cfg = _make_cfg(Path(tmp))

            paused_state = DayState(
                fecha="2026-12-21",
                pausa="pausa activada por el archivo auto/PAUSA en develop",
            )
            paused_text = write_diario(cfg, paused_state).read_text(encoding="utf-8")
            self.assertIn("auto/PAUSA", paused_text)
            self.assertIn("no se trabajó", paused_text)

            limit_state = DayState(
                fecha="2026-12-22",
                sesiones=[_session()],
                limite="cuota de agy (gemini) al 18 %, por debajo de la reserva (20 %)",
            )
            limit_text = write_diario(cfg, limit_state).read_text(encoding="utf-8")
            self.assertIn("cuota de agy", limit_text)

    def test_diario_warns_unpromoted(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            cfg = _make_cfg(Path(tmp), max_sin_promocionar=5)
            st = DayState(fecha="2026-12-21", sesiones=[_session()])

            text_warn = write_diario(cfg, st, unpromoted=6).read_text(encoding="utf-8")
            self.assertIn("📦 develop tiene 6 cambios sin pasar a stage", text_warn)

            text_at_limit = write_diario(cfg, st, unpromoted=5).read_text(
                encoding="utf-8"
            )
            self.assertNotIn("sin pasar a stage", text_at_limit)

            text_ok = write_diario(cfg, st, unpromoted=3).read_text(encoding="utf-8")
            self.assertNotIn("sin pasar a stage", text_ok)

    def test_semanal_sums_seven_days(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            cfg = _make_cfg(Path(tmp))
            start = date(2026, 12, 14)
            # Save 8 consecutive days: 2026-12-14 (excluded) through 2026-12-21 (included).
            for offset in range(8):
                day_str = (start + timedelta(days=offset)).isoformat()
                save_day(
                    cfg.estado,
                    DayState(
                        fecha=day_str,
                        sesiones=[
                            _session(
                                issue=10 + offset,
                                turns=10,
                                input_tokens=50_000,
                                output_tokens=5_000,
                            ),
                            _session(
                                papel="revisor",
                                issue=10 + offset,
                                modelo="claude-opus-5-5-high",
                                turns=5,
                                input_tokens=20_000,
                                output_tokens=2_000,
                            ),
                        ],
                        integrados=[
                            {
                                "pr": 100 + offset,
                                "issue": 10 + offset,
                                "titulo": f"Cambio día {offset}",
                                "resumen_usuario": f"Ahora tienes la mejora {offset}.",
                            }
                        ],
                        tareas_hechas=1,
                    ),
                )

            progress = "Fase A: 5 de 8 · Fase B: 1 de 9 · Fase C: 0 de 8"
            path = write_semanal(cfg, "2026-12-21", progress)

            self.assertEqual(path, cfg.informes / "semanal.md")
            text = path.read_text(encoding="utf-8")

        self.assertIn("Integrado en develop (7)", text)
        self.assertIn("14 sesiones", text)
        self.assertIn("105 turnos", text)
        self.assertIn(progress, text)
        self.assertNotIn("Cambio día 0", text)
        self.assertIn("Cambio día 1", text)
        self.assertIn("Cambio día 7", text)

    def test_estado_working(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            cfg = _make_cfg(Path(tmp))
            st = DayState(
                fecha="2026-12-21",
                sesiones=[_session(turns=15)],
                integrados=[
                    {
                        "pr": 40,
                        "issue": 30,
                        "titulo": "Entrada configurable",
                        "resumen_usuario": "Ahora puedes cambiar las teclas.",
                    }
                ],
                necesita_humano=[
                    {
                        "issue": 29,
                        "titulo": "Mando USB",
                        "motivo": "Falló en macOS.",
                    }
                ],
                tareas_hechas=1,
                trabajando_en="#31 Cámaras",
            )

            path = write_estado(
                cfg,
                st,
                datetime(2026, 12, 21, 3, 15),
                "#32 Zoom",
                usage={"gemini": 85, "claude": 50},
            )

            self.assertEqual(path, cfg.informes / "estado.md")
            text = path.read_text(encoding="utf-8")

        self.assertTrue(text.startswith("🔧 Trabajando en #31"))
        self.assertIn("Hoy: 1 de 3 tareas", text)
        self.assertIn("Gemini 85 % libre", text)
        self.assertIn("Claude 50 % libre", text)
        self.assertIn("#30 Entrada configurable", text)
        self.assertIn("#29 Mando USB", text)
        self.assertIn("#32 Zoom", text)

    def test_estado_idle_and_paused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            cfg = _make_cfg(Path(tmp))
            st = DayState(
                fecha="2026-12-21",
                pausa="pausa activada por el archivo auto/PAUSA en develop",
            )

            path = write_estado(cfg, st, datetime(2026, 12, 21, 9, 0), "")
            text = path.read_text(encoding="utf-8")

        self.assertTrue(text.startswith("💤 En espera hasta las 02:00"))
        self.assertIn("Hoy: 0 de 3 tareas", text)
        self.assertIn("auto/PAUSA", text)

    def test_roadmap_progress(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            clon = Path(tmp)
            roadmap = clon / ROADMAP_REL
            roadmap.parent.mkdir(parents=True, exist_ok=True)
            roadmap.write_text(
                "\n".join(
                    [
                        "# Hoja de ruta",
                        "",
                        "## 3. Orden de trabajo y dependencias",
                        "",
                        "```text",
                        "Fase A (nivel 1)",
                        "  F1 Exportar",
                        "  F2 Audio",
                        "",
                        "Fase B (nivel 2)",
                        "  F9 Modelos 3D",
                        "```",
                        "",
                        "F1 depende del resto.",
                        "",
                        "## 4. Nivel 1",
                        "### F1. Exportar",
                        "### F2. Audio",
                        "",
                        "## 5. Nivel 2",
                        "### F9. Modelos 3D",
                    ]
                )
                + "\n",
                encoding="utf-8",
            )

            result = roadmap_progress(clon, ["feat(audio): música y efectos (F2) (#21)"])

        self.assertEqual(result, "Fase A: 1 de 2 · Fase B: 0 de 1")

    def test_roadmap_progress_reads_real_repo_roadmap(self) -> None:
        repo_root = Path(__file__).resolve().parents[2]
        result = roadmap_progress(
            repo_root,
            [
                "feat: game logic (F3) (#14)",
                "feat: several scenes (F4) (#15)",
                "feat: audio (F2) (#18)",
                "feat: models (F9) (#20)",
            ],
        )
        # The real roadmap changes every week (Godot review, new designs), so only check that
        # it parses; exact counts are covered by the temp-repo tests.
        self.assertRegex(result, r"^Fase A: \d+ de \d+ · Fase B: \d+ de \d+ · Fase C: \d+ de \d+$")

    def test_roadmap_progress_reads_git_develop_commits(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            clon = Path(tmp)
            roadmap = clon / ROADMAP_REL
            roadmap.parent.mkdir(parents=True, exist_ok=True)
            roadmap.write_text(
                "## 3. Orden\n\nFase A\n  F1 Exportar\n  F2 Audio\n\nFase B\n  F9 Modelos\n\n"
                "### F1. Exportar\n### F2. Audio\n### F9. Modelos\n",
                encoding="utf-8",
            )
            env = {
                "GIT_AUTHOR_NAME": "Test",
                "GIT_AUTHOR_EMAIL": "t@example.com",
                "GIT_COMMITTER_NAME": "Test",
                "GIT_COMMITTER_EMAIL": "t@example.com",
            }
            subprocess.run(
                ["git", "init", "-b", "develop"],
                cwd=clon,
                check=True,
                capture_output=True,
            )
            subprocess.run(["git", "add", "."], cwd=clon, check=True, capture_output=True)
            subprocess.run(
                ["git", "commit", "-m", "feat: audio (F2) (#18)"],
                cwd=clon,
                check=True,
                capture_output=True,
                env=env,
            )

            result = roadmap_progress(clon, [])

        self.assertEqual(result, "Fase A: 1 de 2 · Fase B: 0 de 1")

    def test_diario_published_as_issue(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            cfg = _make_cfg(Path(tmp))
            st = DayState(
                fecha="2026-12-21",
                sesiones=[_session(turns=20, input_tokens=40_000, output_tokens=5_000)],
                integrados=[
                    {
                        "pr": 40,
                        "issue": 31,
                        "titulo": "Cámaras que siguen al jugador",
                        "resumen_usuario": "Ahora puedes hacer que la cámara siga a un personaje.",
                    }
                ],
                tareas_hechas=1,
            )
            expected_body = write_diario(cfg, st).read_text(encoding="utf-8")

            runner = FakeRunner(
                [
                    (
                        ["gh", "issue", "create"],
                        CmdResult(0, "https://github.com/o/r/issues/99\n", "", False),
                    )
                ]
            )

            publish_diario(cfg, runner, st)

        self.assertEqual(len(runner.calls), 1)
        call = runner.calls[0]
        self.assertEqual(call[:3], ["gh", "issue", "create"])
        self.assertEqual(call[call.index("--title") + 1], "Resumen del 2026-12-21")
        self.assertEqual(call[call.index("--label") + 1], "resumen-diario")
        self.assertEqual(call[call.index("--body") + 1], expected_body)
        self.assertEqual(call[call.index("--repo") + 1], cfg.repo)

    def test_publish_diario_records_note_on_gh_error(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            cfg = _make_cfg(Path(tmp))
            st = DayState(fecha="2026-12-21")
            runner = FakeRunner(
                [(["gh", "issue", "create"], CmdResult(1, "", "HTTP 500", False))]
            )

            publish_diario(cfg, runner, st)

        self.assertEqual(len(st.notas), 1)
        self.assertIn("GitHub", st.notas[0])


class CliTests(unittest.TestCase):
    def _write_config(self, tmp: Path) -> Path:
        cfg_path = tmp / "config.toml"
        cfg_path.write_text(
            f'informes = "{(tmp / "informes").as_posix()}"\n'
            f'estado = "{(tmp / "estado").as_posix()}"\n'
            f'clon = "{(tmp / "repo").as_posix()}"\n'
            'repo = "FrancisCuarto/orbit-engine"\n',
            encoding="utf-8",
        )
        return cfg_path

    def test_cli_estado_prints_estado_file(self) -> None:
        from orbit_auto.__main__ import main

        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            cfg_path = self._write_config(tmp_path)
            estado_file = tmp_path / "informes" / "estado.md"
            estado_file.parent.mkdir(parents=True, exist_ok=True)
            estado_file.write_text("🔧 Trabajando en #31 Cámaras\n", encoding="utf-8")

            buf = io.StringIO()
            with redirect_stdout(buf):
                code = main(["--config", str(cfg_path), "estado"])

        self.assertEqual(code, 0)
        self.assertIn("🔧 Trabajando en #31 Cámaras", buf.getvalue())

    def test_cli_informes_regenerates_diario_and_semanal(self) -> None:
        from orbit_auto.__main__ import main

        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            cfg_path = self._write_config(tmp_path)
            save_day(
                tmp_path / "estado",
                DayState(
                    fecha="2026-12-21",
                    sesiones=[_session()],
                    integrados=[
                        {
                            "pr": 50,
                            "issue": 31,
                            "titulo": "Cámaras",
                            "resumen_usuario": "Ahora puedes seguir al jugador.",
                        }
                    ],
                    tareas_hechas=1,
                ),
            )
            runner = FakeRunner(
                [
                    (["agy", "usage"], CmdResult(1, "", "offline", False)),
                    (
                        ["gh", "api"],
                        CmdResult(0, json.dumps({"ahead_by": 2}), "", False),
                    ),
                ]
            )

            buf = io.StringIO()
            with redirect_stdout(buf):
                code = main(
                    ["--config", str(cfg_path), "informes"],
                    runner=runner,
                    now=lambda: datetime(2026, 12, 21, 8, 0),
                )

            diario_path = tmp_path / "informes" / "diario" / "2026-12-21.md"
            semanal_path = tmp_path / "informes" / "semanal.md"
            self.assertEqual(code, 0)
            self.assertTrue(diario_path.is_file())
            self.assertTrue(semanal_path.is_file())
            self.assertIn("Ahora puedes seguir al jugador.", diario_path.read_text(encoding="utf-8"))
            self.assertIn("Integrado en develop (1)", semanal_path.read_text(encoding="utf-8"))

    def test_cli_etiquetas_calls_ensure_labels(self) -> None:
        from orbit_auto.__main__ import main

        with tempfile.TemporaryDirectory() as tmp:
            cfg_path = self._write_config(Path(tmp))
            runner = FakeRunner(
                [(["gh", "label", "create"], CmdResult(0, "", "", False))]
            )

            buf = io.StringIO()
            with redirect_stdout(buf):
                code = main(["--config", str(cfg_path), "etiquetas"], runner=runner)

        self.assertEqual(code, 0)
        self.assertEqual(len(runner.calls), 4)

    def test_cli_prueba_modelos_prints_pendiente_and_exits_2(self) -> None:
        from orbit_auto.__main__ import main

        buf = io.StringIO()
        with redirect_stdout(buf):
            code = main(["prueba-modelos", "12", "gemini-4-neon-xhigh"])

        self.assertEqual(code, 2)
        self.assertIn("pendiente", buf.getvalue().lower())

    def test_cli_run_lazy_imports_pipeline(self) -> None:
        auto_dir = Path(__file__).resolve().parents[1]
        probe = subprocess.run(
            [
                sys.executable,
                "-c",
                (
                    "import sys; import orbit_auto.__main__ as cli; "
                    "rc = cli.main(['prueba-modelos']); "
                    "assert rc == 2, rc; "
                    "assert 'orbit_auto.pipeline' not in sys.modules"
                ),
            ],
            cwd=auto_dir,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(probe.returncode, 0, probe.stderr)

        import orbit_auto.__main__ as cli

        called: list[tuple[object, object, object]] = []
        fake_pipeline = types.ModuleType("orbit_auto.pipeline")

        def fake_run_day(cfg: object, runner: object, now: object) -> DayState:
            called.append((cfg, runner, now))
            return DayState(fecha="2026-12-21")

        fake_pipeline.run_day = fake_run_day  # type: ignore[attr-defined]

        with tempfile.TemporaryDirectory() as tmp:
            cfg_path = self._write_config(Path(tmp))
            runner = FakeRunner([])
            now_fn = lambda: datetime(2026, 12, 21, 3, 0)  # noqa: E731
            with mock.patch.dict(sys.modules, {"orbit_auto.pipeline": fake_pipeline}):
                code = cli.main(
                    ["--config", str(cfg_path), "run"],
                    runner=runner,
                    now=now_fn,
                )

        self.assertEqual(code, 0)
        self.assertEqual(len(called), 1)
        self.assertIs(called[0][1], runner)
        self.assertIs(called[0][2], now_fn)


if __name__ == "__main__":
    unittest.main()
