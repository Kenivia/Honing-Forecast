"""How much the seed of the gems' sampled finishes moves a result, and whether more finishes help:
python summary_seeds.py <folder of f<futures>-s<seed>.jsonl>. Every run has the same plays, so a
scenario at a budget is a table seed x play: the seeds' real spread is what their means vary by beyond
the noise left in the plays (two-way analysis of variance)."""
import glob
import json
import re
import sys
from collections import defaultdict

runs = defaultdict(dict)  # futures -> seed -> (name, j, play) -> row
for f in glob.glob(sys.argv[1] + "/f*-s*.jsonl"):
    n, seed = map(int, re.search(r"f(\d+)-s(\d+)\.jsonl", f).groups())
    rows = map(json.loads, open(f, encoding="utf-8"))
    runs[n][seed] = {(r["name"], r["j"], r["play"]): r for r in rows if "policy" in r}

mean = lambda x: sum(x) / len(x)


def se(x):
    m = mean(x)
    return (sum((a - m) ** 2 for a in x) / (len(x) - 1) / len(x)) ** 0.5


first = next(iter(next(iter(runs.values())).values()))
cells = sorted({k[:2] for k in first})
plays = sorted({k[2] for k in first})
names = sorted({c[0] for c in cells})
JS = sorted({c[1] for c in cells})


def spread(n, cell):
    """(variance of the seeds' true means, variance of one play's leftover noise, mean)"""
    t = [[runs[n][s][(*cell, p)]["score"] for p in plays] for s in sorted(runs[n])]
    S, P, m = len(t), len(plays), mean([mean(r) for r in t])
    rows, cols = [mean(r) for r in t], [mean([r[p] for r in t]) for p in range(P)]
    between = P * sum((r - m) ** 2 for r in rows) / (S - 1)
    rest = sum((t[s][p] - rows[s] - cols[p] + m) ** 2 for s in range(S) for p in range(P)) / ((S - 1) * (P - 1))
    return (between - rest) / P, rest, m


out = {n: {c: spread(n, c) for c in cells} for n in sorted(runs)}
print(f"{len(names)} scenarios, {len(JS)} budgets, {len(plays)} plays, seeds {[sorted(r) for r in runs.values()]}")
for n in out:
    print(f"\n{n} futures: mean {mean([v[2] for v in out[n].values()]):.4f} %CP, "
          f"{mean([r['secs'] for s in runs[n].values() for r in s.values()]):.1f} s a play")
    print("  by seed", {s: round(mean([r["score"] for r in x.values()]), 4) for s, x in sorted(runs[n].items())})
    for j in [None, *JS]:
        v = [x for c, x in out[n].items() if j is None or c[1] == j]
        real = mean([x[0] for x in v])
        noise = mean([x[1] for x in v]) / len(plays)
        print(f"  budget {'all' if j is None else j}: real sd between seeds {max(real, 0) ** 0.5:.4f}"
              f"{' (under 0)' if real < 0 else ''}, noise of a mean of {len(plays)} plays {noise ** 0.5:.4f}")
    top = sorted(out[n].items(), key=lambda x: -x[1][0])[:6]
    print("  largest", [(c[0], c[1], round(max(x[0], 0) ** 0.5, 3), "noise", round((x[1] / len(plays)) ** 0.5, 3)) for c, x in top])

few, many = min(out), max(out)
print(f"\n{many} - {few} futures, %CP (se across scenarios)")
for j in [None, *JS]:
    d = [mean([out[many][c][2] - out[few][c][2] for c in cells if c[0] == a and (j is None or c[1] == j)]) for a in names]
    print(f"  budget {'all' if j is None else j}: {mean(d):+.4f} +- {se(d):.4f}")
d = {a: mean([out[many][c][2] - out[few][c][2] for c in cells if c[0] == a]) for a in names}
print("  by scenario", {a: round(x, 4) for a, x in sorted(d.items(), key=lambda x: x[1])})
by_seed = [mean([runs[many][s][k]["score"] - runs[few][s][k]["score"] for k in first]) for s in sorted(runs[few]) if s in runs[many]]
print("  by seed", [round(x, 4) for x in by_seed])
