"""Daily state persistence, work window checks, run lock, and failure streaks."""

from __future__ import annotations

from dataclasses import asdict, dataclass, field
from datetime import datetime
import errno
import fcntl
import json
import os
from pathlib import Path
import re
import tempfile
from types import TracebackType
from typing import IO

from orbit_auto.config import Config

_DATE_STEM_RE = re.compile(r"^\d{4}-\d{2}-\d{2}$")


class AlreadyRunning(Exception):
    """Raised when another orchestrator process already holds the run lock."""


@dataclass
class SessionRecord:
    """Summary metrics recorded for one completed AI session."""

    papel: str
    issue: int | None
    modelo: str
    ok: bool
    turns: int
    input_tokens: int
    output_tokens: int
    seconds: float


@dataclass
class DayState:
    """Persistent daily state of the automatic development orchestrator."""

    fecha: str
    sesiones: list[SessionRecord] = field(default_factory=list)
    integrados: list[dict] = field(default_factory=list)
    necesita_humano: list[dict] = field(default_factory=list)
    abiertos: list[dict] = field(default_factory=list)
    tareas_hechas: int = 0
    planificador_usado: int = 0
    godot_hecho: bool = False
    limite: str = ""
    pausa: str = ""
    trabajando_en: str = ""
    notas: list[str] = field(default_factory=list)
    eventos: list[str] = field(default_factory=list)
    sesiones_suscripcion: int = 0
    funcionalidad: str = ""  # feature whose issues were last created


def _day_file(dir: Path, fecha: str) -> Path:
    return Path(dir) / f"{fecha}.json"


def _session_from_dict(raw: dict) -> SessionRecord:
    return SessionRecord(
        papel=str(raw.get("papel", "")),
        issue=raw.get("issue"),
        modelo=str(raw.get("modelo", "")),
        ok=bool(raw.get("ok", False)),
        turns=int(raw.get("turns", 0)),
        input_tokens=int(raw.get("input_tokens", 0)),
        output_tokens=int(raw.get("output_tokens", 0)),
        seconds=float(raw.get("seconds", 0.0)),
    )


def load_day(dir: Path, fecha: str) -> DayState:
    """Load persisted DayState for fecha, or return an empty state if absent."""
    path = _day_file(dir, fecha)
    if not path.is_file():
        return DayState(fecha=fecha)

    data = json.loads(path.read_text(encoding="utf-8"))
    raw_sessions = data.get("sesiones", [])
    sessions = [
        _session_from_dict(item) for item in raw_sessions if isinstance(item, dict)
    ]

    return DayState(
        fecha=str(data.get("fecha", fecha)),
        sesiones=sessions,
        integrados=list(data.get("integrados", [])),
        necesita_humano=list(data.get("necesita_humano", [])),
        abiertos=list(data.get("abiertos", [])),
        tareas_hechas=int(data.get("tareas_hechas", 0)),
        planificador_usado=int(data.get("planificador_usado", 0)),
        godot_hecho=bool(data.get("godot_hecho", False)),
        limite=str(data.get("limite", "")),
        pausa=str(data.get("pausa", "")),
        trabajando_en=str(data.get("trabajando_en", "")),
        notas=list(data.get("notas", [])),
        eventos=list(data.get("eventos", [])),
        funcionalidad=str(data.get("funcionalidad", "")),
        sesiones_suscripcion=int(data.get("sesiones_suscripcion", 0)),
    )


def save_day(dir: Path, st: DayState) -> None:
    """Persist DayState atomically via a temporary file and os.replace."""
    target_dir = Path(dir)
    target_dir.mkdir(parents=True, exist_ok=True)
    target = _day_file(target_dir, st.fecha)

    payload = json.dumps(asdict(st), ensure_ascii=False, indent=2) + "\n"
    tmp_path: Path | None = None
    try:
        with tempfile.NamedTemporaryFile(
            mode="w",
            encoding="utf-8",
            dir=target_dir,
            prefix=f".{st.fecha}.",
            suffix=".tmp",
            delete=False,
        ) as handle:
            tmp_path = Path(handle.name)
            handle.write(payload)
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(tmp_path, target)
    except BaseException:
        if tmp_path is not None and tmp_path.exists():
            tmp_path.unlink(missing_ok=True)
        raise


def in_window(now: datetime, cfg: Config) -> bool:
    """Return True when now falls within [cfg.horario_inicio, cfg.horario_fin), which may cross midnight."""
    current = now.time().replace(tzinfo=None)
    start, end = cfg.horario_inicio, cfg.horario_fin
    if start <= end:
        return start <= current < end
    return current >= start or current < end  # the window crosses midnight


class RunLock:
    """Non-blocking file lock context manager backed by fcntl.flock."""

    def __init__(self, path: Path) -> None:
        self.path = Path(path)
        self._fp: IO[str] | None = None

    def __enter__(self) -> RunLock:
        self.path.parent.mkdir(parents=True, exist_ok=True)
        fp = self.path.open("a+", encoding="utf-8")
        try:
            fcntl.flock(fp.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError as exc:
            fp.close()
            if isinstance(exc, BlockingIOError) or exc.errno in (
                errno.EACCES,
                errno.EAGAIN,
            ):
                raise AlreadyRunning(
                    f"ya hay otra ejecución en marcha ({self.path})"
                ) from exc
            raise
        fp.seek(0)
        fp.truncate()
        fp.write(f"{os.getpid()}\n")
        fp.flush()
        self._fp = fp
        return self

    def __exit__(
        self,
        exc_type: type[BaseException] | None,
        exc: BaseException | None,
        tb: TracebackType | None,
    ) -> None:
        if self._fp is not None:
            try:
                fcntl.flock(self._fp.fileno(), fcntl.LOCK_UN)
            finally:
                self._fp.close()
                self._fp = None


def consecutive_needs_human(dir: Path, today: str) -> int:
    """Count trailing 'humano' events across saved days up to today inclusive."""
    state_dir = Path(dir)
    if not state_dir.is_dir():
        return 0

    dates = sorted(
        (
            entry.stem
            for entry in state_dir.iterdir()
            if entry.is_file()
            and entry.suffix == ".json"
            and _DATE_STEM_RE.match(entry.stem)
            and entry.stem <= today
        ),
        reverse=True,
    )

    streak = 0
    for fecha in dates:
        day = load_day(state_dir, fecha)
        for event in reversed(day.eventos):
            if event == "humano":
                streak += 1
            elif event in ("integrado", "pausa"):
                return streak
    return streak
