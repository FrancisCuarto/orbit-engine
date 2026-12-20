"""Tests for the nightly pipeline: real git repos, a fake GitHub and fake AI sessions."""

from __future__ import annotations

import json
import subprocess
import tempfile
import unittest
from dataclasses import replace
from datetime import datetime
from pathlib import Path

from orbit_auto.config import load_config
from orbit_auto.engine import SessionResult
from orbit_auto.runner import CmdResult, Runner
from orbit_auto.state import load_day, save_day

REPO = "o/r"
USAGE_OK = (
    "Gemini Models\tWeekly Limit Remaining\t99%\tx\n"
    "Gemini Models\tFive Hour Limit Remaining\t100%\tx\n"
    "Claude and GPT models\tWeekly Limit Remaining\t90%\tx\n"
    "Claude and GPT models\tFive Hour Limit Remaining\t100%\n"
)
USAGE_CLAUDE_LOW = USAGE_OK.replace("90%", "30%")


def _flag(args: list[str], name: str) -> str | None:
    if name in args:
        i = args.index(name)
        return args[i + 1] if i + 1 < len(args) else None
    return None


def _flags(args: list[str], name: str) -> list[str]:
    return [args[i + 1] for i, a in enumerate(args[:-1]) if a == name]


class FakeGitHub:
    """In-memory GitHub answering the gh commands the pipeline uses."""

    def __init__(self) -> None:
        self.issues: dict[int, dict] = {}
        self.prs: dict[int, dict] = {}
        self.next_number = 1
        self.paused_file = False
        self.checks: list[int] = []  # exit codes for successive `gh pr checks`
        self.merged: list[int] = []
        self.calls: list[list[str]] = []
        self.fail_pr_create = False
        self.diff = "diff --git a/x b/x\n+cambio\n"

    def add_issue(self, title: str, body: str = "", labels=("auto",), state="OPEN") -> int:
        n = self.next_number
        self.next_number += 1
        self.issues[n] = {"number": n, "title": title, "body": body,
                          "labels": [{"name": x} for x in labels], "state": state}
        return n

    def handle(self, args: list[str]) -> CmdResult:
        self.calls.append(args)
        ok = lambda out="": CmdResult(0, out, "", False)  # noqa: E731
        sub = args[1:3]
        if args[1] == "label":
            return ok()
        if args[1] == "api":
            path = args[2]
            if "contents/auto/PAUSA" in path:
                return ok("{}") if self.paused_file else CmdResult(1, "", "HTTP 404: Not Found", False)
            if "compare/stage...develop" in path:
                return ok(json.dumps({"ahead_by": len(self.merged)}))
        if sub == ["issue", "list"]:
            label = _flag(args, "--label")
            state = (_flag(args, "--state") or "open").upper()
            out = [i for i in self.issues.values()
                   if label in [x["name"] for x in i["labels"]] and i["state"] == state]
            return ok(json.dumps(out))
        if sub == ["issue", "view"]:
            return ok(json.dumps({"state": self.issues[int(args[3])]["state"]}))
        if sub == ["issue", "create"]:
            n = self.add_issue(_flag(args, "--title") or "", _flag(args, "--body") or "",
                               labels=_flags(args, "--label"))
            return ok(f"https://github.com/{REPO}/issues/{n}\n")
        if sub == ["issue", "edit"]:
            for label in _flags(args, "--add-label"):
                self.issues[int(args[3])]["labels"].append({"name": label})
            return ok()
        if sub == ["issue", "comment"]:  # like GitHub, works on PRs too
            target = self.issues.get(int(args[3])) or self.prs[int(args[3])]
            target.setdefault("comments", []).append(_flag(args, "--body"))
            return ok()
        if sub == ["pr", "create"] and self.fail_pr_create:
            return CmdResult(1, "", "GraphQL: something went wrong", False)
        if sub == ["pr", "create"]:
            n = self.next_number
            self.next_number += 1
            self.prs[n] = {"number": n, "title": _flag(args, "--title"), "body": _flag(args, "--body"),
                           "headRefName": _flag(args, "--head"), "state": "OPEN",
                           "labels": [{"name": x} for x in _flags(args, "--label")]}
            return ok(f"https://github.com/{REPO}/pull/{n}\n")
        if sub == ["pr", "list"]:
            label = _flag(args, "--label")
            want = (_flag(args, "--state") or "open").upper()
            out = [p for p in self.prs.values() if p["state"] == want
                   and (label is None or label in [x["name"] for x in p["labels"]])]
            return ok(json.dumps(out))
        if sub == ["pr", "checks"] and "--watch" not in args:
            return ok("build\tpending")  # checks are registered
        if sub == ["pr", "checks"]:
            code = self.checks.pop(0) if self.checks else 0
            return CmdResult(code, "", "", False)
        if sub == ["pr", "diff"]:
            return ok(self.diff)
        if sub == ["pr", "edit"]:
            for label in _flags(args, "--add-label"):
                self.prs[int(args[3])]["labels"].append({"name": label})
            return ok()
        if sub == ["pr", "merge"]:
            n = int(args[3])
            self.prs[n]["state"] = "MERGED"
            self.merged.append(n)
            # Like GitHub: "Closes #n" only closes issues on the default branch (main), not
            # on develop, so the pipeline has to close them itself.
            return ok()
        if sub == ["issue", "close"]:
            self.issues[int(args[3])]["state"] = "CLOSED"
            return ok()
        if sub == ["run", "list"]:
            return ok(json.dumps([{"databaseId": 99}]))
        if sub == ["run", "view"]:
            return ok("error: test failed on windows\n")
        if sub == ["run", "rerun"]:
            return ok()
        raise AssertionError(f"FakeGitHub: unexpected {args!r}")


