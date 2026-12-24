"""Runs the real scripts/only-adds.py on real git conflicts in a temporary repository."""

from __future__ import annotations

from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[2] / "scripts" / "only-adds.py"
BASE = "use a::{b, d};\nuse r::{x};\n\nfn one() {\n    1\n}\n"


class OnlyAdds(unittest.TestCase):
    def check_sides(self, develop, pr, base=BASE, cwd="."):
        """Rebases a commit with `pr` onto one with `develop`; None deletes the file."""
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        repo = Path(tmp.name)

        def git(*args, ok=True):
            return subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *args], cwd=repo,
                                  check=ok, capture_output=True, text=True)

        def commit(content):
            path = repo / "f.rs"
            if content is None:
                path.unlink(missing_ok=True)
            else:
                path.write_bytes(content if isinstance(content, bytes) else content.encode())
            git("add", "-A")
            git("commit", "-q", "--allow-empty", "-m", "x")

        git("init", "-q", "-b", "develop")
        commit(base)
        git("checkout", "-q", "-b", "pr")
        commit(pr)
        git("checkout", "-q", "develop")
        commit(develop)
        git("checkout", "-q", "pr")
        self.assertNotEqual(git("rebase", "develop", ok=False).returncode, 0, "expected a conflict")
        (repo / cwd).mkdir(exist_ok=True)
        r = subprocess.run([sys.executable, "-I", str(SCRIPT)], cwd=repo / cwd, capture_output=True, text=True)
        self.assertNotIn("Traceback", r.stderr)
        return r.returncode, r.stdout + r.stderr

    def yes(self, *args, **kw):
        code, out = self.check_sides(*args, **kw)
        self.assertEqual(code, 0, out)

    def no(self, why, *args, **kw):
        code, out = self.check_sides(*args, **kw)
        self.assertEqual(code, 1, out)
        self.assertIn(why, out)

    def test_both_add_a_block_at_the_same_place(self):
        self.yes(BASE + "\nfn two() {\n    2\n}\n", BASE + "\nfn three() {\n    3\n}\n")

    def test_names_added_to_neighbouring_use_lines(self):
        self.yes(BASE.replace("{b, d}", "{b, c, d}"), BASE.replace("{x}", "{w, x}"))

    def test_lines_that_look_like_markers_are_content(self):
        self.yes(BASE + "=======\n// a\n", BASE + "<<<<<<< b\n// b\n")

    def test_lines_as_long_as_the_markers_are_for_a_human(self):
        rule = "=" * 60 + "\n"
        self.no("marker characters", "dev\n", "pr\n", base=rule + "old\n")
        self.no("marker characters", "a\nold\n" + rule + "old\n", "a\nchanged\n", base="a\nold\n")

    def test_a_subfolder_sees_every_conflict(self):
        self.no("f.rs: develop deletes or changes: old", "dev\n", "pr\n", base="old\n", cwd="sub")

    def test_a_changed_line_is_not_adding(self):
        self.no("the PR deletes or changes: 1", BASE.replace("    1\n", "    1\n    // a\n"),
                BASE.replace("    1\n", "    2\n"))
        self.no("develop deletes or changes: 1", BASE.replace("    1\n", "    1 + 1\n"),
                BASE.replace("    1\n", "    1\n    // a\n"))

    def test_a_deleted_or_moved_line_is_not_adding(self):
        self.no("deletes or changes", BASE.replace("    1\n", ""), BASE.replace("    1\n", "    1\n    // a\n"))
        base = "a\nb\n"
        self.no("develop deletes or changes", "b\na\n", "a\nx\nb\n", base=base)

    def test_a_removed_or_renamed_import_is_not_adding(self):
        self.no("develop deletes or changes: use a", BASE.replace("{b, d}", "{b, c}"), BASE.replace("{b, d}", "{b, d, e}"))
        self.no("the PR deletes or changes: use a", BASE.replace("{b, d}", "{b, c, d}"),
                BASE.replace("use a::{b, d}", "use z::{b, d}"))

    def test_one_bad_conflict_among_good_ones_says_no(self):
        body = "".join(f"line {i}\n" for i in range(20))
        self.no("the PR deletes or changes: line 19", "top a\n" + body.replace("line 19\n", "line 19\nend\n"),
                "top b\n" + body.replace("line 19\n", "changed\n"), base=body)

    def test_whole_files_and_binaries_are_for_a_human(self):
        self.no("whole file", None, BASE + "// a\n")
        self.no("whole file", "a\n", "b\n", base=None)
        self.no("binary", b"\0a\n", b"\0b\n", base=b"\0\n")

    def test_no_conflict_is_not_a_yes(self):
        with tempfile.TemporaryDirectory() as repo:
            subprocess.run(["git", "init", "-q", repo], check=True)
            r = subprocess.run([sys.executable, "-I", str(SCRIPT)], cwd=repo, capture_output=True, text=True)
            self.assertEqual(r.returncode, 1)
            self.assertIn("no conflicted files", r.stderr)


if __name__ == "__main__":
    unittest.main()
