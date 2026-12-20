"""Plain-text report generation (status, daily, weekly) and GitHub backup publishing."""

from __future__ import annotations

from datetime import date, datetime, timedelta
import os
from pathlib import Path
import re
import subprocess
import tempfile

from orbit_auto import gh
from orbit_auto.config import Config
from orbit_auto.runner import Runner
from orbit_auto.state import DayState, SessionRecord, load_day

_ROADMAP_PATH = Path("docs/superpowers/specs/2026-12-18-godot-parity-roadmap.md")
_FEATURE_HEADING_RE = re.compile(r"^\s*###\s+(F\d+)\b", re.IGNORECASE)
_SECTION_3_RE = re.compile(r"^\s*##\s+3\b")
_LEVEL2_HEADING_RE = re.compile(r"^\s*##\s+")
_PHASE_LINE_RE = re.compile(
    r"^\s*(?:[-*]\s+)?(?:#+\s+)?(Fase\s+[A-Za-z0-9]+)\b(.*)$",
    re.IGNORECASE,
)
_FEATURE_ID_RE = re.compile(r"\b(F\d+)\b")
_PR_FEATURE_RE = re.compile(r"\((F\d+)\)", re.IGNORECASE)
_GIT_LOG_TIMEOUT_SECONDS = 15


def _write_atomic(path: Path, content: str) -> Path:
    target = Path(path)
    target.parent.mkdir(parents=True, exist_ok=True)
    text = content if content.endswith("\n") else f"{content}\n"
    tmp_path: Path | None = None
    try:
        with tempfile.NamedTemporaryFile(
            mode="w",
            encoding="utf-8",
            dir=target.parent,
            prefix=f".{target.name}.",
            suffix=".tmp",
            delete=False,
        ) as handle:
            tmp_path = Path(handle.name)
            handle.write(text)
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(tmp_path, target)
    except BaseException:
        if tmp_path is not None and tmp_path.exists():
            tmp_path.unlink(missing_ok=True)
        raise
    return target


def _plural(count: int, singular: str, plural: str) -> str:
    return f"{count} {singular if count == 1 else plural}"


def _format_tokens(total: int) -> str:
    if total >= 1_000_000:
        formatted = f"{total / 1_000_000:.1f}".replace(".", ",")
        if formatted.endswith(",0"):
            formatted = formatted[:-2]
        return f"{formatted} M tokens"
    if total >= 1_000:
        formatted = f"{total / 1_000:.1f}".replace(".", ",")
        if formatted.endswith(",0"):
            formatted = formatted[:-2]
        return f"{formatted} k tokens"
    return f"{total} tokens"


def _format_quota_parts(usage: dict[str, int] | None) -> list[str]:
    if not usage:
        return []
    parts: list[str] = []
    if "gemini" in usage:
        parts.append(f"Gemini {usage['gemini']} % libre")
    if "claude" in usage:
        parts.append(f"Claude {usage['claude']} % libre")
    return parts


def _format_integrado(item: dict) -> str:
    issue = item.get("issue")
    pr = item.get("pr")
    titulo = str(item.get("titulo") or "").strip()
    resumen = str(item.get("resumen_usuario") or "").strip()

    if issue is not None:
        head = f"#{issue} {titulo}".strip()
    elif pr is not None:
        head = f"PR #{pr} {titulo}".strip()
    else:
        head = titulo

    if resumen:
        return f"• {head} — {resumen}" if head else f"• {resumen}"
    return f"• {head}" if head else "• Cambio integrado"


def _format_necesita_humano(item: dict) -> str:
    issue = item.get("issue")
    titulo = str(item.get("titulo") or "").strip()
    motivo = str(item.get("motivo") or "").strip()

    head = f"#{issue} {titulo}".strip() if issue is not None else titulo
    if motivo:
        return f"• {head} — {motivo}" if head else f"• {motivo}"
    return f"• {head}" if head else "• Tarea pendiente de revisión humana"


