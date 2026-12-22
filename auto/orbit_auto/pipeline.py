"""The nightly run: plan, implement, check, review and merge within budget and window.

AI sessions only edit files and commit inside a worktree. Everything that touches GitHub
(push, PRs, issues, merges) and every decision to merge is made here, without AI.
"""

from __future__ import annotations

import json
import re
import signal
import threading
from collections.abc import Callable
from dataclasses import dataclass
from datetime import datetime
from pathlib import Path

from orbit_auto import gh, git_ops
from orbit_auto.config import Config, RoleConfig
from orbit_auto.engine import PROMPTS_DIR, SessionResult, render_prompt, run_session
from orbit_auto.quota import pick_role, read_agy_usage
from orbit_auto.runner import Runner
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

ROADMAP_PATH = "docs/superpowers/specs/2026-12-18-godot-parity-roadmap.md"
MAX_FAILURES = 2
AUTO_PAUSE_AFTER = 3
_TAIL = 150
_NOTE_MAX = 500
_DIFF_MAX = 60_000
# A PR that touches the system's own rules is never merged unattended.
_PROTECTED_PATHS = ("auto/", ".github/", "CLAUDE.md", "CONTRIBUTING.md")
FEATURE_TASK_CAP = 20  # safety cap on issues per run in feature mode
_BRANCH_ISSUE_RE = re.compile(r"^feature/auto-(\d+)-")

Engine = Callable[..., SessionResult]


class _StopDay(Exception):
    """Raised when the night must end now (quota limit, window over, termination)."""


def _note(st: DayState, text: str) -> None:
    """Add a note for the reports, trimmed so a huge error never breaks them."""
    text = text.strip()
    st.notas.append(text if len(text) <= _NOTE_MAX else text[: _NOTE_MAX - 1] + "…")


@dataclass
class _Ctx:
    cfg: Config
    runner: Runner
    now: Callable[[], datetime]
    engine: Engine
    st: DayState

    @property
    def repo(self) -> str:
        return self.cfg.repo

    def save(self, proximo: str = "") -> None:
        save_day(self.cfg.estado, self.st)
        _report("write_estado", self.cfg, self.st, self.now(), proximo)


def run_day(
    cfg: Config,
    runner: Runner,
    now: Callable[[], datetime],
    engine: Engine = run_session,
    url: str | None = None,
) -> DayState:
    """Run one night of automatic development and return the day's state."""
    fecha = now().strftime("%Y-%m-%d")
    cfg.estado.mkdir(parents=True, exist_ok=True)
    previous = None
    if threading.current_thread() is threading.main_thread():
        def _on_term(signum, frame):  # noqa: ARG001 - signal API
            raise _StopDay("terminado por el sistema")
        previous = signal.signal(signal.SIGTERM, _on_term)
    try:
        with RunLock(cfg.estado / "orbit-auto.lock"):
            st = load_day(cfg.estado, fecha)
            ctx = _Ctx(cfg, runner, now, engine, st)
            _night(ctx, url or f"https://github.com/{cfg.repo}.git")
            return ctx.st
    except AlreadyRunning:
        st = load_day(cfg.estado, fecha)
        _note(st, "Ya había otra ejecución en marcha; esta no hizo nada.")
        return st
    finally:
        if previous is not None:
            signal.signal(signal.SIGTERM, previous)


def _night(ctx: _Ctx, url: str) -> None:
    cfg, st = ctx.cfg, ctx.st
    if not in_window(ctx.now(), cfg):
        _note(st, f"Arrancó fuera de horario ({ctx.now():%H:%M}); no se hizo nada.")
        save_day(cfg.estado, st)
        return
    try:
        _night_body(ctx, url)
    except _StopDay:
        pass
    except Exception as exc:  # noqa: BLE001 - the night must always end with a report
        _note(st, f"La noche se cortó por un error: {exc}")
    finally:
        st.trabajando_en = ""
        _finish(ctx)


