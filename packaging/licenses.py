#!/usr/bin/env python3
"""Writes the licence notices of every crate inside the binaries (shipped with the installers).

Usage: licenses.py <target triple> <output file> [program...] (default: motor-cli motor-studio)
Fails if a crate has a licence outside ALLOWED, so nothing unexpected gets shipped.
"""
import json, re, subprocess, sys
from pathlib import Path

ALLOWED = {
    "MIT", "MIT-0", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause", "BSD-3-Clause",
    "ISC", "Zlib", "0BSD", "Unlicense", "CC0-1.0", "BSL-1.0", "Unicode-3.0", "OFL-1.1", "MPL-2.0",
    "Ubuntu-font-1.0", "LicenseRef-UFL-1.0", "CDLA-Permissive-2.0",
}


def allowed(expr):
    """True if some choice of the SPDX expression uses only ALLOWED licences."""
    names = r"[A-Za-z0-9.\-]+(?: WITH [A-Za-z0-9.\-]+)?"
    code = re.sub(
        names,
        lambda m: m[0].lower() if m[0] in ("AND", "OR") else str(m[0] in ALLOWED),
        expr.replace("/", " OR "),
    )
    return eval(code, {"__builtins__": {}})  # only True/False/and/or/() are left


def main(target, out, *programs):
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target]))
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    todo = [i for i in meta["workspace_members"]
            if packages[i]["name"] in (programs or ("motor-cli", "motor-studio"))]
    seen = set(todo)
    while todo:  # normal dependencies only: build and test crates are not in the binaries
        for dep in nodes[todo.pop()]["deps"]:
            if dep["pkg"] not in seen and any(k["kind"] is None for k in dep["dep_kinds"]):
                seen.add(dep["pkg"])
                todo.append(dep["pkg"])
    crates = sorted((packages[i] for i in seen if packages[i]["source"]),
                    key=lambda p: (p["name"], p["version"]))
    bad = [f'{p["name"]} {p["version"]}: {p["license"]}' for p in crates
           if not p["license"] or not allowed(p["license"])]
    if bad:
        sys.exit("licences to review before shipping:\n  " + "\n  ".join(bad))

    parts = ["Orbit Engine includes the following third-party software.\n"]
    for p in crates:
        parts.append(f'{"=" * 78}\n{p["name"]} {p["version"]} - {p["license"]}\n{p["repository"] or ""}\n')
        for f in sorted(Path(p["manifest_path"]).parent.iterdir()):
            if f.is_file() and re.match(r"(?i)(licen[cs]e|copying|notice|unlicense)", f.name):
                parts.append(f'--- {f.name}\n{f.read_text(errors="replace").strip()}\n')
    root = Path(meta["workspace_root"])
    extra = sorted((root / "LICENSES").glob("*.txt"))
    extra += sorted((root / "crates").glob("*/assets/fonts/*.txt"))
    for f in extra:
        parts.append(f'{"=" * 78}\n{f.stem}\n\n{f.read_text().strip()}\n')
    Path(out).write_text("\n".join(parts), encoding="utf-8")
    print(f"{len(crates)} crates -> {out}")


main(*sys.argv[1:])
