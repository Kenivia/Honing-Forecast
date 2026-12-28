"""In which order (README.md, "In which order"). What the examples `order` and `order_small` print:

played <file>...          real plays of orders on the same luck, against the first one tried or `BASE`
by <file>...              orders without honing first: the one whose plan is the cheapest, against `BASE` or tga
planned <file>            orders by the plans, against the best one of each case
small <file>              one slot, two upgrades and owned stones, solved exactly
three <file> [measure]    gems, relic and bracelet, solved exactly; with the file of `order measure`, rules for who goes first
when <played>... <prices> <measure>  what tells whether honing goes first on owned stones (Htga against tga), and plain rules
"""
import itertools, json, os, sys
from collections import defaultdict

read = lambda files: [json.loads(l) for f in files for l in open(f, encoding="utf-8") if l.startswith("{")]


def mean(x):
    m = sum(x) / len(x)
    return m, (sum((y - m) ** 2 for y in x) / max(len(x) - 1, 1) / len(x)) ** 0.5


def groups(rows, *keys):
    by = defaultdict(list)
    for r in rows:
        by[tuple(r[k] for k in keys)].append(r)
    return sorted(by.items())


def against(rows, order, base):
    """gold of one order less another's, by case: the other's, the difference, its error"""
    i, j = (rows[0]["tried"].index(x) for x in (order, base))
    out = [(mean(r["rows"][j][1])[0], *mean([a - b for a, b in zip(r["rows"][i][1], r["rows"][j][1])])) for r in rows]
    return [x for x in out if x[0] > 1]


def line(d):
    """pooled over gold and over cases; how many are clearly cheaper or dearer: over 2 errors and 0.3%"""
    t = sum(x[0] for x in d)
    each = sorted(x[1] / x[0] for x in d)
    clear = lambda s: sum(s * x[1] > 2 * x[2] + 0.003 * x[0] for x in d)
    return (f"{sum(x[1] for x in d) / t:+7.2%} ±{sum(x[2] ** 2 for x in d) ** 0.5 / t:.2%} pooled {sum(each) / len(each):+7.2%} mean "
            f"({sum(abs(x) > 1e-6 for x in each):3} change, {clear(-1):3} clearly cheaper, {clear(1):2} dearer, {each[0]:+.1%} to {each[-1]:+.1%})")


def played(files):
    rows = read(files)
    tried = rows[0]["tried"]
    base = os.environ.get("BASE", tried[0])
    print(f"{len(rows)} cases, longest {max(r['seconds'] for r in rows):.0f} s")
    for order in (o for o in tried if o != base):
        print(f"\n{order} against {base}")
        for keys in (("grown", "need", "owned"), ("grown",), ("need",), ("owned",), ()):
            for k, rs in groups(rows, *keys):
                name = " ".join(f"{x} {y:g}" for x, y in zip(keys, k)) or "all"
                d = against(rs, order, base)
                if d:
                    print(f"  {name:32}{len(d):4} cases {sum(x[0] for x in d) / len(d) / 1e3:6.0f}k {line(d)}")


def by(files):
    rows, base = read(files), os.environ.get("BASE", "tga")
    tried = rows[0]["tried"]
    b = tried.index(base)
    for r in rows:
        said = [x[0] for x in r["rows"]]
        r["rows"].append(r["rows"][min(range(len(tried)), key=lambda i: (said[i], i != b))])
    rows[0]["tried"] = tried + ["plan"]
    for keys in (("need",), ("owned",), ()):
        for k, rs in groups(rows, *keys):
            rs[0]["tried"] = tried + ["plan"]
            print(" ".join(f"{x} {y:g}" for x, y in zip(keys, k)).ljust(10), line(against(rs, "plan", base)))
    apart, same = 0, 0
    for i in (i for i in range(len(tried)) if i != b):
        for r in rows:
            said = r["rows"][i][0] / max(r["rows"][b][0], 1) - 1
            if abs(said) > 0.01:
                apart, same = apart + 1, same + (said * (mean(r["rows"][i][1])[0] - mean(r["rows"][b][1])[0]) > 0)
    print(f"plans over 1% apart from {base}'s: {apart}, plays agree which is better in {same}")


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


def when(files):
    """by case: gold with honing last, what honing first adds and its error, then what may tell which is better"""
    *played, prices, measured = files
    prices = {(p["cp"], p["grown"], p["owned"]): p for p in read([prices])}
    bought = {(m["cp"], m["grown"]): m["sure"] for m in read([measured])}
    cases = []
    for r in read(played):
        d = against([r], "Htga", "tga")
        if not d:
            continue
        p = prices[r["cp"], r["grown"], r["owned"]]
        few, usual, many = p["left"][{1: 0, 4: 1, 8: 2}[int(r["need"])]]
        # % CP that owned stones pay for: where they have saved nine tenths of the most they can
        saved = [bought[r["cp"], r["grown"]][5 * k + 5] - x for k, x in enumerate(p["sure"])]
        pays = next(k + 1 for k, x in enumerate(saved) if x >= 0.9 * max(saved)) / 4
        cases.append((d[0], p["luck"][3], (many - few) / r["need"], pays / max(usual, 0.01), r["cp"]))
    prices, apart = (0, 5e4, 2e5, 5e5, 1e6, 1e12), (-1, 0.2, 9)
    print("honing first against last, by what the first % CP costs by infusing and gems and by how far plays differ in what they leave to honing")
    for a, b in itertools.pairwise(prices):
        cells = [[x[0] for x in cases if a <= x[1] < b and c < x[2] <= e] for c, e in itertools.pairwise(apart)]
        print(f"over {a / 1e3:4.0f}k  within 20% of the need: {line(cells[0])}\n{'':11}more: {line(cells[1])}")
    print("\nby how much owned stones pay for, of what is left to honing")
    for a, b in itertools.pairwise((0, 0.8, 1.25, 2, 4, 1e9)):
        print(f"over {a:4}  {line([x[0] for x in cases if a <= x[3] < b])}")

    def rule(over, within, least):
        yes = lambda x: x[1] >= over and x[2] <= within and x[3] >= least
        return [x[0] if yes(x) else (x[0][0], 0.0, 0.0) for x in cases]

    print("\nfirst if infusing is over so much, plays differ by so much at most and stones pay for so much at least")
    tried = list(itertools.product((0, 1e5, 2e5, 4e5), (0.1, 0.2, 0.3, 9), (0, 0.8, 1.25)))
    for t in [(2e5, 9, 0), (0, 0.2, 0), (2e5, 0.2, 0), (2e5, 0.2, 0.8)]:
        print(t, line(rule(*t)))
    # picked on the other accounts
    accounts, held = sorted({x[4] for x in cases}), []
    for k in range(5):
        mine = set(accounts[k::5])
        best = min(tried, key=lambda t: sum(x[1] / x[0] for x, c in zip(rule(*t), cases) if c[4] not in mine))
        held += [x for x, c in zip(rule(*best), cases) if c[4] in mine]
        print("picked for a fifth of the accounts by the rest:", best)
    print("on accounts it was not picked by:", line(held))
    for order, last in (("htga", "tga"), ("h*", "*")):
        if order in read(played)[0]["tried"]:
            print("by trial plays:", line(against(read(played), order, last)))


if __name__ == "__main__":
    globals()[sys.argv[1]](sys.argv[2:])