def _night_body(ctx: _Ctx, url: str) -> None:
    cfg, st = ctx.cfg, ctx.st
    gh.ensure_labels(ctx.runner, ctx.repo)
    git_ops.ensure_clone(ctx.runner, cfg.clon, url)

    motivo = gh.paused(ctx.runner, ctx.repo)
    if motivo:
        st.pausa = motivo
        return
    if consecutive_needs_human(cfg.estado, st.fecha) >= AUTO_PAUSE_AFTER:
        _auto_pause(ctx)
        return
    st.pausa = ""

    _review_waiting_prs(ctx)
    if ctx.now().weekday() == 6 and not st.godot_hecho:
        _godot_review(ctx)
    if not gh.list_auto_issues(ctx.runner, ctx.repo):
        _plan(ctx)
    # Issues attempted today come from the saved state, so a second run the same day
    # does not get a fresh budget.
    tried = {s.issue for s in st.sesiones if s.papel == "trabajador" and s.issue}
    limit = FEATURE_TASK_CAP if cfg.hasta_funcionalidad else cfg.tareas_por_dia
    while in_window(ctx.now(), cfg) and len(tried) < limit:
        busy = tried | _issues_with_open_pr(ctx)
        issues = [i for i in gh.list_auto_issues(ctx.runner, ctx.repo) if i.number not in busy]
        issue = gh.next_ready(issues, ctx.runner, ctx.repo)
        if issue is None:
            if not cfg.hasta_funcionalidad and _plan(ctx):
                continue
            break
        tried.add(issue.number)
        _process_issue(ctx, issue)
    if cfg.hasta_funcionalidad:
        _feature_note(ctx)


def _feature_note(ctx: _Ctx) -> None:
    left = gh.list_auto_issues(ctx.runner, ctx.repo)
    stuck = [x["issue"] for x in ctx.st.necesita_humano]
    name = ctx.st.funcionalidad or "la funcionalidad"
    if not left and not stuck:
        _note(ctx.st, f"✅ {name} completa: todos sus issues están integrados en develop.")
    else:
        _note(ctx.st, f"El turno paró con {len(left) + len(stuck)} issues de {name} sin terminar.")


# --- budget and sessions -------------------------------------------------------


def _pick(ctx: _Ctx, role: RoleConfig) -> tuple[RoleConfig | None, str]:
    usage = read_agy_usage(ctx.runner)
    return pick_role(role, ctx.cfg, usage, ctx.st.sesiones_suscripcion)


def _session(
    ctx: _Ctx,
    papel: str,
    role: RoleConfig,
    prompt: str,
    cwd: Path,
    issue: int | None,
    schema: str | None,
) -> SessionResult:
    if not in_window(ctx.now(), ctx.cfg):
        _note(ctx.st, f"Se acabó el horario antes de la sesión «{papel}»; sigue mañana.")
        raise _StopDay
    if role.motor == "claude":
        ctx.st.sesiones_suscripcion += 1
    schema_path = PROMPTS_DIR / "schemas" / f"{schema}.json" if schema else None
    res = ctx.engine(
        role,
        prompt,
        cwd,
        ctx.runner,
        ctx.cfg.minutos_por_sesion,
        schema_path=schema_path,
        allow_claude=True,
    )
    ctx.st.sesiones.append(
        SessionRecord(papel, issue, role.modelo, res.ok, res.turns, res.input_tokens,
                      res.output_tokens, res.seconds)
    )
    if res.limit_hit:
        ctx.st.limite = f"Se alcanzó el límite de uso de {role.modelo}: {res.error}".strip()[:_NOTE_MAX]
        ctx.save()
        raise _StopDay
    ctx.save()
    return res


# --- one issue -----------------------------------------------------------------


