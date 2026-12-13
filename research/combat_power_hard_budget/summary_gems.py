"""
Tables from crates/combat_power/examples/budget_gems.rs (README.md, "Gems").

    python summary_gems.py results/<run>.jsonl ...     several files: parts of one run

"Best price" is the best of ten gold prices, gems before or after honing, for that scenario and budget: picked on half
of the plays and scored on the other half, both ways, so that picking it on luck does not flatter it. Every figure has
the luck of cuts and upgrades taken out. Errors are standard errors across scenarios.
"""

import collections
import json
import sys

OURS = ["slope", "plans", "look", "honing first"]


def mean(x):
    x = list(x)
    return sum(x) / len(x)


def se(x):
    x = list(x)
    m = mean(x)
    return (sum((v - m) ** 2 for v in x) / max(1, len(x) - 1) / len(x)) ** 0.5


def load(paths):
    cells, optimum, expect = collections.defaultdict(dict), {}, {}
    for path in paths:
        with open(path, encoding="utf-8") as f:
            for r in map(json.loads, f):
                if "optimum" in r:
                    optimum[r["name"], r["budget"]] = r
                elif "expect" in r:
                    expect[r["name"], r["j"]] = r["expect"]
                else:
                    cells[r["name"], r["j"]].setdefault(r["policy"], {})[r["play"]] = r
    return cells, optimum, expect


def best_price(cell, plays):
    prices = [p for p in cell if p.startswith("price")]
    half = [[i for i in plays if i % 2 == h] for h in (0, 1)]
    out = []
    for h in (0, 1):
        pick = max(prices, key=lambda p: mean(cell[p][i]["score"] for i in half[h]))
        out += [cell[pick][i]["score"] for i in half[1 - h]]
    return mean(out)


def main(paths):
    cells, optimum, expect = load(paths)
    rows = []
    for (name, j), cell in sorted(cells.items()):
        if len(cell) < 20 + len(OURS):
            continue
        plays = sorted(set.intersection(*(set(p) for p in cell.values())))
        if len(plays) < 2:
            continue
        r = {p: mean(cell[p][i]["score"] for i in plays) for p in OURS}
        r["best price"] = best_price(cell, plays)
        e = expect[name, j]
        r["by forecast"] = r["slope" if e["gems first"] >= e["honing first"] else "honing first"]
        one = cell["slope"][plays[0]]
        r |= {"name": name, "j": j, "band": one["band"], "plays": len(plays), "noise": se(cell["slope"][i]["score"] for i in plays)}
        r["real"], r["score"] = mean(cell["slope"][i]["pct"] for i in plays), r["slope"]
        r["real_se"] = se(cell["slope"][i]["pct"] - cell["slope"][i]["score"] for i in plays)
        if o := optimum.get((name, one["budget"])):
            r["optimum"], r["upper"] = o["optimum"]
        rows.append(r)
    print(f"{len(rows)} cells, {len({r['name'] for r in rows})} scenarios, plays {min(r['plays'] for r in rows)}-{max(r['plays'] for r in rows)}")
    for ref in ("optimum", "best price"):
        some = [r for r in rows if r.get(ref, 0) > 1e-3]
        if not some:
            continue
        keys = [*OURS, "by forecast", *(["best price"] if ref == "optimum" else [])]
        print(f"\n% of the {ref}\n\n| | cells | " + " | ".join(keys) + " |\n| --- | --- " + "| --- " * len(keys) + "|")
        groups = [(f"budget {j}", [r for r in some if r["j"] == j]) for j in sorted({r["j"] for r in some})]
        groups += [(f"band {b}", [r for r in some if r["band"] == b]) for b in sorted({r["band"] for r in some})]
        for label, rs in [*groups, ("all", some)]:
            total = sum(r[ref] for r in rs)
            print(f"| {label} | {len(rs)} | " + " | ".join(f"{100 * sum(r[k] for r in rs) / total:.2f} (worst {100 * min(r[k] / r[ref] for r in rs):.1f}, {sum(r[k] < 0.99 * r[ref] for r in rs)} under 99)" for k in keys) + " |")
    for k in OURS[:3]:
        by = collections.defaultdict(list)
        for r in rows:
            by[r["name"]].append(r[k] - r["best price"])
        each = sorted(mean(v) for v in by.values())
        print(f"\n{k} - best price: {mean(each):+.4f} ± {se(each):.4f} %CP across {len(each)} scenarios; the best tenth hold {100 * sum(each[-max(1, len(each) // 10):]) / sum(each):.0f}%")
    z = [(r["real"] - r["score"]) / r["real_se"] for r in rows if r["real_se"] > 1e-9]
    print(f"realized - luck removed, in standard errors: mean {mean(z):+.2f}, rms {mean(x * x for x in z) ** 0.5:.2f}")
    print(f"noise of a cell: {mean(r['noise'] for r in rows):.4f} %CP on average")
    secs = [x["secs"] for c in cells.values() for x in c["slope"].values()]
    print(f"a play of slope: {mean(secs):.0f} s on average, {max(secs):.0f} at most")


if __name__ == "__main__":
    main(sys.argv[1:])
