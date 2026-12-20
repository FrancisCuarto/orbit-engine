"""Tests for daily state persistence, work window, run lock, and streaks."""

from __future__ import annotations

from datetime import datetime
from pathlib import Path
import tempfile
import unittest
from dataclasses import replace
from datetime import time

from orbit_auto.config import load_config
from orbit_auto.state import (
    AlreadyRunning,
    DayState,
    RunLock,
    SessionRecord,
    consecutive_needs_human,
    in_window,
    load_day,
    save_day,
)


class StateTests(unittest.TestCase):
    def test_window(self) -> None:
        cfg = load_config(Path("/nonexistent"))

        self.assertTrue(in_window(datetime(2026, 12, 20, 2, 0), cfg))
        self.assertTrue(in_window(datetime(2026, 12, 20, 5, 30), cfg))
        self.assertFalse(in_window(datetime(2026, 12, 20, 7, 0), cfg))
        self.assertFalse(in_window(datetime(2026, 12, 20, 1, 59), cfg))

    def test_window_across_midnight(self) -> None:
        cfg = replace(load_config(Path("/nonexistent")), horario_inicio=time(19, 0),
                      horario_fin=time(7, 0))
        self.assertTrue(in_window(datetime(2026, 12, 20, 23, 30), cfg))
        self.assertTrue(in_window(datetime(2026, 12, 21, 3, 0), cfg))
        self.assertFalse(in_window(datetime(2026, 12, 21, 7, 0), cfg))
        self.assertFalse(in_window(datetime(2026, 12, 21, 12, 0), cfg))

    def test_day_roundtrip(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            state_dir = Path(tmp)

            empty = load_day(state_dir, "2026-12-20")
            self.assertEqual(empty, DayState(fecha="2026-12-20"))

            original = DayState(
                fecha="2026-12-20",
                sesiones=[
                    SessionRecord(
                        papel="trabajador",
                        issue=31,
                        modelo="gemini-4-neon-xhigh",
                        ok=True,
                        turns=12,
                        input_tokens=42000,
                        output_tokens=1500,
                        seconds=184.5,
                    ),
                    SessionRecord(
                        papel="revisor",
                        issue=31,
                        modelo="opus",
                        ok=True,
                        turns=4,
                        input_tokens=18000,
                        output_tokens=400,
                        seconds=32.1,
                    ),
                ],
                integrados=[
                    {
                        "pr": 42,
                        "issue": 31,
                        "titulo": "Cámaras que siguen al jugador",
                        "resumen_usuario": "Ahora puedes hacer que la cámara siga a un personaje.",
                    }
                ],
                necesita_humano=[
                    {
                        "issue": 33,
                        "titulo": "Zoom con la rueda",
                        "motivo": "Falló en Windows tras 2 intentos.",
                    }
                ],
                abiertos=[{"pr": 43, "motivo": "esperando revisión de Claude"}],
                tareas_hechas=1,
                planificador_usado=1,
                godot_hecho=True,
                limite="",
                pausa="",
                trabajando_en="#34 Sacudida de cámara",
                notas=["nota de prueba"],
                eventos=["integrado", "humano"],
                sesiones_suscripcion=1,
            )

            save_day(state_dir, original)
            loaded = load_day(state_dir, "2026-12-20")

        self.assertEqual(loaded, original)
        self.assertIsInstance(loaded.sesiones[0], SessionRecord)
        self.assertEqual(loaded.sesiones_suscripcion, 1)

    def test_lock_second_holder_fails(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            lock_path = Path(tmp) / "orbit-auto.lock"

            with RunLock(lock_path):
                with self.assertRaises(AlreadyRunning):
                    with RunLock(lock_path):
                        pass

            # Lock must be reusable once the first holder exits.
            with RunLock(lock_path):
                pass

    def test_consecutive_needs_human(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            state_dir = Path(tmp)
            save_day(
                state_dir,
                DayState(fecha="2026-12-19", eventos=["humano", "humano"]),
            )
            save_day(
                state_dir,
                DayState(fecha="2026-12-20", eventos=["humano"]),
            )
            self.assertEqual(consecutive_needs_human(state_dir, "2026-12-20"), 3)

            # An integrated item after the first breaks the streak to 1.
            save_day(
                state_dir,
                DayState(fecha="2026-12-19", eventos=["humano", "integrado"]),
            )
            save_day(
                state_dir,
                DayState(fecha="2026-12-20", eventos=["humano"]),
            )
            self.assertEqual(consecutive_needs_human(state_dir, "2026-12-20"), 1)

            # Also verify breaking within the same day.
            save_day(
                state_dir,
                DayState(
                    fecha="2026-12-20",
                    eventos=["humano", "integrado", "humano"],
                ),
            )
            self.assertEqual(consecutive_needs_human(state_dir, "2026-12-20"), 1)

    def test_consecutive_needs_human_ignores_future_and_empty_days(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            state_dir = Path(tmp)
            save_day(state_dir, DayState(fecha="2026-12-18", eventos=["humano"]))
            save_day(state_dir, DayState(fecha="2026-12-19", eventos=[]))
            save_day(state_dir, DayState(fecha="2026-12-20", eventos=["humano"]))
            save_day(state_dir, DayState(fecha="2026-12-21", eventos=["integrado"]))

            self.assertEqual(consecutive_needs_human(state_dir, "2026-12-20"), 2)


if __name__ == "__main__":
    unittest.main()
