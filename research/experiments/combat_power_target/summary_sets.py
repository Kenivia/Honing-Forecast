"""Owned stock (README): python summary_sets.py <outputs of target_sets run>. What each way of choosing costs over the best
plan found, and how far that could be from the bound no player can beat."""
import collections, json, sys
import numpy as np

sys.stdout.reconfigure(encoding="utf-8")
rows = [json.loads(l) for p in sys.argv[1:] for l in open(p) if l.endswith("}\n")]
WAYS = {"market": "market prices", "juiced": "market's set, juice for the stock", "once": "priced again once", "again": "priced again, up to 6 times", "tuned": "prices tuned", "swapped": "market's plan improved by swaps"}
for r in rows:
    assert r["bound"] <= r["best"] + 1, r


def line(name, v):
    """losses in gold and as a share of the best plan's cost; cheap cases (under 20k) only count in gold"""
    best = np.array([r["best"] for r in v])
    out = f"| {name} | {len(v)} | {best.mean() / 1e3:.0f}k"
    for w in WAYS:
        lost = np.array([r[w] for r in v]) - best
        big = best > 2e4
        pct = 100 * lost[big] / best[big] if big.any() else np.zeros(1)
        out += f" | {100 * lost.sum() / best.sum():.1f}% / {np.percentile(pct, 90):.0f}% / {pct.max():.0f}% / {lost.max() / 1e3:.0f}k"
    gap = best - np.array([r["bound"] for r in v])
    return out + f" | {100 * gap.sum() / best.sum():.1f}% |"


def table(title, key, order=None):
    groups = collections.defaultdict(list)
    for r in rows:
        groups[key(r)].append(r)
    print(f"\n{title}: loss over all / 90th percentile / worst / worst in gold\n| | cases | best plan | " + " | ".join(WAYS.values()) + " | best plan over the bound |")
    for k in order or sorted(groups, key=str):
        print(line(k, groups[k]))


table("All", lambda r: "all")
table("By stock", lambda r: r["stock"])
table("By target", lambda r: r["target"])
table("By role", lambda r: r["name"].split()[0])
owned = [r for r in rows if r["stock"] != "nothing"]
print("\nshare of cases where the market's set differs from the best plan's:", *(f"{t}: {np.mean([r['sets'][0] != r['sets'][2] for r in owned if r['target'] == t]):.0%}" for t in sorted({r["target"] for r in rows})))
for w in ("market", "tuned", "swapped"):
    print("\nworst by", w)
    for r in sorted(owned, key=lambda r: r["best"] - r[w])[:8]:
        print(f"{r['name']} | {r['target']} | {r['stock']} | nothing owned {r['bare'] / 1e3:.0f}k, " + ", ".join(f"{k} {r[k] / 1e3:.0f}k" for k in (*WAYS, "best", "bound")), r["sets"])
