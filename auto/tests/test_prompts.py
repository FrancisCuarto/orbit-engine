"""Tests for role prompt templates and output schemas."""

from __future__ import annotations

import json
import re
import unittest
from pathlib import Path

from orbit_auto.engine import PROMPTS_DIR, render_prompt

KNOWN = {"issue_numero", "issue_titulo", "issue_cuerpo", "roadmap", "hechas",
         "en_curso", "problemas", "diff"}


class RenderPromptTests(unittest.TestCase):
    def test_render_prompt_fills_values(self) -> None:
        text = render_prompt("trabajador", issue_numero="7", issue_titulo="t", issue_cuerpo="c")
        self.assertIn("Refs #7", text)
        self.assertIn("CLAUDE.md", text)
        left = {m for m in re.findall(r"\{(\w+)\}", text) if m in KNOWN}
        self.assertEqual(left, set())

    def test_render_prompt_missing_value(self) -> None:
        with self.assertRaises(KeyError):
            render_prompt("trabajador", issue_numero="7", issue_titulo="t")

    def test_value_with_braces_is_not_reexpanded(self) -> None:
        text = render_prompt("correccion", problemas="fn x() { y }")
        self.assertIn("fn x() { y }", text)

    def test_all_templates_render(self) -> None:
        values = {k: "x" for k in KNOWN}
        for name in ("planificador", "godot", "trabajador", "correccion", "revisor"):
            with self.subTest(name=name):
                text = render_prompt(name, **values)
                self.assertIn("CLAUDE.md", text)
                self.assertIn("push", text)

    def test_schemas_are_valid_json(self) -> None:
        for name in ("planificador", "trabajador", "revisor"):
            with self.subTest(name=name):
                data = json.loads((PROMPTS_DIR / "schemas" / f"{name}.json").read_text())
                self.assertEqual(data["type"], "object")
                self.assertFalse(data["additionalProperties"])

    def test_revisor_schema_verdict_enum(self) -> None:
        data = json.loads((PROMPTS_DIR / "schemas" / "revisor.json").read_text())
        self.assertEqual(data["properties"]["veredicto"]["enum"], ["aprobado", "cambios"])


if __name__ == "__main__":
    unittest.main()