class HybridRunner(Runner):
    """Real git; fake gh, agy usage and cargo."""

    def __init__(self, gh: FakeGitHub, usage: str = USAGE_OK) -> None:
        self.gh = gh
        self.usage = usage
        self.cargo: list[int] = []  # exit codes for successive cargo commands
        self.real = Runner()

    def run(self, args, cwd=None, timeout=None, input=None) -> CmdResult:
        if args[0] == "git":
            return self.real.run(args, cwd=cwd, timeout=timeout, input=input)
        if args[0] == "gh":
            return self.gh.handle(list(args))
        if args[:2] == ["agy", "usage"]:
            return CmdResult(0, self.usage, "", False)
        if args[0] == "cargo":
            code = self.cargo.pop(0) if self.cargo else 0
            return CmdResult(code, "", "x\n" * 10 if code else "", False)
        raise AssertionError(f"HybridRunner: unexpected {args!r}")


def _role_of(prompt: str) -> str:
    for key, name in (("implementador", "trabajador"), ("corrección", "correccion"),
                      ("revisor de", "revisor"), ("planificador", "planificador"),
                      ("revisión semanal frente a Godot", "godot")):
        if f"# Papel: {key}" in prompt:
            return name
    raise AssertionError("unknown prompt")


class FakeEngine:
    """Scripted AI sessions; implementer and correction sessions make real commits."""

    def __init__(self) -> None:
        self.script: dict[str, list[SessionResult]] = {}
        self.calls: list[tuple[str, str, str]] = []  # (role, motor, modelo)
        self.prompts: list[str] = []
        self.worker_file = ""  # relative path the implementer writes (default: its own name)
        self.on_call = None  # optional callback(role_name) run before each session

    def push(self, role: str, *results: SessionResult) -> None:
        self.script.setdefault(role, []).extend(results)

    def __call__(self, role, prompt, cwd, runner, timeout_min, schema_path=None, allow_claude=False):
        name = _role_of(prompt)
        self.calls.append((name, role.motor, role.modelo))
        self.prompts.append(prompt)
        if self.on_call:
            self.on_call(name)
        queue = self.script.get(name) or []
        if queue:
            res = queue.pop(0)
        elif name == "revisor":
            res = _approve()
        elif name == "planificador":
            res = _ok({"funcionalidad": "F1", "diseno": "d", "plan": "p", "issues": []})
        else:
            res = _ok({"hecho": True, "resumen_usuario": "x", "notas": ""})
        if name in ("trabajador", "correccion", "planificador", "godot") and res.ok:
            rel = self.worker_file if (name == "trabajador" and self.worker_file) else f"{name}-{len(self.calls)}.txt"
            f = Path(cwd) / rel
            f.parent.mkdir(parents=True, exist_ok=True)
            f.write_text("x")
            subprocess.run(["git", "add", "-A"], cwd=cwd, check=True)
            subprocess.run(["git", "commit", "-qm", f"{name}"], cwd=cwd, check=True)
        return res