def _format_abierto(item: dict) -> str:
    pr = item.get("pr")
    issue = item.get("issue")
    titulo = str(item.get("titulo") or "").strip()
    motivo = str(item.get("motivo") or "").strip()

    if pr is not None:
        head = f"PR #{pr} {titulo}".strip()
    elif issue is not None:
        head = f"#{issue} {titulo}".strip()
    else:
        head = titulo

    if motivo:
        return f"• {head} — {motivo}" if head else f"• {motivo}"
    return f"• {head}" if head else "• PR abierto"


def _format_consumo(
    cfg: Config,
    sesiones: list[SessionRecord],
    usage: dict[str, int] | None = None,
    *,
    sesiones_suscripcion: int = 0,
) -> str:
    n_sessions = len(sesiones)
    n_turns = sum(session.turns for session in sesiones)
    total_tokens = sum(
        session.input_tokens + session.output_tokens for session in sesiones
    )
    parts = [
        _plural(n_sessions, "sesión", "sesiones"),
        _plural(n_turns, "turno", "turnos"),
        _format_tokens(total_tokens),
    ]
    if sesiones_suscripcion > 0:
        parts.append(
            f"suscripción Claude {sesiones_suscripcion}/{cfg.sesiones_suscripcion_por_dia}"
        )
    parts.extend(_format_quota_parts(usage))
    return " · ".join(parts)


def _format_diario(
    cfg: Config,
    st: DayState,
    proximo: str = "",
    usage: dict[str, int] | None = None,
    unpromoted: int | None = None,
) -> str:
    lines: list[str] = [f"🛰 Orbit Engine · resumen del {st.fecha}", ""]

    had_activity = bool(
        st.sesiones or st.integrados or st.necesita_humano or st.abiertos
    )
    notes_shown_in_empty = False

    if not had_activity:
        if st.pausa:
            reason = st.pausa.rstrip(".")
            lines.append(f"⏸ Esta noche no se trabajó: {reason}.")
        elif st.limite:
            reason = st.limite.rstrip(".")
            lines.append(f"🛑 Esta noche no se trabajó: {reason}.")
        elif st.notas:
            reason = "; ".join(note.rstrip(".") for note in st.notas)
            lines.append(f"😴 Esta noche no se trabajó: {reason}.")
            notes_shown_in_empty = True
        else:
            lines.append(
                "😴 Esta noche no se trabajó: el PC estaba apagado o fuera de horario."
            )
    else:
        if st.pausa:
            lines.append(f"⏸ En pausa: {st.pausa}")
        if st.limite:
            lines.append(f"🛑 Parada por límite: {st.limite}")

    if st.integrados:
        lines.append(f"✅ Integrado en develop ({len(st.integrados)})")
        for item in st.integrados:
            lines.append(_format_integrado(item))

    if st.abiertos:
        lines.append(f"⏳ Quedaron abiertos ({len(st.abiertos)})")
        for item in st.abiertos:
            lines.append(_format_abierto(item))

    if st.necesita_humano:
        lines.append(f"⚠️ Necesita tu ayuda ({len(st.necesita_humano)})")
        for item in st.necesita_humano:
            lines.append(_format_necesita_humano(item))

    if st.notas and not notes_shown_in_empty:
        lines.append("📝 Notas")
        for note in st.notas:
            lines.append(f"• {note}")

    if proximo:
        lines.append(f"⏭ Mañana: {proximo}")

    lines.append(
        "📊 Consumo: "
        + _format_consumo(
            cfg,
            st.sesiones,
            usage,
            sesiones_suscripcion=st.sesiones_suscripcion,
        )
    )

    if unpromoted is not None and unpromoted > cfg.max_sin_promocionar:
        changes = _plural(unpromoted, "cambio", "cambios")
        lines.append(
            f"📦 develop tiene {changes} sin pasar a stage: revísalos cuando puedas."
        )

    return "\n".join(lines) + "\n"


