"""Quota checks for agy pools and Claude subscription daily caps."""

from __future__ import annotations

import re

from orbit_auto.config import Config, RoleConfig
from orbit_auto.runner import Runner

_USAGE_TIMEOUT_SECONDS = 30
_PERCENT_RE = re.compile(r"(\d+)(?:\.\d+)?\s*%")


def _pool_from_usage_label(label: str) -> str | None:
    lowered = label.lower()
    if "gemini" in lowered:
        return "gemini"
    if "claude" in lowered or "gpt" in lowered:
        return "claude"
    return None


def _family_of(role: RoleConfig) -> str:
    if role.motor == "claude":
        return "claude"
    return pool_for(role.modelo)


def read_agy_usage(runner: Runner) -> dict[str, int] | None:
    """Query `agy usage` and return minimum remaining percent per pool."""
    try:
        res = runner.run(["agy", "usage"], timeout=_USAGE_TIMEOUT_SECONDS)
    except OSError:
        return None
    if res.code != 0 or res.timed_out:
        return None

    pools: dict[str, int] = {}
    for raw_line in res.stdout.splitlines():
        line = raw_line.strip()
        if not line:
            continue
        columns = [col.strip() for col in raw_line.split("\t")]
        if len(columns) < 2:
            continue
        pool = _pool_from_usage_label(columns[0])
        if pool is None:
            continue

        pct: int | None = None
        for col in columns[1:]:
            match = _PERCENT_RE.search(col)
            if match:
                pct = int(match.group(1))
                break
        if pct is None:
            continue

        if pool in pools:
            pools[pool] = min(pools[pool], pct)
        else:
            pools[pool] = pct

    return pools if pools else None


def pool_for(modelo: str) -> str:
    """Return the agy quota pool ('claude' or 'gemini') for a model identifier."""
    lowered = modelo.lower()
    if lowered.startswith(("claude-", "gpt-")):
        return "claude"
    return "gemini"


def can_launch(
    role: RoleConfig,
    cfg: Config,
    usage: dict[str, int] | None,
    subs_used_today: int = 0,
) -> tuple[bool, str]:
    """Check whether a role can be launched within reserves and daily caps."""
    if role.motor == "claude":
        if subs_used_today < cfg.sesiones_suscripcion_por_dia:
            return True, ""
        return (
            False,
            f"tope diario de suscripción de Claude alcanzado ({subs_used_today}/{cfg.sesiones_suscripcion_por_dia})",
        )

    if role.motor == "agy":
        if usage is None:
            return False, "no se pudo leer la cuota de agy"
        pool = pool_for(role.modelo)
        if pool not in usage:
            return False, f"no se pudo leer la cuota de agy ({pool})"
        remaining = usage[pool]
        reserve = cfg.reserva_agy_claude if pool == "claude" else cfg.reserva_agy_gemini
        if remaining < reserve:
            return (
                False,
                f"cuota de agy ({pool}) al {remaining} %, por debajo de la reserva ({reserve} %)",
            )
        if remaining <= 0:
            return False, f"cuota de agy ({pool}) agotada ({remaining} %)"
        return True, ""

    return False, f"motor de IA desconocido: {role.motor}"


def pick_role(
    role: RoleConfig,
    cfg: Config,
    usage: dict[str, int] | None,
    subs_used_today: int = 0,
) -> tuple[RoleConfig | None, str]:
    """Pick role or a same-family fallback that can launch, or return a reason."""
    ok, primary_reason = can_launch(role, cfg, usage, subs_used_today)
    if ok:
        return role, ""

    primary_family = _family_of(role)
    reasons = [primary_reason]
    seen: set[int] = {id(role)}
    candidate = role.alternativa

    while candidate is not None and id(candidate) not in seen:
        seen.add(id(candidate))
        if _family_of(candidate) != primary_family:
            reasons.append(
                f"alternativa {candidate.modelo} descartada por pertenecer a otra familia"
            )
            candidate = candidate.alternativa
            continue

        alt_ok, alt_reason = can_launch(candidate, cfg, usage, subs_used_today)
        if alt_ok:
            return candidate, ""
        reasons.append(alt_reason)
        candidate = candidate.alternativa

    return None, "; ".join(reason for reason in reasons if reason)
