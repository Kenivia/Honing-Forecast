"""The single price a player would pick without hindsight, against gems first (README, "Gems").
    python summary_nohind.py results/free.jsonl results/avon/mixed-*.jsonl
free.jsonl: the ten prices played with no budget ("free" mode), for what each spends left alone. The pick for a
budget is the largest price whose mean spend fits it (cash: the budget and what tradable stock sells for; bound gold
is on top), then scored on the budgeted plays; "next up" is the price above it, as a player might round. Errors are
standard errors across scenarios."""
import collections
import json
import sys

from summary_gems import best_price, load, mean, se


def main(free, paths):
    spend = collections.defaultdict(list)
    sells = {}
    for r in map(json.loads, open(free)):
        if "policy" in r:
            spend[r["name"], r["policy"]].append(r["spent"])
            sells[r["name"]] = r["sells"]
    cells, _ = load(paths)
    rows = []
    for (name, j), cell in sorted(cells.items()):
        plays = sorted(set.intersection(*(set(p) for p in cell.values())))
        budget = next(iter(cell["gems first"].values()))["budget"]
        score = lambda p: mean(cell[p][i]["score"] for i in plays)
        r = {"name": name, "j": j, "gems first": score("gems first"), "best price": best_price(cell, plays)}
        for order in ("gems first", "honing first"):
            prices = [f"price{k} {order}" for k in range(10)]
            fits = [p for p in prices if mean(spend[name, p]) <= budget + sells[name]]
            k = int(fits[-1][5]) if fits else 0
            r[order + " pick"] = score(prices[k])
            r[order + " next up"] = score(prices[min(k + 1, 9)])
            r[order + " k"] = k
        # the oracle's top price best: a higher one would beat it
        r["capped"] = max((p for p in cell if p.startswith("price")), key=score).startswith("price9")
        rows.append(r)
    keys = ["gems first pick", "gems first next up", "honing first pick", "honing first next up", "best price"]
    print(f"{len(rows)} cells, {len({r['name'] for r in rows})} scenarios")
    print("| Cells | " + " | ".join(f"{k}: % of gems first, %CP" for k in keys) + " |")
    print("| --- " * (len(keys) + 1) + "|")
    groups = [(f"budget {j}", [r for r in rows if r["j"] == j]) for j in range(4)]
    groups += [("all", rows), ("top price not best", [r for r in rows if not r["capped"]])]
    groups += [("pick below the top price", [r for r in rows if r["gems first k"] < 9])]
    for label, rs in groups:
        out = []
        for k in keys:
            by = collections.defaultdict(list)
            for r in rs:
                by[r["name"]].append(r[k] - r["gems first"])
            each = [mean(v) for v in by.values()]
            pct = 100 * sum(r[k] for r in rs) / sum(r["gems first"] for r in rs)
            out.append(f"{pct:.1f}, {mean(each):+.3f} ± {se(each):.3f}")
        print(f"| {label} ({len(rs)}) | " + " | ".join(out) + " |")
    for order in ("gems first", "honing first"):
        ks = collections.Counter(r[order + " k"] for r in rows)
        print(f"{order} picks by price: " + ", ".join(f"{k}: {ks[k]}" for k in range(10)))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2:])
