"""In which order (README.md, "In which order"). What the examples `order` and `order_small` print:

planned <file>            orders by the plans, against the best one of each case
small <file>              one slot, two upgrades and owned stones, solved exactly
three <file> [measure]    gems, relic and bracelet, solved exactly; with the file of `order measure`, rules for who goes first
"""
import json, sys
from collections import defaultdict

read = lambda files: [json.loads(l) for f in files for l in open(f, encoding="utf-8") if l.startswith("{")]


def groups(rows, *keys):
    by = defaultdict(list)
    for r in rows:
        by[tuple(r[k] for k in keys)].append(r)
    return sorted(by.items())


def over(gold, free):
    t = sum(free)
    each = sorted(g / f - 1 for g, f in zip(gold, free))
    return f"{sum(gold) / t - 1:7.2%} ({each[len(each) * 9 // 10]:5.1%}, {each[-1]:5.1%})"


def planned(files):
    rows = read(files)
    for (g,), rs in groups(rows, "grown"):
        for k, need in enumerate((1, 2, 4, 8)):
            best = [min(o[k] for o in r["gold"]) for r in rs]
            print(f"infused {g / 1e6:g}M +{need}%: " + "  ".join(f"{o} {over([r['gold'][i][k] for r in rs], best)}" for i, o in enumerate(rows[0]["tried"])))


def small(files):
    rows = [r for r in read(files) if r["gold"][0] and r["gold"][0] < 1e11]
    print("dearer than changing over at will: pooled (worst tenth, worst)")
    names = ["infusion, honing", "honing, infusion", "honing, infusion, honing", "same, begun on owned stones"]
    for keys in (("own",), ("part", "own")):
        for k, rs in groups(rows, *keys):
            free = [r["gold"][0] for r in rs]
            print(" ".join(f"{x} {y:g}" for x, y in zip(keys, k)).ljust(18), len(rs), " | ".join(f"{n} {over([r['gold'][i + 1] for r in rs], free)}" for i, n in enumerate(names)))


def three(files):
    rows = [r for r in read(files[:1]) if r["free"] > 0]
    orders = rows[0]["orders"]
    print("dearer than changing over at will: pooled (worst tenth, worst)")
    for (g, n), rs in groups(rows, "grown", "need"):
        free = [r["free"] for r in rs]
        print(f"infused {g / 1e6:g}M +{n:g}%: best order {over([min(r['gold']) for r in rs], free)}  " + "  ".join(f"{o} {over([r['gold'][i] for r in rs], free)}" for i, o in enumerate(orders)))
    if len(files) < 2:
        return
    # luck and flexibility of a system at the going price: what one more % CP costs by the exact best
    systems = {(r["cp"], r["grown"]): r for r in read(files[1:])}
    names = dict(zip("grb", ("gems", "relic", "bracelet")))

    def of(r):
        m = systems[r["cp"], r["grown"]]
        price = r["free"] / r["need"] * 1.5
        k = min(max(sum(p < price for p in m["prices"]), 1), len(m["prices"]) - 2)
        by = dict(m["systems"])
        luck = {x: by[n][k][1] for x, n in names.items()}
        turn = {x: max((by[n][k + 1][0] - by[n][k - 1][0]) / (m["prices"][k + 1] - m["prices"][k - 1]) * price, 1e-9) for x, n in names.items()}
        return luck, turn

    known = [of(r) for r in rows]
    by = lambda score: ["".join(sorted("grb", key=lambda x: -score(v[x], f[x]))) for v, f in known]
    rules = {"always " + o: [o] * len(rows) for o in ("grb", "rgb", "rbg")}
    rules |= {"more uncertain gain first": by(lambda v, f: v), "that over flexibility": by(lambda v, f: v / f)}
    for name, picked in rules.items():
        gold = [r["gold"][orders.index(o)] for r, o in zip(rows, picked)]
        right = sum(g <= 1.0005 * min(r["gold"]) for g, r in zip(gold, rows)) / len(rows)
        print(f"{name:28} within 0.05% of the best order in {right:.0%}, dearer than at will {over(gold, [r['free'] for r in rows])}")


if __name__ == "__main__":
    globals()[sys.argv[1]](sys.argv[2:])