def _process_issue(ctx: _Ctx, issue: gh.Issue) -> None:
    st = ctx.st
    role, motivo = _pick(ctx, ctx.cfg.trabajador)
    if role is None:
        st.limite = motivo
        raise _StopDay

    branch = f"feature/auto-{issue.number}-{git_ops.slugify(issue.title)}"
    st.trabajando_en = f"#{issue.number} {issue.title}"
    ctx.save()
    wt = git_ops.new_worktree(ctx.runner, ctx.cfg.clon, branch)
    try:
        prompt = render_prompt("trabajador", issue_numero=str(issue.number),
                               issue_titulo=issue.title, issue_cuerpo=issue.body)
        res = _session(ctx, "trabajador", role, prompt, wt, issue.number, "trabajador")
        resumen = _resumen(res)
        problem = _work_problem(ctx, res, wt)
        failures = 0
        while problem:
            failures += 1
            if failures >= MAX_FAILURES:
                _needs_human(ctx, issue, problem)
                return
            problem = _correct(ctx, role, wt, issue.number, problem)

        git_ops.push(ctx.runner, wt, branch)
        body = f"Closes #{issue.number}\n\n{resumen}\n\nPR automático de Orbit Engine (`auto/`)."
        pr = gh.open_pr(ctx.runner, ctx.repo, branch, issue.title, body)
        outcome = _ci_and_review(ctx, pr, wt, branch, issue, role, failures)
        if outcome == "merged":
            _merged(ctx, pr, issue.number, issue.title, resumen)
        elif outcome == "waiting":
            st.abiertos.append({"pr": pr, "issue": issue.number, "titulo": issue.title,
                                "motivo": "esperando revisión de Claude"})
        elif outcome == "owner":
            st.abiertos.append({"pr": pr, "issue": issue.number, "titulo": issue.title,
                                "motivo": _OWNER_MOTIVO})
    finally:
        git_ops.remove_worktree(ctx.runner, ctx.cfg.clon, wt)
        st.trabajando_en = ""
        ctx.save()


def _work_problem(ctx: _Ctx, res: SessionResult, wt: Path) -> str:
    """Return a description of what is wrong with the work in wt, or '' if it is fine."""
    if not res.ok:
        return f"La sesión falló: {res.error}"
    if isinstance(res.data, dict) and res.data.get("hecho") is False:
        return f"El agente no terminó: {res.data.get('notas', '')}"
    if not git_ops.has_new_commits(ctx.runner, wt):
        return "No hubo cambios (ningún commit nuevo)."
    checks = git_ops.run_checks(ctx.runner, wt)
    if not checks.ok:
        return f"Falló la comprobación {checks.failed_step}:\n{checks.tail}"
    return ""


def _correct(ctx: _Ctx, role: RoleConfig, wt: Path, issue: int | None, problem: str) -> str:
    prompt = render_prompt("correccion", problemas=problem)
    res = _session(ctx, "correccion", role, prompt, wt, issue, "trabajador")
    return _work_problem(ctx, res, wt)


_OWNER_MOTIVO = ("toca las reglas del propio sistema (auto/, .github/ o CLAUDE.md): "
                 "revísalo y fusiónalo tú")


def _ci_and_review(
    ctx: _Ctx,
    pr: int,
    wt: Path,
    branch: str,
    issue: gh.Issue,
    worker: RoleConfig,
    failures: int,
) -> str:
    """Wait for CI and review; correct within the failure budget.

    Returns merged | waiting | human | owner.
    """
    rerun = False
    while True:
        if not gh.wait_checks(ctx.runner, ctx.repo, pr):
            if not rerun and _rerun_failed(ctx, branch):
                rerun = True  # runners crash at random (GPU tests); give CI one more try
                continue
            problem = "Fallaron las comprobaciones de GitHub (CI):\n" + _ci_log(ctx, branch)
        else:
            if _touches_protected(ctx, wt):
                _label_pr(ctx, pr, "necesita-humano")
                gh.comment(ctx.runner, ctx.repo, pr,
                           "Este PR " + _OWNER_MOTIVO + ". El desarrollo automático no lo integra solo.")
                return "owner"
            reviewer, motivo = _pick(ctx, ctx.cfg.revisor)
            if reviewer is None:
                _note(ctx.st, f"PR #{pr} sin revisar: {motivo}")
                return "waiting"
            prompt = render_prompt("revisor", issue_cuerpo=issue.body or issue.title,
                                   diff=_review_diff(ctx, pr))
            head = _head(ctx, wt)
            res = _session(ctx, "revisor", reviewer, prompt, wt, issue.number or None, "revisor")
            _discard_since(ctx, wt, head)  # the reviewer only reads; drop anything it wrote
            verdict = res.data if isinstance(res.data, dict) else {}
            if res.ok and verdict.get("veredicto") == "aprobado":
                gh.merge_pr(ctx.runner, ctx.repo, pr)
                return "merged"
            if not res.ok:
                _note(ctx.st, f"La revisión del PR #{pr} falló: {res.error}")
                return "waiting"
            problemas = [str(p) for p in verdict.get("problemas") or [] if str(p).strip()]
            detalle = "\n".join(f"- {p}" for p in problemas) or res.text.strip()[-4000:]
            problem = "La revisión pidió cambios:\n" + (detalle or "(sin detalle)")
        failures += 1
        if failures >= MAX_FAILURES:
            _label_pr(ctx, pr, "necesita-humano")
            if issue.number:
                _needs_human(ctx, issue, problem)
            else:
                _note(ctx.st, f"El PR #{pr} necesita tu ayuda: {problem}")
            return "human"
        local = _correct(ctx, worker, wt, issue.number or None, problem)
        if local:
            _label_pr(ctx, pr, "necesita-humano")
            if issue.number:
                _needs_human(ctx, issue, local)
            else:
                _note(ctx.st, f"El PR #{pr} necesita tu ayuda: {local}")
            return "human"
        git_ops.push(ctx.runner, wt, branch)