def write_estado(
    cfg: Config,
    st: DayState,
    now: datetime,
    proximo: str = "",
    usage: dict[str, int] | None = None,
) -> Path:
    """Write the live status report to informes/estado.md."""
    lines: list[str] = []
    if st.trabajando_en:
        lines.append(f"🔧 Trabajando en {st.trabajando_en}")
    else:
        start_str = cfg.horario_inicio.strftime("%H:%M")
        lines.append(f"💤 En espera hasta las {start_str}")

    lines.append(f"Hoy: {st.tareas_hechas} de {cfg.tareas_por_dia} tareas")
    lines.append(f"Actualizado: {now.strftime('%Y-%m-%d %H:%M')}")

    quota_parts = _format_quota_parts(usage)
    if st.sesiones_suscripcion > 0:
        quota_parts.append(
            f"suscripción Claude {st.sesiones_suscripcion}/{cfg.sesiones_suscripcion_por_dia}"
        )
    if quota_parts:
        lines.append(f"📊 Cuota: {' · '.join(quota_parts)}")

    if st.pausa:
        lines.append(f"⏸ En pausa: {st.pausa}")
    if st.limite:
        lines.append(f"🛑 Límite: {st.limite}")

    if st.integrados:
        lines.append(f"✅ Integrado en develop ({len(st.integrados)})")
        for item in st.integrados:
            lines.append(_format_integrado(item))

    if st.abiertos:
        lines.append(f"⏳ Quedaron abiertos ({len(st.abiertos)})")
        for item in st.abiertos:
            lines.append(_format_abierto(item))

    if st.necesita_humano:
        lines.append(f"⚠️ Necesita tu ayuda ({len(st.necesita_humano)})")
        for item in st.necesita_humano:
            lines.append(_format_necesita_humano(item))

    if proximo:
        lines.append(f"⏭ Siguiente: {proximo}")

    return _write_atomic(Path(cfg.informes) / "estado.md", "\n".join(lines))


def write_diario(
    cfg: Config,
    st: DayState,
    proximo: str = "",
    usage: dict[str, int] | None = None,
    unpromoted: int | None = None,
) -> Path:
    """Write the daily report to informes/diario/<fecha>.md."""
    content = _format_diario(
        cfg,
        st,
        proximo=proximo,
        usage=usage,
        unpromoted=unpromoted,
    )
    target = Path(cfg.informes) / "diario" / f"{st.fecha}.md"
    return _write_atomic(target, content)


def write_semanal(
    cfg: Config,
    hoy: str,
    roadmap_progress: str = "",
) -> Path:
    """Aggregate the last 7 days of saved DayState into informes/semanal.md."""
    end_date = date.fromisoformat(hoy)
    start_date = end_date - timedelta(days=6)
    state_dir = Path(cfg.estado)

    days: list[DayState] = []
    for offset in range(7):
        day_str = (start_date + timedelta(days=offset)).isoformat()
        if (state_dir / f"{day_str}.json").is_file():
            days.append(load_day(state_dir, day_str))

    all_sessions = [session for day in days for session in day.sesiones]
    all_integrados = [item for day in days for item in day.integrados]
    all_necesita_humano = [item for day in days for item in day.necesita_humano]
    total_tareas = sum(day.tareas_hechas for day in days)
    total_subs = sum(day.sesiones_suscripcion for day in days)

    lines: list[str] = [
        f"🛰 Orbit Engine · resumen semanal ({start_date.isoformat()} al {hoy})",
        "",
    ]

    if roadmap_progress:
        lines.append(f"🗺 Avance en la hoja de ruta: {roadmap_progress}")

    if not all_sessions and not all_integrados and not all_necesita_humano:
        lines.append("😴 Esta semana no hubo actividad.")

    if all_integrados:
        lines.append(f"✅ Integrado en develop ({len(all_integrados)})")
        for item in all_integrados:
            lines.append(_format_integrado(item))

    if all_necesita_humano:
        lines.append(f"⚠️ Necesita tu ayuda ({len(all_necesita_humano)})")
        for item in all_necesita_humano:
            lines.append(_format_necesita_humano(item))

    n_sessions = len(all_sessions)
    n_turns = sum(session.turns for session in all_sessions)
    total_tokens = sum(
        session.input_tokens + session.output_tokens for session in all_sessions
    )
    summary_parts = [
        _plural(n_sessions, "sesión", "sesiones"),
        _plural(n_turns, "turno", "turnos"),
        _format_tokens(total_tokens),
        _plural(total_tareas, "tarea", "tareas"),
    ]
    if total_subs > 0:
        summary_parts.append(f"{total_subs} de suscripción Claude")
    lines.append(f"📊 Consumo (7 días): {' · '.join(summary_parts)}")

    return _write_atomic(Path(cfg.informes) / "semanal.md", "\n".join(lines))


