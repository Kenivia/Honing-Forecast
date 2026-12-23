"""Two runs of budget_gems on the same scenarios, budgets and luck: python summary_pair.py <base> <new>...
%CP of new - base with its standard error across scenarios, and how much faster a play is."""
import json
import sys
from collections import defaultdict


def load(f):
    rows = map(json.loads, open(f, encoding="utf-8"))
    return {(r["name"], r["j"], r["play"]): r for r in rows if "policy" in r}


def mean_se(x):
    m = sum(x) / len(x)
    return m, (sum((a - m) ** 2 for a in x) / (len(x) - 1) / len(x)) ** 0.5


base = load(sys.argv[1])
for f in sys.argv[2:]:
    new = load(f)
    keys = sorted(set(base) & set(new))
    same = all(abs(base[k]["budget"] - new[k]["budget"]) < 1e-3 for k in keys)
    print(f"\n{f} against {sys.argv[1]}: {len(keys)} plays of {len(base)} and {len(new)}, same budgets: {same}")
    by = defaultdict(list)
    for k in keys:
        by[k[0]].append(k)
    diff = {n: sum(new[k]["score"] - base[k]["score"] for k in ks) / len(ks) for n, ks in by.items()}
    m, se = mean_se(list(diff.values()))
    total = sum(base[k]["score"] for k in keys) / len(keys)
    print(f"all: {m:+.4f} +- {se:.4f} %CP of {total:.3f} ({100 * m / total:+.2f}%)")
    for j in range(4):
        d = [sum(new[k]["score"] - base[k]["score"] for k in ks if k[1] == j) / sum(k[1] == j for k in ks) for ks in by.values()]
        print("  budget {}: {:+.4f} +- {:.4f}".format(j, *mean_se(d)))
    worst = sorted(diff.items(), key=lambda x: x[1])
    print("  worst", [(n, round(d, 4)) for n, d in worst[:4]], "best", [(n, round(d, 4)) for n, d in worst[-4:]])
    for title, ks in [("without mixed48", [k for k in keys if k[0] != "mixed48"]), ("mixed48", by["mixed48"])]:
        a, b = (sum(x[k]["secs"] for k in ks) / max(len(ks), 1) for x in (base, new))
        print(f"  {title}: {a:.1f} -> {b:.1f} s a play, {a / max(b, 1e-9):.1f}x")
