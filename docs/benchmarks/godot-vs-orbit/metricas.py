import json, glob, os, sys
B = os.path.dirname(os.path.abspath(__file__))
rows = {}
for engine in ("orbit", "godot"):
    for task in ("crear", "cambiar"):
        runs = []
        for n in (1, 2, 3):
            d = json.load(open(f"{B}/resultados/{engine}-{n}-{task}.json"))
            u = d["modelUsage"].values()
            s = lambda k: sum(m.get(k, 0) for m in u)
            r = dict(new=s("inputTokens") + s("cacheCreationInputTokens"), read=s("cacheReadInputTokens"),
                     out=s("outputTokens"), cost=d["total_cost_usd"], turns=d["num_turns"],
                     secs=d["duration_ms"] / 1000, ok=not d["is_error"], denied=len(d["permission_denials"]))
            r["total"] = r["new"] + r["read"] + r["out"]
            runs.append(r)
            print(engine, task, n, {k: (round(v, 3) if isinstance(v, float) else v) for k, v in r.items()})
        rows[engine, task] = {k: sum(r[k] for r in runs) / 3 for k in ("new", "read", "out", "total", "cost", "turns", "secs")}
print("--- means")
for k, v in rows.items():
    print(*k, {a: round(b, 3) for a, b in v.items()})
print("--- ratios godot/orbit")
for task in ("crear", "cambiar"):
    print(task, {a: round(rows["godot", task][a] / rows["orbit", task][a], 2) for a in rows["orbit", task]})
