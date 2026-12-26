#!/usr/bin/env python3
"""Says whether both sides of a stopped rebase only add, so that keeping both is safe.

  only-adds.py   Run in the repository while git is stopped at a conflict, before `git add`.
                 Compares each side of every conflict with their common base. Exit 0: both sides
                 keep every base line, in order, in all of them. Exit 1: some side deletes or
                 changes something, or there is nothing to compare; the reason is printed.

The one change inside a line that counts as adding: more names in the same one-line `use a::{b, c};`.
shortcut: `use` lists split over several lines are compared line by line, so a reflowed list says no.
"""

import re
import subprocess
import sys

MARK = 60  # a file with a line like these markers gets a no
USE = re.compile(r"(\s*(?:pub(?:\([^)]*\))? )?use [\w:]+::)\{([^{}]*)\};\s*")


def keeps(old, new):
    """Whether line `new` is `old`, or the same `use` with more names."""
    if old == new:
        return True
    a, b = USE.fullmatch(old), USE.fullmatch(new)
    return bool(a and b and a[1] == b[1]
                and {n.strip() for n in a[2].split(",")} <= {n.strip() for n in b[2].split(",")})


def lost(base, side):
    """First base line that `side` no longer has, in order; None if it only adds."""
    lines = iter(side)
    return next((old for old in base if not any(keeps(old, new) for new in lines)), None)


def conflicts(ours, base, theirs):
    """(ours, base, theirs) lines of each conflict between three blobs."""
    for blob in (ours, base, theirs):
        text = subprocess.run(["git", "cat-file", "blob", blob], check=True, stdout=subprocess.PIPE).stdout
        if re.search(rb"^([<|=>])\1{%d}" % (MARK - 1), text, re.M):
            sys.exit(f"No: a conflicted file has a line that starts with {MARK} marker characters")
    merged = subprocess.run(
        ["git", "merge-file", "-p", "--object-id", "--diff3", "--diff-algorithm=histogram",
         f"--marker-size={MARK}", ours, base, theirs], stdout=subprocess.PIPE)
    if merged.returncode > 127:
        sys.exit("No: git cannot compare a conflicted file (binary?)")
    found, part = [], None
    for line in merged.stdout.decode("utf-8", "surrogateescape").split("\n"):
        if line.startswith("<" * MARK):
            found.append(([], [], []))
            part = 0
        elif line.startswith("|" * MARK):
            part = 1
        elif line.startswith("=" * MARK):
            part = 2
        elif line.startswith(">" * MARK):
            part = None
        elif part is not None:
            found[-1][part].append(line)
    return found


def main():
    files = {}
    listed = subprocess.run(["git", "ls-files", "-u", "-z", "--full-name", "--", ":/"],
                            check=True, stdout=subprocess.PIPE).stdout
    for entry in filter(None, listed.decode("utf-8", "surrogateescape").split("\0")):
        info, path = entry.split("\t", 1)
        mode, blob, stage = info.split()
        files.setdefault(path, {})[stage] = (mode, blob)
    if not files:
        sys.exit("No: there are no conflicted files")
    for path, stages in files.items():
        if len(stages) != 3:
            sys.exit(f"No: {path}: one side created, deleted or renamed the whole file")
        if len({mode for mode, _ in stages.values()}) != 1 or not stages["1"][0].startswith("100"):
            sys.exit(f"No: {path}: not a regular file, or its mode changed")
        found = conflicts(*(stages[s][1] for s in "213"))
        if not found:
            sys.exit(f"No: {path}: the conflict could not be reproduced")
        for ours, base, theirs in found:
            for name, side in (("develop", ours), ("the PR", theirs)):
                line = lost(base, side)
                if line is not None:
                    sys.exit(f"No: {path}: {name} deletes or changes: {line.strip() or '(blank line)'}")
        print(f"{path}: both sides only add ({len(found)} conflicts)")


if __name__ == "__main__":
    main()