def _review_diff(ctx: _Ctx, pr: int) -> str:
    diff = gh.pr_diff(ctx.runner, ctx.repo, pr)
    if len(diff) <= _DIFF_MAX:
        return diff
    return (diff[:_DIFF_MAX] + "\n\n[El diff es demasiado grande y se ha cortado aquí. "
            "Para ver el resto, ejecuta en este directorio: git diff origin/develop...HEAD]")


def _touches_protected(ctx: _Ctx, wt: Path) -> bool:
    res = ctx.runner.run(["git", "diff", "--name-only", "origin/develop...HEAD"], cwd=wt,
                         timeout=120)
    files = [f.strip() for f in res.stdout.splitlines() if f.strip()]
    return any(f == p or f.startswith(p) for f in files for p in _PROTECTED_PATHS)


def _head(ctx: _Ctx, wt: Path) -> str:
    return ctx.runner.run(["git", "rev-parse", "HEAD"], cwd=wt, timeout=60).stdout.strip()


def _discard_since(ctx: _Ctx, wt: Path, head: str) -> None:
    if head:
        ctx.runner.run(["git", "reset", "-q", "--hard", head], cwd=wt, timeout=120)
        ctx.runner.run(["git", "clean", "-qfd"], cwd=wt, timeout=120)


def _label_pr(ctx: _Ctx, pr: int, label: str) -> None:
    ctx.runner.run(["gh", "pr", "edit", str(pr), "--add-label", label, "--repo", ctx.repo],
                   timeout=120)


def _last_run(ctx: _Ctx, branch: str) -> int | None:
    res = ctx.runner.run(["gh", "run", "list", "--branch", branch, "--limit", "1",
                          "--json", "databaseId", "--repo", ctx.repo], timeout=120)
    try:
        return int(json.loads(res.stdout)[0]["databaseId"])
    except (ValueError, LookupError, TypeError):
        return None


def _rerun_failed(ctx: _Ctx, branch: str) -> bool:
    run_id = _last_run(ctx, branch)
    if run_id is None:
        return False
    res = ctx.runner.run(["gh", "run", "rerun", str(run_id), "--failed", "--repo", ctx.repo],
                         timeout=120)
    return res.code == 0


def _ci_log(ctx: _Ctx, branch: str) -> str:
    run_id = _last_run(ctx, branch)
    if run_id is None:
        return "(no se pudo leer el registro de la CI)"
    log = ctx.runner.run(["gh", "run", "view", str(run_id), "--log-failed",
                          "--repo", ctx.repo], timeout=300)
    return "\n".join(log.stdout.splitlines()[-_TAIL:])


def _resumen(res: SessionResult) -> str:
    if isinstance(res.data, dict):
        return str(res.data.get("resumen_usuario", "")).strip()
    return ""


def _merged(ctx: _Ctx, pr: int, issue: int, titulo: str, resumen: str) -> None:
    if issue:
        gh.close_issue(ctx.runner, ctx.repo, issue, f"Integrado en develop con el PR #{pr}.")
    ctx.st.integrados.append({"pr": pr, "issue": issue, "titulo": titulo,
                              "resumen_usuario": resumen})
    ctx.st.eventos.append("integrado")
    ctx.st.tareas_hechas += 1
    ctx.save()


