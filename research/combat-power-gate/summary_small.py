"""python summary_small.py <small.jsonl>...: exact small cases, by how many cores are owned against what the best
play would use with cores free. In % of the best play's gold, pooled over cases, and the worst tenth of cases."""
import json, sys

R = [json.loads(l) for f in sys.argv[1:] for l in open(f)]
EDGES = [0, 1e-9, 0.15, 0.3, 0.5, 0.75, 1, 1.5, 2, 3, 99]
KEYS = [k for k in ("planned", "now", "fixed", "switch", "bound") if k in R[0]]


def table(rs):
    print(f"{'owned / used':>14} {'cells':>6} {'best k':>7} " + " ".join(f"{k:>16}" for k in KEYS) + "   (pooled, 90% of cells)")
    for lo, hi in zip(EDGES, EDGES[1:]):
        cells = [
            (r, n) for r in rs for n in range(len(r["any"]))
            if r["steps"][-1] > 0.5 and lo <= n / r["steps"][-1] < hi and r["any"][n] > 0
        ]
        # every case counts once in a row
        seen = {}
        for r, n in cells:
            seen.setdefault(id(r), (r, []))[1].append(n)
        if not seen:
            continue
        mean = lambda k: sum(sum(r[k][n] for n in ns) / len(ns) for r, ns in seen.values()) / len(seen)
        best = mean("any")
        text = []
        for k in KEYS:
            each = sorted(abs(r[k][n] / r["any"][n] - 1) for r, n in cells)
            text.append(f"{100 * (mean(k) / best - 1):+7.1f} {100 * each[int(0.9 * len(each))]:7.1f}")
        print(f"{lo:6.2f}-{hi:5.2f} {len(cells):8} {best / 1e3:7.0f}  " + "  ".join(text))


for slots, treasure in sorted({(r["slots"], r["treasure"]) for r in R}):
    for need in sorted({r["need"] for r in R}):
        print(f"\n{slots} {'treasures' if treasure else 'accessories'}, +{need}%")
        table([r for r in R if (r["slots"], r["treasure"], r["need"]) == (slots, treasure, need)])
print("\nall")
table(R)

# with none owned: how far under the best both bounds are, and whether the one in hindsight is ever over it
R = [r for r in R if r["any"][0] > 0 and "hindsight" in r]
if R:
    print("\nnothing owned, % under the best play: by price, in hindsight (pooled, 90% of cases)")
for slots, need in sorted({(r["slots"], r["need"]) for r in R}):
    rs = [r for r in R if (r["slots"], r["need"]) == (slots, need)]
    best = sum(r["any"][0] for r in rs)
    text = []
    for of in (lambda r: r["bound"][0], lambda r: r["hindsight"][0]):
        each = sorted(1 - of(r) / r["any"][0] for r in rs)
        text.append(f"{100 * (1 - sum(map(of, rs)) / best):7.2f} {100 * each[int(0.9 * len(each))]:7.2f}")
    # a gold of rounding
    over = max((r["hindsight"][0] - r["any"][0] - 1) / max(r["hindsight"][1], 1) for r in rs)
    print(f"{slots} slots, +{need}% {len(rs):5} cases  " + "  ".join(text) + f"   over it by at most {over:.1f} errors")
