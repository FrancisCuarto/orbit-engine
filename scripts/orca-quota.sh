#!/usr/bin/env bash
# Exit 0 only if every quota the dev automation spends has at least MIN% left (default 25):
# the Claude Code subscription (5-hour session and weekly, as read by Orca) and agy's Gemini
# pool (five-hour and weekly). agy's "Claude and GPT" pool is not gated: the automation doesn't use it.
# Prints one line per quota. Dev tooling only; not part of the shipped engine.
set -euo pipefail
min="${1:-25}"
usage="$(timeout 60 agy usage 2>/dev/null || true)"
MIN="$min" AGY_USAGE="$usage" python3 -I - <<'PY'
import json, os, sys, time
mn, now, ok = int(os.environ["MIN"]), time.time(), True
def check(name, left, note=""):
    global ok
    good = left is not None and left >= mn
    ok &= good
    print(f"{'OK ' if good else 'NO '} {name}: {'?' if left is None else f'{left}%'} libre {note}".rstrip())
try:
    series = json.load(open(os.path.expanduser("~/.config/orca/orca-usage-readings.json")))["series"]
except (OSError, ValueError, KeyError):
    series = {}
for win in ("session", "weekly"):
    pts = series.get(f"local|claude|default|{win}", {}).get("points")
    if not pts:
        check(f"Claude {win}", None, "(Orca no tiene lecturas)"); continue
    t, used, reset = pts[-1]
    if reset and reset < now:
        check(f"Claude {win}", 100, "(ventana renovada)")
    elif now - t > 3 * 3600:
        check(f"Claude {win}", None, "(lectura de Orca con más de 3 h)")
    else:
        check(f"Claude {win}", 100 - used)
gem = [l.split("\t") for l in os.environ["AGY_USAGE"].splitlines() if l.lower().startswith("gemini")]
if not gem:
    check("agy Gemini", None, "(agy usage no respondió)")
for cols in gem:
    pct = next((c for c in cols if c.strip().endswith("%")), None)
    check(f"agy {cols[0]} · {cols[1].replace(' Limit Remaining', '')}", int(float(pct.strip(" %"))) if pct else None)
sys.exit(0 if ok else 1)
PY
