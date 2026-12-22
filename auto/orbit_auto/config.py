"""TOML configuration loader with defaults and path expansion."""

from __future__ import annotations

from dataclasses import dataclass
from datetime import time
from pathlib import Path
import re
import tomllib

_DEFAULT_CONFIG_PATH = "~/.config/orbit-auto/config.toml"
_DEFAULT_HORARIO = "02:00-07:00"
_DEFAULT_INFORMES = "~/.local/state/orbit-auto/informes"
_DEFAULT_CLON = "~/.local/share/orbit-auto/repo"
_DEFAULT_ESTADO = "~/.local/state/orbit-auto/estado"
_DEFAULT_REPO = "FrancisCuarto/orbit-engine"

_HORARIO_RE = re.compile(r"^(\d{2}):(\d{2})-(\d{2}):(\d{2})$")


@dataclass
class RoleConfig:
    """Engine, model, effort and optional fallback for an AI role."""

    motor: str
    modelo: str
    esfuerzo: str
    alternativa: RoleConfig | None = None


@dataclass
class Config:
    """Runtime configuration for the automatic development orchestrator."""

    horario_inicio: time
    horario_fin: time
    tareas_por_dia: int
    turnos_por_tarea: int
    turnos_revision: int
    planificador_por_dia: int
    minutos_por_sesion: int
    informes: Path
    clon: Path
    estado: Path
    planificador: RoleConfig
    trabajador: RoleConfig
    revisor: RoleConfig
    reserva_agy_gemini: int
    reserva_agy_claude: int
    sesiones_suscripcion_por_dia: int
    max_sin_promocionar: int
    repo: str
    # Keep working until the current feature's issues are all merged (ignores tareas_por_dia).
    hasta_funcionalidad: bool = False


def _default_claude_role() -> RoleConfig:
    return RoleConfig(
        motor="agy",
        modelo="claude-opus-5-5-high",
        esfuerzo="high",
        alternativa=RoleConfig(motor="claude", modelo="opus", esfuerzo="high"),
    )


def _default_trabajador_role() -> RoleConfig:
    return RoleConfig(
        motor="agy",
        modelo="gemini-4-neon-xhigh",
        esfuerzo="high",
        alternativa=None,
    )


def _copy_role(role: RoleConfig | None) -> RoleConfig | None:
    if role is None:
        return None
    return RoleConfig(
        motor=role.motor,
        modelo=role.modelo,
        esfuerzo=role.esfuerzo,
        alternativa=_copy_role(role.alternativa),
    )


def _parse_horario(raw: object) -> tuple[time, time]:
    if not isinstance(raw, str):
        raise ValueError(
            "El horario debe ser un texto con formato HH:MM-HH:MM (por ejemplo, 02:00-07:00)."
        )
    match = _HORARIO_RE.match(raw.strip())
    if not match:
        raise ValueError(
            f"El horario {raw!r} no es válido; usa el formato HH:MM-HH:MM (por ejemplo, 02:00-07:00)."
        )
    start_h, start_m, end_h, end_m = (int(group) for group in match.groups())
    try:
        start = time(start_h, start_m)
        end = time(end_h, end_m)
    except ValueError as exc:
        raise ValueError(f"El horario {raw!r} tiene una hora no válida.") from exc
    if start == end:  # start after end is fine: the window crosses midnight
        raise ValueError(
            f"El horario {raw!r} no es válido: la hora de inicio y la de fin son iguales."
        )
    return start, end


def _read_int(data: dict[str, object], key: str, default: int) -> int:
    value = data.get(key, default)
    if isinstance(value, bool) or not isinstance(value, int):
        raise ValueError(f"La clave {key!r} debe ser un número entero.")
    return value


def _read_str(data: dict[str, object], key: str, default: str) -> str:
    value = data.get(key, default)
    if not isinstance(value, str):
        raise ValueError(f"La clave {key!r} debe ser un texto.")
    return value


def _expand_path(data: dict[str, object], key: str, default: str) -> Path:
    return Path(_read_str(data, key, default)).expanduser()


