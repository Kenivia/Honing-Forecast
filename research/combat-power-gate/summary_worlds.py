"""python summary_worlds.py <files>: what `worlds` wrote: how much dearer than the best choice of the next part each way to choose is"""
import json, sys
import numpy as np
R = [r for f in sys.argv[1:] for r in map(json.loads, open(f)) if r["best"] > 0.3]
best = np.array([r["best"] for r in R])
def row(name, x, some=None):
    some = np.ones(len(R), bool) if some is None else some
    x, b = np.array(x)[some], best[some]
    q = 100 * x / b
    print(f"  {name:28} n {len(q):5} mean case {q.mean():6.2f} ±{q.std()/len(q)**.5:.2f}  pooled {100*x.sum()/b.sum():6.2f}  p95 {np.quantile(q,.95):6.2f}  worst {q.max():6.1f}  over 1%: {100*(q>1).mean():4.1f}%")
print("against the best choice of parts, % of its gold")
row("changing over at will", [r["free"] - r["best"] for r in R])
row("no system split", [r["whole"] - r["best"] for r in R])
row("only levels split", [r["levels split"] - r["best"] for r in R])
for k in R[0]["by levels split"]: row("only levels split, " + k, [r["levels split"] - r["best"] + r["by levels split"][k] for r in R])
names = list(R[0]["by"])
for k in names: row(k, [r["by"][k] for r in R])
owned = np.array([sum(o > 0 for o in r["owned"]) for r in R])
far = np.array([r["need"] / max(1, r.get("most", r["need"])) for r in R])
prog = np.array([np.mean(r["progress"]) for r in R])
kinds = {"nothing owned": owned == 0, "one owned": owned == 1, "all owned": owned == 3, "costs alike": np.array([r["close"] for r in R]), "second: keep": np.array([r["second"] == "keep" for r in R]), "second: levels": np.array([r["second"] == "levels" for r in R]), "early on": prog < .35, "late": prog > .65,
         "need under 10": np.array([r["need"] < 10 for r in R]), "need over 25": np.array([r["need"] > 25 for r in R])}
show = [k for k in names if k in ("most luck", "LKPkpl", "KkPpLl")] + [k for k in names if k.startswith("rule")]
for kind, some in kinds.items():
    print(kind)
    for k in show: row(k, [r["by"][k] for r in R], some)
