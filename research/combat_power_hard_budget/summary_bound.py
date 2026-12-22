"""What following one price of gold (G) loses under a hard budget, and the bound on it (README, "Following one price").
    python summary_bound.py <set>.json <run>.jsonl [...]
The run: budget_gems <set>.json <plays> <threads> 0 1 "at 0,0.5,...,free" "gems first,price then".
Costs are cash: the budget and what tradable stock sells for. Errors are standard errors across scenarios. %CP is
the plays' `score` (luck taken out).

G is one of ten prices. "fit": the largest whose mean spend, with no budget, fits it. "up": the next, until the gold runs
out. "then": fit, then up with the gold left. "rising": every price in turn. "best": of the ten, with hindsight.
"bound x": the average budget's worth less that of x. "lumps" and "luck" split the bound of fit: the first is there with no
budget at all, the second is what the budget stops.

The bracelet stand-in (200k a try, 1% for +5 %CP; once, or any number of times) is worked out from the same plays: its
luck tells nothing of the rest. With G it comes in at the top price, after everything else. Within the budget, any number of
tries first, going on by what they give, then `gems first`, then tries with the gold left."""
import collections
import json
import sys

import numpy as np

sys.stdout.reconfigure(encoding="utf-8")

TRY, CHANCE, GAIN = 0.2, 0.01, 5.0
SHOW = (1, 2, 4, 8, 16, 32)
TOP = 9


def g(k):
    return 0.05 * 100 ** (k / 9)


def hull(points, x):
    """upper concave hull at x, flat past its top"""
    pts, out = sorted(set(points)), []
    for p in pts:
        while len(out) > 1 and (out[-1][1] - out[-2][1]) * (p[0] - out[-2][0]) <= (p[1] - out[-2][1]) * (out[-1][0] - out[-2][0]):
            out.pop()
        out.append(p)
    top = max(range(len(out)), key=lambda i: out[i][1])
    out = out[: top + 1]
    return float(np.interp(x, [p[0] for p in out], [p[1] for p in out]))


def once(left):
    return GAIN * (1 - (1 - CHANCE) ** np.floor(left / TRY + 1e-9))


def many(left):
    return GAIN * CHANCE * np.floor(left / TRY + 1e-9)


class Scenario:
    """[play] arrays in %CP and millions of gold, by policy and budget (None: free)"""

    def __init__(self, name, rows, sells):
        self.name, self.sells, self.at = name, sells / 1e6, collections.defaultdict(dict)
        for r in rows:
            b = None if r["budget"] > 1e11 else r["budget"] / 1e6
            self.at[r["policy"], b][r["play"]] = (r["pct"], r["score"], r["spent"] / 1e6, r["bought"])
        self.at = {k: np.array([v[i] for i in sorted(v)], dtype=float).T for k, v in self.at.items()}
        self.budgets = sorted({b for _, b in self.at if b is not None})
        self.free = [self.at[f"price{k} gems first", None] for k in range(TOP + 1)]

    def left(self, rows, b):
        return np.maximum(0, b + self.sells - rows[2])


def bounds(s, b, extra=()):
    """the average budget's worth: least it can be (the best mix of the policies played), and the price bound"""
    cash = b + s.sells
    low = [(0.0, 0.0)] + [(r[2].mean(), r[1].mean()) for (p, _), r in s.at.items()]
    high = min(f[1].mean() + (cash - f[2].mean()) / g(k) for k, f in enumerate(s.free))
    return hull(low + list(extra), cash), high


def plain(s, b, ten):
    cash = b + s.sells
    fits = [k for k, f in enumerate(s.free) if f[2].mean() <= cash]
    fit = fits[-1] if fits else 0
    hard = s.at["gems first", b]
    low, high = bounds(s, b)
    cut = lambda k: s.at[f"price{k} gems first", b]
    score = [cut(k)[1].mean() for k in range(TOP + 1)]
    up = min(fit + 1, TOP)
    then = s.at[f"price{fit} then gems first", b] if fit < TOP else cut(TOP)
    rising = s.at["price rising gems first", b]
    tens = lambda r: float(np.mean([bin(int(m) & ten).count("1") for m in r[3]]))
    return {
        "name": s.name, "b": b, "hard": hard[1].mean(), "capped": fit == TOP, "k": fit,
        "loss fit": hard[1].mean() - score[fit], "loss up": hard[1].mean() - score[up], "loss best": hard[1].mean() - max(score),
        "loss then": (hard[1] - then[1]).mean(), "loss rising": (hard[1] - rising[1]).mean(),
        "lumps": low - s.free[fit][1].mean(), "luck": (s.free[fit][1] - cut(fit)[1]).mean(),
        "bound up": low - score[up], "bound then": low - then[1].mean(), "bound hard": low - hard[1].mean(), "slack": high - low,
        "tens hard": tens(hard), "tens fit": tens(cut(fit)), "tens then": tens(then), "left then": s.left(then, b).mean(),
    }