def _ok(data: dict) -> SessionResult:
    return SessionResult(True, False, json.dumps(data), data, 3, 100, 10, 1.0, "")


def _approve() -> SessionResult:
    return _ok({"veredicto": "aprobado", "problemas": []})


def _changes() -> SessionResult:
    return _ok({"veredicto": "cambios", "problemas": ["falta un test"]})


def _limit() -> SessionResult:
    return SessionResult(False, True, "", None, 0, 0, 0, 0.0, "weekly quota")


class PipelineTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        origin = root / "origin.git"
        seed = root / "seed"
        subprocess.run(["git", "init", "-q", "--bare", "-b", "develop", str(origin)], check=True)
        subprocess.run(["git", "init", "-q", "-b", "develop", str(seed)], check=True)
        for k, v in (("user.name", "t"), ("user.email", "t@t")):
            subprocess.run(["git", "config", k, v], cwd=seed, check=True)
        roadmap = seed / "docs/superpowers/specs/2026-12-18-godot-parity-roadmap.md"
        roadmap.parent.mkdir(parents=True)
        roadmap.write_text("## 3. Orden\n\nFase A\n  F1 Exportar\n\n### F1. Exportar\n")
        subprocess.run(["git", "add", "-A"], cwd=seed, check=True)
        subprocess.run(["git", "commit", "-qm", "init"], cwd=seed, check=True)
        subprocess.run(["git", "push", "-q", str(origin), "develop"], cwd=seed, check=True)
        cfg = load_config(Path("/nonexistent"))
        self.cfg = replace(cfg, clon=root / "clon", estado=root / "estado",
                           informes=root / "informes", repo=REPO)
        subprocess.run(["git", "clone", "-q", str(origin), str(self.cfg.clon)], check=True)
        for k, v in (("user.name", "t"), ("user.email", "t@t")):
            subprocess.run(["git", "config", k, v], cwd=self.cfg.clon, check=True)
        self.url = str(origin)
        self.gh = FakeGitHub()
        self.runner = HybridRunner(self.gh)
        self.engine = FakeEngine()
        self.now = datetime(2026, 12, 21, 2, 30)  # a Monday

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def run_day(self, now: datetime | None = None):
        from orbit_auto.pipeline import run_day
        moment = now or self.now
        return run_day(self.cfg, self.runner, lambda: moment, engine=self.engine, url=self.url)

    def gh_calls(self, *prefix: str) -> list[list[str]]:
        return [c for c in self.gh.calls if c[1:1 + len(prefix)] == list(prefix)]

    # --- happy path and review ------------------------------------------------

    def test_happy_path_merges_one_issue(self) -> None:
        n = self.gh.add_issue("Cámaras que siguen")
        self.engine.push("trabajador", _ok({"hecho": True, "resumen_usuario": "Ahora puedes seguir", "notas": ""}))
        self.engine.push("revisor", _approve())
        self.cfg = replace(self.cfg, tareas_por_dia=1)
        st = self.run_day()
        self.assertEqual(len(self.gh.merged), 1)
        self.assertEqual(st.tareas_hechas, 1)
        self.assertEqual(st.integrados[0]["issue"], n)
        self.assertEqual(st.integrados[0]["resumen_usuario"], "Ahora puedes seguir")
        self.assertIn("integrado", st.eventos)
        pr_body = next(iter(self.gh.prs.values()))["body"]
        self.assertIn(f"Closes #{n}", pr_body)
        self.assertEqual(self.gh.issues[n]["state"], "CLOSED")

    def test_review_changes_then_approved(self) -> None:
        self.gh.add_issue("A")
        self.engine.push("revisor", _changes(), _approve())
        self.cfg = replace(self.cfg, tareas_por_dia=1)
        self.run_day()
        roles = [c[0] for c in self.engine.calls]
        self.assertIn("correccion", roles)
        self.assertEqual(len(self.gh.merged), 1)

    def test_two_failures_mark_needs_human(self) -> None:
        n = self.gh.add_issue("A")
        self.runner.cargo = [0, 1, 0, 1]  # fmt ok, clippy fails — twice
        self.cfg = replace(self.cfg, tareas_por_dia=1)
        st = self.run_day()
        self.assertEqual(self.gh.merged, [])
        labels = [x["name"] for x in self.gh.issues[n]["labels"]]
        self.assertIn("necesita-humano", labels)
        self.assertTrue(self.gh.issues[n].get("comments"))
        self.assertEqual(st.necesita_humano[0]["issue"], n)
        self.assertIn("humano", st.eventos)

    def test_ci_failure_gets_log_and_correction(self) -> None:
        self.gh.add_issue("A")
        self.gh.checks = [1, 1, 0]  # fails, fails again after the rerun, then passes
        self.cfg = replace(self.cfg, tareas_por_dia=1)
        self.run_day()
        self.assertTrue(self.gh_calls("run", "view"))
        self.assertIn("correccion", [c[0] for c in self.engine.calls])
        self.assertEqual(len(self.gh.merged), 1)

    def test_ci_flake_is_rerun_once_without_correction(self) -> None:
        self.gh.add_issue("A")
        self.gh.checks = [1, 0]  # a random crash on one runner, green on the rerun
        self.cfg = replace(self.cfg, tareas_por_dia=1)
        self.run_day()
        self.assertTrue(self.gh_calls("run", "rerun"))
        self.assertNotIn("correccion", [c[0] for c in self.engine.calls])
        self.assertEqual(len(self.gh.merged), 1)

    def test_no_new_plan_while_a_plan_pr_is_open(self) -> None:
        self.gh.prs[50] = {"number": 50, "title": "docs: diseño y plan de F8", "body": "",
                           "headRefName": "feature/auto-plan-2026-12-20", "state": "OPEN",
                           "labels": [{"name": "auto"}, {"name": "necesita-humano"}]}
        self.run_day()
        self.assertNotIn("planificador", [c[0] for c in self.engine.calls])

    def test_plan_branch_does_not_reuse_an_existing_name(self) -> None:
        subprocess.run(["git", "push", "-q", self.url, "HEAD:refs/heads/feature/auto-plan-2026-12-21"],
                       cwd=self.cfg.clon, check=True)
        plan = {"funcionalidad": "F1", "diseno": "d", "plan": "p",
                "issues": [{"titulo": "Uno", "cuerpo": "c", "depende_de": []}]}
        self.engine.push("planificador", _ok(plan))
        self.cfg = replace(self.cfg, tareas_por_dia=0)
        self.run_day()
        heads = [p["headRefName"] for p in self.gh.prs.values()]
        self.assertEqual(len(heads), 1)
        self.assertNotEqual(heads[0], "feature/auto-plan-2026-12-21")

    def test_feature_mode_runs_until_all_issues_are_merged(self) -> None:
        plan = {"funcionalidad": "F8", "diseno": "d", "plan": "p", "issues": [
            {"titulo": "Uno", "cuerpo": "c1", "depende_de": []},
            {"titulo": "Dos", "cuerpo": "c2", "depende_de": [0]},
            {"titulo": "Tres", "cuerpo": "c3", "depende_de": [1]},
            {"titulo": "Cuatro", "cuerpo": "c4", "depende_de": [2]},
        ]}
        self.engine.push("planificador", _ok(plan))
        self.cfg = replace(self.cfg, tareas_por_dia=1, hasta_funcionalidad=True)
        st = self.run_day()
        self.assertEqual(len(self.gh.merged), 5)  # docs PR + 4 issues, despite tareas_por_dia=1
        self.assertEqual([c[0] for c in self.engine.calls].count("planificador"), 1)
        self.assertTrue(any("F8" in x and "complet" in x for x in st.notas))

    def test_feature_mode_stops_when_the_rest_is_blocked(self) -> None:
        first = self.gh.add_issue("Uno")
        self.gh.add_issue("Dos", body=f"Depende de: #{first}")
        self.runner.cargo = [0, 1, 0, 1]  # the first issue fails twice
        self.cfg = replace(self.cfg, hasta_funcionalidad=True)
        st = self.run_day()
        self.assertEqual(self.gh.merged, [])
        self.assertNotIn("planificador", [c[0] for c in self.engine.calls])
        self.assertTrue(any("sin terminar" in x for x in st.notas))

    def test_merged_plan_without_saved_issues_plans_again(self) -> None:
        self.gh.prs[50] = {"number": 50, "title": "docs: diseño y plan de F8", "body": "",
                           "headRefName": "feature/auto-plan-2026-12-20", "state": "OPEN",
                           "labels": [{"name": "auto"}]}
        subprocess.run(["git", "push", "-q", self.url, "HEAD:refs/heads/feature/auto-plan-2026-12-20"],
                       cwd=self.cfg.clon, check=True)
        from orbit_auto.state import load_day, save_day
        st = load_day(self.cfg.estado, self.now.date().isoformat())
        st.planificador_usado = 1  # today's planning already spent
        save_day(self.cfg.estado, st)
        plan = {"funcionalidad": "F8", "diseno": "d", "plan": "p",
                "issues": [{"titulo": "Uno", "cuerpo": "c", "depende_de": []}]}
        self.engine.push("planificador", _ok(plan))
        self.cfg = replace(self.cfg, tareas_por_dia=0)
        self.run_day()
        self.assertIn(50, self.gh.merged)
        self.assertIn("planificador", [c[0] for c in self.engine.calls])

    def test_limit_hit_stops_day(self) -> None:
        self.gh.add_issue("A")
        self.gh.add_issue("B")
        self.engine.push("trabajador", _limit())
        st = self.run_day()
        self.assertEqual(len(self.engine.calls), 1)
        self.assertTrue(st.limite)
        self.assertEqual(self.gh.merged, [])

    def test_outside_window_does_nothing(self) -> None:
        self.gh.add_issue("A")
        st = self.run_day(datetime(2026, 12, 21, 9, 0))
        self.assertEqual(self.gh.calls, [])
        self.assertEqual(self.engine.calls, [])
        self.assertTrue(any("fuera de horario" in x for x in st.notas))

    def test_pause_file_stops(self) -> None:
        self.gh.add_issue("A")
        self.gh.paused_file = True
        st = self.run_day()
        self.assertEqual(self.engine.calls, [])
        self.assertIn("auto/PAUSA", st.pausa)

    def test_three_needs_human_in_a_row_pauses(self) -> None:
        self.gh.add_issue("A")
        save_day(self.cfg.estado, replace(load_day(self.cfg.estado, "2026-12-20"),
                                          eventos=["humano", "humano", "humano"]))
        st = self.run_day()
        self.assertEqual(self.engine.calls, [])
        self.assertTrue(st.pausa)
        self.assertTrue([i for i in self.gh.issues.values()
                         if "pausa" in [x["name"] for x in i["labels"]]])

    def test_respects_tareas_por_dia(self) -> None:
        for t in "ABCDE":
            self.gh.add_issue(t)
        st = self.run_day()
        self.assertEqual(len(self.gh.merged), 3)
        self.assertEqual(st.tareas_hechas, 3)

    def test_blocked_issue_skipped(self) -> None:
        a = self.gh.add_issue("A", labels=("otro",))  # open, not auto: blocks B
        b = self.gh.add_issue("B", body=f"Depende de: #{a}")
        c = self.gh.add_issue("C")
        self.cfg = replace(self.cfg, tareas_por_dia=1)
        st = self.run_day()
        self.assertEqual(st.integrados[0]["issue"], c)
        self.assertNotEqual(st.integrados[0]["issue"], b)

    # --- planner --------------------------------------------------------------

    def test_planner_creates_issues_with_real_numbers(self) -> None:
        plan = {"funcionalidad": "F1", "diseno": "d.md", "plan": "p.md", "issues": [
            {"titulo": "Uno", "cuerpo": "c1", "depende_de": []},
            {"titulo": "Dos", "cuerpo": "c2", "depende_de": [0]},
        ]}
        self.engine.push("planificador", _ok(plan))
        self.cfg = replace(self.cfg, tareas_por_dia=0)
        self.run_day()
        self.assertEqual(len(self.gh.merged), 1)  # docs PR
        created = [c for c in self.gh_calls("issue", "create") if "auto" in _flags(c, "--label")]
        self.assertEqual(len(created), 2)
        first = next(i for i in self.gh.issues.values() if i["title"] == "Uno")["number"]
        second_body = _flag(created[1], "--body")
        self.assertIn(f"Depende de: #{first}", second_body)
        self.assertIn("auto", _flags(created[1], "--label"))

    def test_planner_skipped_without_claude(self) -> None:
        self.runner.usage = USAGE_CLAUDE_LOW
        self.cfg = replace(self.cfg, sesiones_suscripcion_por_dia=0)
        st = self.run_day()
        self.assertNotIn("planificador", [c[0] for c in self.engine.calls])
        self.assertTrue(any("planific" in x for x in st.notas))

    def test_sunday_runs_godot_once(self) -> None:
        sunday = datetime(2026, 12, 20, 2, 30)
        self.cfg = replace(self.cfg, tareas_por_dia=0, planificador_por_dia=0)
        st = self.run_day(sunday)
        self.assertEqual([c[0] for c in self.engine.calls].count("godot"), 1)
        self.assertTrue(st.godot_hecho)
        self.run_day(sunday)
        self.assertEqual([c[0] for c in self.engine.calls].count("godot"), 1)

    # --- Claude decides -------------------------------------------------------

    def test_reviewer_uses_subscription_when_agy_claude_low(self) -> None:
        self.gh.add_issue("A")
        self.runner.usage = USAGE_CLAUDE_LOW
        self.cfg = replace(self.cfg, tareas_por_dia=1)
        st = self.run_day()
        review = [c for c in self.engine.calls if c[0] == "revisor"][0]
        self.assertEqual(review[1:], ("claude", "opus"))
        self.assertEqual(st.sesiones_suscripcion, 1)
        self.assertNotIn("gemini", " ".join(c[2] for c in self.engine.calls if c[0] == "revisor"))

    def test_no_claude_leaves_pr_waiting_then_merges_next_night(self) -> None:
        self.gh.add_issue("A")
        self.runner.usage = USAGE_CLAUDE_LOW
        self.cfg = replace(self.cfg, tareas_por_dia=1, sesiones_suscripcion_por_dia=0)
        st = self.run_day()
        self.assertEqual(self.gh.merged, [])
        self.assertTrue(any("esperando revisión" in a.get("motivo", "") for a in st.abiertos))
        self.runner.usage = USAGE_OK
        self.cfg = replace(self.cfg, tareas_por_dia=0)
        self.run_day(datetime(2026, 12, 22, 2, 30))
        self.assertEqual(len(self.gh.merged), 1)

    def test_lock_held_exits_quietly(self) -> None:
        from orbit_auto.state import RunLock
        self.gh.add_issue("A")
        self.cfg.estado.mkdir(parents=True, exist_ok=True)
        with RunLock(self.cfg.estado / "orbit-auto.lock"):
            st = self.run_day()
        self.assertEqual(self.engine.calls, [])
        self.assertTrue(any("otra ejecución" in x for x in st.notas))

    def test_reports_written_at_end(self) -> None:
        self.gh.add_issue("A")
        self.cfg = replace(self.cfg, tareas_por_dia=1)
        st = self.run_day()
        self.assertTrue((self.cfg.informes / "estado.md").exists())
        self.assertTrue((self.cfg.informes / "diario" / f"{st.fecha}.md").exists())
        self.assertTrue((self.cfg.informes / "semanal.md").exists())
        self.assertTrue([c for c in self.gh_calls("issue", "create")
                         if "resumen-diario" in _flags(c, "--label")])

    # --- regressions from the final review --------------------------------------

    def test_gh_error_mid_night_still_writes_reports(self) -> None:
        self.gh.add_issue("A")
        self.gh.fail_pr_create = True
        self.cfg = replace(self.cfg, tareas_por_dia=1)
        st = self.run_day()  # must not raise
        self.assertTrue(any("something went wrong" in x for x in st.notas))
        self.assertTrue((self.cfg.informes / "diario" / f"{st.fecha}.md").exists())
        self.assertEqual(st.trabajando_en, "")

    def test_no_session_starts_after_window_end(self) -> None:
        self.gh.add_issue("A")
        self.engine.push("revisor", _changes())
        from orbit_auto.pipeline import run_day

        def clock() -> datetime:  # the window closes while the implementer works
            return datetime(2026, 12, 21, 6, 50 if not self.engine.calls else 59) if not self.engine.calls \
                else datetime(2026, 12, 21, 7, 5)
        self.cfg = replace(self.cfg, tareas_por_dia=1)
        st = run_day(self.cfg, self.runner, clock, engine=self.engine, url=self.url)
        roles = [c[0] for c in self.engine.calls]
        self.assertEqual(roles, ["trabajador"])
        self.assertTrue(any("horario" in x for x in st.notas))

    def test_waiting_pr_needing_human_is_not_retried(self) -> None:
        n = self.gh.add_issue("A", labels=("auto", "necesita-humano"))
        self.gh.prs[50] = {"number": 50, "title": "A", "body": f"Closes #{n}", "state": "OPEN",
                           "headRefName": f"feature/auto-{n}-a",
                           "labels": [{"name": "auto"}, {"name": "necesita-humano"}]}
        self.cfg = replace(self.cfg, tareas_por_dia=0, planificador_por_dia=0)
        self.run_day()
        self.assertNotIn("revisor", [c[0] for c in self.engine.calls])

    def test_human_outcome_labels_the_pr(self) -> None:
        self.gh.add_issue("A")
        self.engine.push("revisor", _changes(), _changes())
        self.cfg = replace(self.cfg, tareas_por_dia=1)
        self.run_day()
        pr = next(iter(self.gh.prs.values()))
        self.assertIn("necesita-humano", [x["name"] for x in pr["labels"]])

    def test_pending_plan_kept_while_still_waiting(self) -> None:
        self.cfg.estado.mkdir(parents=True, exist_ok=True)
        plan = {"funcionalidad": "F1", "diseno": "d", "plan": "p",
                "issues": [{"titulo": "Uno", "cuerpo": "c", "depende_de": []}]}
        (self.cfg.estado / "plan-pendiente-60.json").write_text(json.dumps(plan))
        subprocess.run(["git", "push", "-q", "origin", "develop:feature/auto-plan-2026-12-20"],
                       cwd=self.cfg.clon, check=True)
        self.gh.prs[60] = {"number": 60, "title": "docs", "body": "x", "state": "OPEN",
                           "headRefName": "feature/auto-plan-2026-12-20", "labels": [{"name": "auto"}]}
        self.runner.usage = USAGE_CLAUDE_LOW
        self.cfg = replace(self.cfg, tareas_por_dia=0, planificador_por_dia=0,
                           sesiones_suscripcion_por_dia=0)
        self.run_day()
        self.assertTrue((self.cfg.estado / "plan-pendiente-60.json").exists())

    def test_large_diff_is_truncated_for_review(self) -> None:
        self.gh.add_issue("A")
        self.gh.diff = "+" + "x" * 300_000
        self.cfg = replace(self.cfg, tareas_por_dia=1)
        self.run_day()
        review = [p for (c, p) in zip(self.engine.calls, self.engine.prompts) if c[0] == "revisor"][0]
        self.assertLess(len(review), 100_000)
        self.assertIn("git diff origin/develop", review)

    def test_pr_touching_auto_rules_is_left_for_owner(self) -> None:
        self.gh.add_issue("A")
        self.engine.worker_file = "auto/orbit_auto/pipeline.py"
        self.cfg = replace(self.cfg, tareas_por_dia=1)
        st = self.run_day()
        self.assertEqual(self.gh.merged, [])
        pr = next(iter(self.gh.prs.values()))
        self.assertIn("necesita-humano", [x["name"] for x in pr["labels"]])
        self.assertTrue(any("reglas" in a.get("motivo", "") for a in st.abiertos))
        self.assertNotIn("humano", st.eventos)

    def test_status_says_working_while_planning(self) -> None:
        seen = {}
        self.engine.on_call = lambda name: seen.setdefault(
            name, (self.cfg.informes / "estado.md").read_text())
        self.cfg = replace(self.cfg, tareas_por_dia=0)
        self.run_day()
        self.assertTrue(seen["planificador"].startswith("🔧"))
        self.assertIn("planific", seen["planificador"].lower())

    def test_changes_without_list_use_reviewer_text(self) -> None:
        self.gh.add_issue("A")
        empty = SessionResult(True, False, "Falta el test de guardado con tildes.",
                              {"veredicto": "cambios", "problemas": []}, 3, 1, 1, 1.0, "")
        self.engine.push("revisor", empty, _approve())
        self.cfg = replace(self.cfg, tareas_por_dia=1)
        self.run_day()
        fix = [p for (c, p) in zip(self.engine.calls, self.engine.prompts) if c[0] == "correccion"][0]
        self.assertIn("Falta el test de guardado con tildes.", fix)

    def test_plan_kept_when_its_pr_needs_human(self) -> None:
        plan = {"funcionalidad": "F8", "diseno": "d", "plan": "p",
                "issues": [{"titulo": "Uno", "cuerpo": "c", "depende_de": []}]}
        self.engine.push("planificador", _ok(plan))
        self.engine.push("revisor", _changes(), _changes())
        self.cfg = replace(self.cfg, tareas_por_dia=0)
        self.run_day()
        pr = next(iter(self.gh.prs))
        self.assertTrue((self.cfg.estado / f"plan-pendiente-{pr}.json").exists())

    def test_notes_are_trimmed(self) -> None:
        self.gh.add_issue("A")
        self.engine.push("trabajador", SessionResult(False, False, "", None, 0, 0, 0, 0.0, "E" * 50_000),
                         SessionResult(False, False, "", None, 0, 0, 0, 0.0, "E" * 50_000))
        self.cfg = replace(self.cfg, tareas_por_dia=1)
        st = self.run_day()
        self.assertTrue(all(len(x) <= 600 for x in st.notas))
        self.assertTrue(all(len(h["motivo"]) <= 600 for h in st.necesita_humano))

    def test_tasks_budget_survives_a_second_run_same_day(self) -> None:
        for t in "AB":
            self.gh.add_issue(t)
        self.cfg = replace(self.cfg, tareas_por_dia=1)
        self.run_day()
        self.run_day()
        self.assertEqual(len(self.gh.merged), 1)


if __name__ == "__main__":
    unittest.main()
