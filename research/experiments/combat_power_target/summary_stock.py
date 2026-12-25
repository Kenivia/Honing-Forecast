"""Gems with owned stock (README): python summary_stock.py <outputs of gem_target stock>. As summary_gems.py, by stock."""
import json, sys
import numpy as np

sys.stdout.reconfigure(encoding="utf-8")
UNIT = 0.005
RULES = {"rule": "stock counted", "no stock": "stock ignored", "slope": "price from the costs", "one price": "one price, best in hindsight"}
last = {}
for p in sys.argv[1:]:
    for l in open(p):
        if l.endswith("}\n"):
            r = json.loads(l)
            if r["gems"] >= last.get((r["name"], r["stock"]), {"gems": 0})["gems"]:
                last[r["name"], r["stock"]] = r
rows = []
for r in last.values():
    for t in (0.5, 1, 2, 4):
        # targets within 0.25 %CP, averaged, as the cost goes in steps
        ds = [d for d in range(int((t - 0.25) / UNIT), int((t + 0.25) / UNIT) + 1) if d < len(r["best"])]
        if len(ds) > 40:
            row = {k: np.mean([r[k][d] for d in ds]) for k in ("sure", "best", "nothing owned", "rule", "no stock", "slope")}
            row["one price"] = np.mean([min(o[d] for o in r["one price"]) for d in ds])
            assert all(row[k] > row["best"] - 1 for k in RULES), r["name"]
            rows.append({"name": r["name"], "stock": r["stock"], "target": t, **row})


def table(key):
    print(f"\n| {key} | cases | without gems | the best saves | " + " | ".join(RULES.values()) + " |")
    for k in sorted({r[key] for r in rows}):
        v = [r for r in rows if r[key] == k]
        at = lambda x: np.array([r[x] for r in v])
        save = at("sure") - at("best")
        out = f"| {k} | {len(v)} | {at('sure').mean() / 1e3:.0f}k | {save.mean() / 1e3:.1f}k"
        for x in RULES:
            lost = at(x) - at("best")
            out += f" | {lost.mean() / 1e3:.1f}k ({100 * lost.sum() / save.sum():.0f}%), 90th {np.percentile(lost, 90) / 1e3:.0f}k, worst {lost.max() / 1e3:.0f}k, worse than no gems {np.mean(at(x) > at('sure') + 1):.0%}"
        print(out + " |")


print(len(last), "accounts and stocks")
table("stock")
table("target")
for x in ("rule", "no stock"):
    print("\nworst by", RULES[x])
    for r in sorted(rows, key=lambda r: r["best"] - r[x])[:6]:
        print(r["name"], "|", r["stock"], "|", r["target"], "|", ", ".join(f"{k} {v / 1e3:.0f}k" for k, v in r.items() if isinstance(v, float) and k != "target"))