def _needs_human(ctx: _Ctx, issue: gh.Issue, motivo: str) -> None:
    short = motivo.strip().splitlines()[0][:_NOTE_MAX] if motivo.strip() else "sin detalle"
    gh.add_labels(ctx.runner, ctx.repo, issue.number, ["necesita-humano"])
    gh.comment(ctx.runner, ctx.repo, issue.number,
               "El desarrollo automático lo intentó dos veces y no lo consiguió. "
               "Lo dejo para que lo mires tú.\n\nÚltimo problema:\n\n```\n"
               + motivo.strip()[-3000:] + "\n```")
    ctx.st.necesita_humano.append({"issue": issue.number, "titulo": issue.title, "motivo": short})
    ctx.st.eventos.append("humano")
    ctx.save()


# --- PRs left waiting for review -------------------------------------------------


def _open_auto_prs(ctx: _Ctx) -> list[dict]:
    res = ctx.runner.run(["gh", "pr", "list", "--author", "@me", "--label", "auto", "--state", "open",
                          "--json", "number,title,body,headRefName,labels", "--repo", ctx.repo],
                         timeout=120)
    try:
        prs = json.loads(res.stdout) if res.code == 0 else []
    except ValueError:
        return []
    return prs if isinstance(prs, list) else []


def _issues_with_open_pr(ctx: _Ctx) -> set[int]:
    numbers = set()
    for pr in _open_auto_prs(ctx):
        m = _BRANCH_ISSUE_RE.match(str(pr.get("headRefName", "")))
        if m:
            numbers.add(int(m.group(1)))
    return numbers


def _review_waiting_prs(ctx: _Ctx) -> None:
    for pr in _open_auto_prs(ctx):
        labels = [str(x.get("name", "")) for x in pr.get("labels") or [] if isinstance(x, dict)]
        if "necesita-humano" in labels:
            continue
        branch = str(pr.get("headRefName", ""))
        m = _BRANCH_ISSUE_RE.match(branch)
        number = int(m.group(1)) if m else 0
        body = ""
        if number:
            view = ctx.runner.run(["gh", "issue", "view", str(number), "--json", "body",
                                   "--repo", ctx.repo], timeout=120)
            try:
                body = json.loads(view.stdout).get("body", "")
            except ValueError:
                body = ""
        issue = gh.Issue(number, str(pr.get("title", "")), body or str(pr.get("body", "")), [])
        pending = _load_pending_plan(ctx, int(pr["number"]))
        ctx.st.trabajando_en = f"la revisión del PR #{pr['number']} {pr.get('title', '')}".strip()
        ctx.save()
        wt = git_ops.new_worktree(ctx.runner, ctx.cfg.clon, branch, base=f"origin/{branch}")
        try:
            outcome = _ci_and_review(ctx, int(pr["number"]), wt, branch, issue,
                                     ctx.cfg.trabajador, 0)
        finally:
            git_ops.remove_worktree(ctx.runner, ctx.cfg.clon, wt)
            ctx.st.trabajando_en = ""
        if outcome == "merged":
            if pending is not None:
                _create_issues(ctx, pending)
                _pending_path(ctx, int(pr["number"])).unlink(missing_ok=True)
            elif branch.startswith("feature/auto-plan-"):
                # Its issue list was lost: let the planner split the merged plan again today.
                ctx.st.planificador_usado = 0
                ctx.save()
            elif number:
                _merged(ctx, int(pr["number"]), number, issue.title,
                        _pr_resumen(str(pr.get("body", ""))))


def _pr_resumen(body: str) -> str:
    lines = [x for x in body.splitlines() if x.strip()]
    return lines[1] if len(lines) > 1 else ""


# --- planning --------------------------------------------------------------------


