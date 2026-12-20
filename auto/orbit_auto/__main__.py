"""Command-line interface for orbit_auto."""

from __future__ import annotations

import argparse
from collections.abc import Callable
from datetime import datetime
from pathlib import Path
import sys

from orbit_auto import gh
from orbit_auto.config import Config, load_config
from orbit_auto.quota import read_agy_usage
from orbit_auto.reports import roadmap_progress, write_diario, write_semanal
from orbit_auto.runner import Runner
from orbit_auto.state import AlreadyRunning, load_day


def _build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="python3 -m orbit_auto",
        description="Orquestador nocturno de desarrollo automático para Orbit Engine.",
    )
    parser.add_argument(
        "--config",
        type=Path,
        default=None,
        help="Ruta al archivo config.toml (por defecto ~/.config/orbit-auto/config.toml).",
    )

    subparsers = parser.add_subparsers(dest="command", required=True)

    def _add_config_override(sub: argparse.ArgumentParser) -> None:
        sub.add_argument(
            "--config",
            type=Path,
            default=argparse.SUPPRESS,
            help="Ruta al archivo config.toml.",
        )

    p_run = subparsers.add_parser("run", help="Ejecuta la jornada automática.")
    _add_config_override(p_run)

    p_informes = subparsers.add_parser(
        "informes",
        help="Regenera el informe diario y semanal de hoy sin usar IA.",
    )
    _add_config_override(p_informes)

    p_estado = subparsers.add_parser(
        "estado",
        help="Muestra el contenido actual de estado.md.",
    )
    _add_config_override(p_estado)

    p_etiquetas = subparsers.add_parser(
        "etiquetas",
        help="Crea o actualiza las etiquetas necesarias en GitHub.",
    )
    _add_config_override(p_etiquetas)

    p_prueba = subparsers.add_parser(
        "prueba-modelos",
        help="Compara modelos candidatos sobre un issue (pendiente).",
    )
    _add_config_override(p_prueba)
    p_prueba.add_argument("issue", nargs="?", help="Número de issue de prueba.")
    p_prueba.add_argument("modelos", nargs="*", help="Modelos candidatos a evaluar.")

    return parser


def _cmd_run(cfg: Config, runner: Runner, now_fn: Callable[[], datetime]) -> int:
    from orbit_auto.pipeline import run_day

    try:
        run_day(cfg, runner, now_fn)
    except AlreadyRunning:
        print(
            "Ya hay otra ejecución de orbit-auto en marcha; saliendo sin cambios.",
            file=sys.stderr,
        )
    return 0


def _cmd_informes(cfg: Config, runner: Runner, now_fn: Callable[[], datetime]) -> int:
    hoy = now_fn().date().isoformat()
    st = load_day(cfg.estado, hoy)
    usage = read_agy_usage(runner)
    try:
        unpromoted: int | None = gh.unpromoted_count(runner, cfg.repo)
    except gh.GhError:
        unpromoted = None

    diario_path = write_diario(cfg, st, usage=usage, unpromoted=unpromoted)
    progress = roadmap_progress(cfg.clon, [])
    semanal_path = write_semanal(cfg, hoy, progress)
    print(f"Diario actualizado: {diario_path}")
    print(f"Semanal actualizado: {semanal_path}")
    return 0


def _cmd_estado(cfg: Config) -> int:
    estado_path = Path(cfg.informes) / "estado.md"
    if not estado_path.is_file():
        print(
            "😴 Todavía no hay estado guardado: el desarrollo automático aún no ha trabajado."
        )
        return 0

    text = estado_path.read_text(encoding="utf-8")
    print(text, end="" if text.endswith("\n") else "\n")
    return 0


def _cmd_etiquetas(cfg: Config, runner: Runner) -> int:
    try:
        gh.ensure_labels(runner, cfg.repo)
    except gh.GhError as exc:
        print(f"Error al comprobar las etiquetas en {cfg.repo}: {exc}", file=sys.stderr)
        return 1
    print(f"Etiquetas comprobadas en {cfg.repo}.")
    return 0


def _cmd_prueba_modelos() -> int:
    print("pendiente")
    return 2


def main(
    argv: list[str] | None = None,
    *,
    runner: Runner | None = None,
    now: Callable[[], datetime] | None = None,
) -> int:
    """Parse CLI arguments and dispatch to the selected subcommand."""
    args = _build_parser().parse_args(argv)

    if args.command == "prueba-modelos":
        return _cmd_prueba_modelos()

    cfg = load_config(args.config)
    active_runner = runner if runner is not None else Runner()
    now_fn = now if now is not None else datetime.now

    if args.command == "run":
        return _cmd_run(cfg, active_runner, now_fn)
    if args.command == "informes":
        return _cmd_informes(cfg, active_runner, now_fn)
    if args.command == "estado":
        return _cmd_estado(cfg)
    if args.command == "etiquetas":
        return _cmd_etiquetas(cfg, active_runner)

    return 2


if __name__ == "__main__":
    raise SystemExit(main())