def _develop_commit_subjects(clon: Path) -> list[str]:
    repo_path = Path(clon)
    if not (repo_path / ".git").exists():
        return []

    for ref in ("origin/develop", "develop"):
        try:
            completed = subprocess.run(
                ["git", "log", "--format=%s", ref],
                cwd=repo_path,
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                timeout=_GIT_LOG_TIMEOUT_SECONDS,
                check=False,
            )
        except (OSError, subprocess.TimeoutExpired):
            return []
        if completed.returncode == 0:
            return [line for line in completed.stdout.splitlines() if line.strip()]
    return []


def _parse_roadmap_phases(text: str) -> list[tuple[str, list[str]]]:
    defined: set[str] = {
        match.group(1).upper()
        for match in _FEATURE_HEADING_RE.finditer(text)
    }

    lines = text.splitlines()
    section_lines: list[str] = []
    in_section_3 = False
    for line in lines:
        if not in_section_3:
            if _SECTION_3_RE.match(line):
                in_section_3 = True
            continue
        if _LEVEL2_HEADING_RE.match(line):
            break
        section_lines.append(line)

    if not section_lines:
        for line in lines:
            if _FEATURE_HEADING_RE.match(line):
                break
            section_lines.append(line)

    phases: dict[str, list[str]] = {}
    assigned: set[str] = set()
    in_fence = False
    current_phase: str | None = None

    def _collect(fragment: str, phase: str) -> None:
        for raw_fid in _FEATURE_ID_RE.findall(fragment):
            fid = raw_fid.upper()
            if defined and fid not in defined:
                continue
            if fid not in assigned:
                assigned.add(fid)
                phases[phase].append(fid)

    for line in section_lines:
        if line.lstrip().startswith("```"):
            if in_fence:
                in_fence = False
                current_phase = None
            else:
                in_fence = True
            continue

        phase_match = _PHASE_LINE_RE.match(line)
        if phase_match:
            suffix = phase_match.group(1).split(None, 1)[1]
            current_phase = f"Fase {suffix}"
            phases.setdefault(current_phase, [])
            _collect(phase_match.group(2), current_phase)
            continue

        if current_phase is not None:
            if not in_fence and not line.strip():
                if phases[current_phase]:
                    current_phase = None
                continue
            _collect(line, current_phase)

    return [(phase, feats) for phase, feats in phases.items() if feats]


def roadmap_progress(clon: Path, issues_cerrados: list[str]) -> str:
    """Compute phase completion counts from the roadmap and merged PR titles."""
    roadmap_file = Path(clon) / _ROADMAP_PATH
    if not roadmap_file.is_file():
        return ""

    text = roadmap_file.read_text(encoding="utf-8")
    phases = _parse_roadmap_phases(text)
    if not phases:
        return ""

    titles = list(issues_cerrados) + _develop_commit_subjects(clon)
    done: set[str] = set()
    for title in titles:
        for match in _PR_FEATURE_RE.finditer(title):
            done.add(match.group(1).upper())

    return " · ".join(
        f"{phase}: {sum(1 for fid in feats if fid in done)} de {len(feats)}"
        for phase, feats in phases
    )


def publish_diario(
    cfg: Config,
    runner: Runner,
    st: DayState,
    proximo: str = "",
    usage: dict[str, int] | None = None,
    unpromoted: int | None = None,
) -> None:
    """Publish the daily report as a GitHub issue labeled 'resumen-diario'."""
    diario_file = Path(cfg.informes) / "diario" / f"{st.fecha}.md"
    if (
        proximo == ""
        and usage is None
        and unpromoted is None
        and diario_file.is_file()
    ):
        body = diario_file.read_text(encoding="utf-8")
    else:
        body = _format_diario(
            cfg,
            st,
            proximo=proximo,
            usage=usage,
            unpromoted=unpromoted,
        )

    title = f"Resumen del {st.fecha}"
    try:
        gh.create_issue(runner, cfg.repo, title, body, ["resumen-diario"])
    except gh.GhError as exc:
        st.notas.append(f"No se pudo publicar el resumen diario en GitHub: {exc}")