def _plan(ctx: _Ctx) -> bool:
    """Plan the next feature. Returns True if new issues were created."""
    st = ctx.st
    if st.planificador_usado >= ctx.cfg.planificador_por_dia:
        return False
    if any(str(p.get("headRefName", "")).startswith("feature/auto-plan-") for p in _open_auto_prs(ctx)):
        return False  # its issues come when that docs PR merges
    role, motivo = _pick(ctx, ctx.cfg.planificador)
    if role is None:
        _note(st, f"No se planificó: {motivo}")
        ctx.save()
        return False
    st.planificador_usado += 1
    st.trabajando_en = "la planificación de la siguiente funcionalidad"
    ctx.save()
    branch = f"feature/auto-plan-{st.fecha}-{ctx.now():%H%M}"  # unique even if one is still open
    wt = git_ops.new_worktree(ctx.runner, ctx.cfg.clon, branch)
    try:
        prompt = render_prompt("planificador", roadmap=_read(wt / ROADMAP_PATH),
                               hechas=_done_list(ctx, wt), en_curso=_open_pr_titles(ctx))
        res = _session(ctx, "planificador", role, prompt, wt, None, "planificador")
        plan = res.data if isinstance(res.data, dict) else None
        if not res.ok or not plan or not plan.get("issues"):
            _note(st, f"El planificador no devolvió un plan válido: {res.error}")
            return False
        if not git_ops.has_new_commits(ctx.runner, wt):
            return _create_issues(ctx, plan)
        git_ops.push(ctx.runner, wt, branch)
        title = f"docs: diseño y plan de {plan.get('funcionalidad', 'la siguiente funcionalidad')}"
        pr = gh.open_pr(ctx.runner, ctx.repo, branch, title,
                        "Diseño y plan escritos por el planificador automático.")
        fake_issue = gh.Issue(0, title, "Revisa que el diseño y el plan respeten la hoja de "
                              "ruta y CLAUDE.md, y que los issues sean pequeños y completos.\n\n"
                              + json.dumps(plan, ensure_ascii=False, indent=1), [])
        outcome = _ci_and_review(ctx, pr, wt, branch, fake_issue, ctx.cfg.trabajador, 0)
        if outcome == "merged":
            return _create_issues(ctx, plan)
        if outcome != "merged":
            # Keep the issues until the docs PR merges (now or after the owner fixes it).
            _save_pending_plan(ctx, pr, plan)
        if outcome == "waiting":
            st.abiertos.append({"pr": pr, "issue": 0, "titulo": title,
                                "motivo": "esperando revisión de Claude"})
        return False
    finally:
        git_ops.remove_worktree(ctx.runner, ctx.cfg.clon, wt)
        st.trabajando_en = ""
        ctx.save()


def _create_issues(ctx: _Ctx, plan: dict) -> bool:
    ctx.st.funcionalidad = str(plan.get("funcionalidad", ""))
    numbers: list[int] = []
    for item in plan.get("issues", []):
        deps = [numbers[i] for i in item.get("depende_de", []) if 0 <= i < len(numbers)]
        body = str(item.get("cuerpo", ""))
        if deps:
            body += "\n\nDepende de: " + ", ".join(f"#{d}" for d in deps)
        numbers.append(gh.create_issue(ctx.runner, ctx.repo, str(item.get("titulo", "")),
                                       body, ["auto"]))
    return bool(numbers)


def _pending_path(ctx: _Ctx, pr: int) -> Path:
    return ctx.cfg.estado / f"plan-pendiente-{pr}.json"


def _save_pending_plan(ctx: _Ctx, pr: int, plan: dict) -> None:
    _pending_path(ctx, pr).write_text(json.dumps(plan, ensure_ascii=False), encoding="utf-8")


def _load_pending_plan(ctx: _Ctx, pr: int) -> dict | None:
    path = _pending_path(ctx, pr)
    if not path.exists():
        return None
    return json.loads(path.read_text(encoding="utf-8"))


def _godot_review(ctx: _Ctx) -> None:
    st = ctx.st
    role, motivo = _pick(ctx, ctx.cfg.planificador)
    if role is None:
        _note(st, f"No se hizo la revisión semanal frente a Godot: {motivo}")
        return
    st.godot_hecho = True
    st.trabajando_en = "la comparación de la hoja de ruta con Godot"
    ctx.save()
    branch = f"feature/auto-godot-{st.fecha}-{ctx.now():%H%M}"
    wt = git_ops.new_worktree(ctx.runner, ctx.cfg.clon, branch)
    try:
        prompt = render_prompt("godot", roadmap=_read(wt / ROADMAP_PATH))
        res = _session(ctx, "godot", role, prompt, wt, None, None)
        if not res.ok or not git_ops.has_new_commits(ctx.runner, wt):
            _note(st, "Revisión frente a Godot: sin cambios en la hoja de ruta.")
            return
        git_ops.push(ctx.runner, wt, branch)
        title = "docs: añadidos a la hoja de ruta tras revisar Godot"
        pr = gh.open_pr(ctx.runner, ctx.repo, branch, title, res.text.strip()[:3000])
        issue = gh.Issue(0, title, "Revisa que los añadidos a la hoja de ruta tengan sentido "
                         "para Orbit Engine y sigan su formato.", [])
        if _ci_and_review(ctx, pr, wt, branch, issue, ctx.cfg.trabajador, 0) == "merged":
            _note(st, f"Hoja de ruta ampliada tras revisar Godot (PR #{pr}).")
    finally:
        git_ops.remove_worktree(ctx.runner, ctx.cfg.clon, wt)
        st.trabajando_en = ""
        ctx.save()


