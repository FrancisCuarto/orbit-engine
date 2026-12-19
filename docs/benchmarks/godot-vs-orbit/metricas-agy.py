#!/usr/bin/env python3
"""Summarise agy benchmark runs: tokens (from agy's JSON), turns, time, tool calls (from transcripts)."""
import json, glob, os, collections, statistics as st
A = os.path.dirname(os.path.abspath(__file__))
rows = []
for f in sorted(glob.glob(f"{A}/resultados/*-*-*.json")):
    eng, n, task = os.path.basename(f)[:-5].split("-")
    try: d = json.load(open(f))
    except Exception: print("bad", f); continue
    u = d.get("usage", {})
    tools = collections.Counter(); steps = 0
    for t in glob.glob(f"{A}/home-{eng}-{n}-{task}/.gemini/antigravity-cli/brain/*/.system_generated/logs/transcript.jsonl"):
        for l in open(t):
            j = json.loads(l); steps += j.get("type") == "PLANNER_RESPONSE"
            for c in j.get("tool_calls") or []:
                name = c["name"]
                if name == "call_mcp_tool": name = "mcp:" + json.loads(c["args"]["ToolName"])
                tools[name] += 1
    rows.append(dict(eng=eng, n=n, task=task, ok=d.get("status") == "SUCCESS", turns=steps,
        secs=round(d.get("duration_seconds", 0)), inp=u.get("input_tokens", 0), cache=u.get("cache_read_tokens", 0),
        out=u.get("output_tokens", 0), think=u.get("thinking_tokens", 0), total=u.get("input_tokens", 0) + u.get("cache_read_tokens", 0) + u.get("output_tokens", 0),
        calls=sum(tools.values()), tools=dict(tools.most_common())))
for r in rows:
    print(f"{r['eng']:5} {r['n']} {r['task']:7} ok={r['ok']} turns={r['turns']} t={r['secs']}s in={r['inp']} cache={r['cache']} out={r['out']} think={r['think']} total={r['total']} calls={r['calls']}")
print()
for eng in ("orbit", "godot"):
    per = collections.defaultdict(dict)
    for r in rows:
        if r["eng"] == eng: per[r["n"]][r["task"]] = r
    full = [v for v in per.values() if len(v) == 2]
    if not full: continue
    s = lambda k: st.mean(v["crear"][k] + v["cambiar"][k] for v in full)
    tools = collections.Counter()
    for v in full:
        for r in v.values(): tools.update(r["tools"])
    print(f"{eng}: {len(full)} pares completos | total {s('total'):,.0f} tok (entrada {s('inp'):,.0f}, caché {s('cache'):,.0f}, salida {s('out'):,.0f}, de ella pensamiento {s('think'):,.0f}) | turnos {s('turns'):.1f} | {s('secs'):.0f}s | llamadas {s('calls'):.1f}")
    print("   ", dict(tools.most_common(8)))