def bracelet(s, b, kind):
    """the hard budget's worth, G's by the two picks, and the average budget's, with the bracelet for sale"""
    xs = np.array(s.budgets)
    after = once if kind == "once" else many
    with_it = np.array([(r[1] + after(s.left(r, x))).mean() for x in xs for r in [s.at["gems first", x]]])
    without = np.array([s.at["gems first", x][1].mean() for x in xs])
    n = int(round(b / TRY))
    grid = np.arange(n + 1) * TRY
    v, done = np.interp(grid, xs, with_it), np.interp(grid, xs, without)
    first = np.zeros(n + 1, bool)
    for i in range(1, n + 1):
        go = CHANCE * (GAIN + done[i - 1]) + (1 - CHANCE) * v[i - 1] if kind == "once" else CHANCE * GAIN + v[i - 1]
        first[i] = go > v[i] + 1e-9
        v[i] = max(v[i], go)
    cash, top = b + s.sells, s.free[TOP]
    far = GAIN * CHANCE / TRY
    cost = [f[2].mean() for f in s.free] + [top[2].mean() + (TRY / CHANCE if kind == "once" else 1e9)]
    cut = [s.at[f"price{k} gems first", b][1].mean() for k in range(TOP + 1)]
    r = s.at[f"price{TOP} gems first", b]
    cut.append((r[1] + after(s.left(r, b))).mean())
    then = [s.at[f"price{k} then gems first", b][1].mean() for k in range(TOP)] + [cut[-1]] * 2
    fits = [k for k, c in enumerate(cost) if c <= cash]
    fit = fits[-1] if fits else 0
    up = min(fit + 1, TOP + 1)
    pct = [(0.0, 0.0)] + [(r[2].mean(), r[1].mean()) for r in s.at.values()]
    if kind == "once":
        avg = hull(pct + [(c + TRY / CHANCE, f + GAIN) for c, f in pct], cash)
    else:
        avg = max(hull(pct, x) + far * (cash - x) for x in np.linspace(0, cash, 400))
    return {"name": s.name, "b": b, "hard": v[-1], "loss fit": v[-1] - cut[fit], "loss up": v[-1] - cut[up], "loss then": v[-1] - then[fit], "loss best": v[-1] - max(cut),
            "avg": avg, "bound then": avg - then[fit], "bound hard": avg - v[-1], "first": first[-1], "plain": done[-1]}


def mean_se(x):
    x = np.array(x, float)
    return f"{x.mean():.3f} ± {x.std(ddof=1) / len(x) ** 0.5:.3f}" if len(x) > 1 else f"{x.mean():.3f}"


def table(rows, keys):
    print("| Budget | " + " | ".join(keys) + " |\n" + "| --- " * (len(keys) + 1) + "|")
    for b in SHOW:
        rs = [r for r in rows if r["b"] == b]
        if rs:
            print(f"| {b}M ({len(rs)}) | " + " | ".join(mean_se([r[k] for r in rs]) for k in keys) + " |")
    print()


def load(set_path, paths):
    info = {s["name"]: s for s in json.load(open(set_path))}
    rows = collections.defaultdict(list)
    for r in (json.loads(x) for p in paths for x in open(p) if x.startswith("{") and x.endswith("}\n")):
        if "policy" in r:
            rows[r["name"]].append(r)
    out = [Scenario(n, r, r[0]["sells"]) for n, r in rows.items()]
    ten = {n: sum(1 << i for i, x in enumerate(s["goods"]) if x["name"].endswith("to 10")) for n, s in info.items()}
    return out, ten


def main(set_path, paths):
    all_, ten = load(set_path, paths)
    print(f"{len(all_)} scenarios, {sum(bool(ten[s.name]) for s in all_)} with a level 10 gem to buy, {len(all_[0].free[0][0])} plays\n")
    rows = [plain(s, b, ten[s.name]) for s in all_ for b in s.budgets]
    for label, rs in (("level 10 for sale", [r for r in rows if ten[r["name"]]]), ("none for sale", [r for r in rows if not ten[r["name"]]])):
        print(f"## {label}: %CP of the hard-budget policy, what G loses against it, and the bound\n")
        table(rs, ["hard", "loss fit", "loss up", "loss then", "loss rising", "loss best"])
        table(rs, ["lumps", "luck", "bound up", "bound then", "bound hard", "slack"])
        table(rs, ["tens hard", "tens fit", "tens then", "left then"])
    rs = [r for r in rows if r["b"] in SHOW and not r["capped"]]
    x, y = np.array([r["bound then"] for r in rs]), np.array([r["loss then"] for r in rs])
    print(f"## The bound as a warning (fit, then up; {len(rs)} cells whose price is below the top)\n")
    print(f"correlation {np.corrcoef(x, y)[0, 1]:.2f}; loss quantiles 50/75/90/95/100%:", np.round(np.quantile(y, [0.5, 0.75, 0.9, 0.95, 1]), 3))
    print("| Bound | Cells | Mean loss | Worst | Over 0.1 %CP |\n| --- | --- | --- | --- | --- |")
    edges = [-9, 0.05, 0.1, 0.2, 0.4, 0.8, 99]
    for a, b in zip(edges, edges[1:]):
        m = (x >= a) & (x < b)
        if m.any():
            print(f"| {a} to {b} | {m.sum()} | {y[m].mean():.3f} | {y[m].max():.3f} | {(y[m] > 0.1).sum()} |")
    print("\nworst:")
    for r in sorted(rs, key=lambda r: -r["loss then"])[:12]:
        print({k: (round(float(v), 3) if isinstance(v, float) else v) for k, v in r.items()})
    for kind in ("once", "many"):
        rows_b = [bracelet(s, b, kind) for s in all_ for b in SHOW if b in s.budgets]
        print(f"\n## The bracelet stand-in, succeeding {kind}\n")
        table(rows_b, ["plain", "hard", "loss fit", "loss up", "loss then", "loss best", "bound then", "bound hard", "first"])


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2:])