def _read(path: Path) -> str:
    try:
        return path.read_text(encoding="utf-8")
    except OSError:
        return "(no se encontró la hoja de ruta)"


def _done_list(ctx: _Ctx, wt: Path) -> str:
    res = ctx.runner.run(["gh", "issue", "list", "--author", "@me", "--label", "auto", "--state", "closed",
                          "--json", "title", "--limit", "200", "--repo", ctx.repo], timeout=120)
    try:
        closed = [i["title"] for i in json.loads(res.stdout)] if res.code == 0 else []
    except (ValueError, LookupError, TypeError):
        closed = []
    specs_dir = wt / "docs/superpowers/specs"
    specs = sorted(p.name for p in specs_dir.glob("*.md")) if specs_dir.is_dir() else []
    return "\n".join(["Issues cerrados:", *closed, "", "Diseños escritos (pueden estar sin implementar):", *specs])


def _open_pr_titles(ctx: _Ctx) -> str:
    res = ctx.runner.run(["gh", "pr", "list", "--author", "@me", "--state", "open", "--json", "title",
                          "--repo", ctx.repo], timeout=120)
    try:
        return "\n".join(p["title"] for p in json.loads(res.stdout)) if res.code == 0 else ""
    except (ValueError, LookupError, TypeError):
        return ""


# --- pause and reports -------------------------------------------------------------


def _auto_pause(ctx: _Ctx) -> None:
    st = ctx.st
    gh.create_issue(ctx.runner, ctx.repo, "Desarrollo automático en pausa",
                    "Tres tareas seguidas necesitaron ayuda humana, así que el desarrollo "
                    "automático se ha pausado solo. Revisa los issues `necesita-humano` y "
                    "cierra este issue para reanudarlo.", ["pausa"])
    st.pausa = "pausa automática: tres tareas seguidas necesitaron ayuda"
    st.eventos.append("pausa")


def _finish(ctx: _Ctx) -> None:
    st, cfg = ctx.st, ctx.cfg
    save_day(cfg.estado, st)
    proximo = _next_title(ctx)
    usage = read_agy_usage(ctx.runner)
    try:
        unpromoted: int | None = gh.unpromoted_count(ctx.runner, ctx.repo)
    except gh.GhError:
        unpromoted = None
    _report("write_estado", cfg, st, ctx.now(), proximo, usage)
    _report("write_diario", cfg, st, proximo, usage, unpromoted)
    progress = _call_report("roadmap_progress", cfg.clon, _merged_pr_titles(ctx)) or ""
    _report("write_semanal", cfg, st.fecha, progress)
    _report("publish_diario", cfg, ctx.runner, st)


def _next_title(ctx: _Ctx) -> str:
    try:
        busy = _issues_with_open_pr(ctx)
        issues = [i for i in gh.list_auto_issues(ctx.runner, ctx.repo) if i.number not in busy]
    except gh.GhError:
        return ""
    return f"#{issues[0].number} {issues[0].title}" if issues else ""


def _merged_pr_titles(ctx: _Ctx) -> list[str]:
    res = ctx.runner.run(["gh", "pr", "list", "--state", "merged", "--base", "develop",
                          "--json", "title", "--limit", "300", "--repo", ctx.repo], timeout=120)
    try:
        return [p["title"] for p in json.loads(res.stdout)] if res.code == 0 else []
    except (ValueError, LookupError, TypeError):
        return []


def _report(name: str, *args: object) -> None:
    """Call a reports function; a failing report never breaks the night."""
    _call_report(name, *args)


def _call_report(name: str, *args: object) -> object:
    from orbit_auto import reports

    try:
        return getattr(reports, name)(*args)
    except Exception as exc:  # noqa: BLE001 - reports are best effort
        st = next((a for a in args if isinstance(a, DayState)), None)
        if st is not None:
            _note(st, f"No se pudo escribir el informe ({name}): {exc}")
        return None