def _parse_role(raw: object, default: RoleConfig, name: str) -> RoleConfig:
    if raw is None:
        copied = _copy_role(default)
        assert copied is not None
        return copied
    if not isinstance(raw, dict):
        raise ValueError(f"La sección [{name}] debe ser una tabla de configuración.")

    motor = _read_str(raw, "motor", default.motor)
    modelo = _read_str(raw, "modelo", default.modelo)
    esfuerzo = _read_str(raw, "esfuerzo", default.esfuerzo)

    if "alternativa" not in raw:
        alternativa = _copy_role(default.alternativa)
    else:
        raw_alt = raw["alternativa"]
        if raw_alt is False or raw_alt == "":
            alternativa = None
        elif isinstance(raw_alt, dict):
            if default.alternativa is not None:
                alt_default = default.alternativa
            else:
                if "motor" not in raw_alt or "modelo" not in raw_alt:
                    raise ValueError(
                        f"La alternativa de [{name}] debe indicar 'motor' y 'modelo'."
                    )
                alt_default = RoleConfig(
                    motor=_read_str(raw_alt, "motor", ""),
                    modelo=_read_str(raw_alt, "modelo", ""),
                    esfuerzo=esfuerzo,
                )
            alternativa = _parse_role(raw_alt, alt_default, f"{name}.alternativa")
        else:
            raise ValueError(
                f"La alternativa de [{name}] debe ser una tabla con 'motor' y 'modelo'."
            )

    return RoleConfig(
        motor=motor,
        modelo=modelo,
        esfuerzo=esfuerzo,
        alternativa=alternativa,
    )


def _require_claude(role: RoleConfig | None, name: str) -> None:
    """Deciding roles (planner, reviewer) and their fallbacks must be Claude models."""
    if role is None:
        return
    is_claude = role.motor == "claude" or (
        role.motor == "agy" and role.modelo.startswith("claude-"))
    if not is_claude:
        raise ValueError(
            f"[{name}] tiene que usar Claude (decide qué se construye y qué se integra), "
            f"no {role.motor}:{role.modelo}.")
    _require_claude(role.alternativa, f"{name}.alternativa")


def load_config(path: Path | None = None) -> Config:
    """Load configuration from a TOML file, applying defaults for missing files or keys."""
    target = (
        Path(_DEFAULT_CONFIG_PATH).expanduser()
        if path is None
        else Path(path).expanduser()
    )
    if target.is_file():
        with target.open("rb") as handle:
            data: dict[str, object] = tomllib.load(handle)
    else:
        data = {}

    horario_inicio, horario_fin = _parse_horario(data.get("horario", _DEFAULT_HORARIO))

    cfg = Config(
        horario_inicio=horario_inicio,
        horario_fin=horario_fin,
        tareas_por_dia=_read_int(data, "tareas_por_dia", 3),
        turnos_por_tarea=_read_int(data, "turnos_por_tarea", 80),
        turnos_revision=_read_int(data, "turnos_revision", 25),
        planificador_por_dia=_read_int(data, "planificador_por_dia", 1),
        minutos_por_sesion=_read_int(data, "minutos_por_sesion", 90),
        informes=_expand_path(data, "informes", _DEFAULT_INFORMES),
        clon=_expand_path(data, "clon", _DEFAULT_CLON),
        estado=_expand_path(data, "estado", _DEFAULT_ESTADO),
        planificador=_parse_role(
            data.get("planificador"), _default_claude_role(), "planificador"
        ),
        trabajador=_parse_role(
            data.get("trabajador"), _default_trabajador_role(), "trabajador"
        ),
        revisor=_parse_role(data.get("revisor"), _default_claude_role(), "revisor"),
        reserva_agy_gemini=_read_int(data, "reserva_agy_gemini", 20),
        reserva_agy_claude=_read_int(data, "reserva_agy_claude", 40),
        sesiones_suscripcion_por_dia=_read_int(data, "sesiones_suscripcion_por_dia", 4),
        max_sin_promocionar=_read_int(data, "max_sin_promocionar", 5),
        repo=_read_str(data, "repo", _DEFAULT_REPO),
        hasta_funcionalidad=bool(data.get("hasta_funcionalidad", False)),
    )
    _require_claude(cfg.planificador, "planificador")
    _require_claude(cfg.revisor, "revisor")
    return cfg
