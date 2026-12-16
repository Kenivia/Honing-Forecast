"""
Textbook hard-budget policies against the exact optimum, on two upgrades with owned materials and
bound gold (README.md, "Pilot"). Cases come from ../combat power/frozen_dp (`python prep.py owned`).

    python pilot.py            prices: results/pilot.json, then the table
    python pilot.py library    plans switched between: results/library.json, then the table
    python pilot.py relax      upper bounds by information relaxation against the optimum: results/relax.json
    python pilot.py leftover   leftover gold worth a share of what the next budget's would buy
    python pilot.py report     the first two tables again

A state is both upgrades' (taps, juiced taps, done), which fixes what was used and so the gold
spent. Every policy is evaluated exactly; only the noise figures are sampled.
"""

import json
import sys
import time
from pathlib import Path

import numpy as np
from numba import njit, prange

HERE = Path(__file__).resolve().parent
CASES = HERE.parent / "combat power/frozen_dp/results/input_owned.json"
OUT = HERE / "results"
SCALE = 100_000
# CP per gold
PRICES = np.concatenate([[0.0], np.geomspace(1e-6, 3e-3, 47)])


def local(u):
    """one upgrade: use by state, and up to 2 taps a state (chance, state if it succeeds, if it fails)"""
    index, states, raw, i = {(0, 0): 0}, [(0, 0, 0)], [], 0
    while i < len(states):
        k, j, a = states[i]
        full = a >= u["threshold"]
        acts = []
        for d in (0,) if full else (0, 1):
            rate = SCALE if full else min(SCALE, u["base"] + min(u["bonus"] * k, u["bonus_max"]) + d * u["juice_rate"])
            to = (k + 1, j + d)
            if rate < SCALE and to not in index:
                index[to] = len(states)
                states.append((*to, a + rate))
            acts.append((rate / SCALE, to))
        raw.append(acts)
        i += 1
    n, done = len(states), {}
    for acts in raw:
        for _, to in acts:
            done.setdefault(to, n + len(done))
    keys = [s[:2] for s in states] + list(done)
    use = np.array([[(k > 0) * un + k * t + j * ju for un, t, ju in zip(u["unlock"], u["tap"], u["juice"])] for k, j in keys])
    p, win, lose = np.zeros((len(keys), 2)), np.zeros((len(keys), 2), np.int64), np.zeros((len(keys), 2), np.int64)
    for s, acts in enumerate(raw):
        for m, (rate, to) in enumerate(acts):
            p[s, m], win[s, m], lose[s, m] = rate, done[to], index.get(to, done[to])
    return use, p, win, lose, np.arange(len(keys)) >= n, np.array([k for k, _ in keys])


@njit(parallel=True)
def spending(u0, u1, owned, price):
    out = np.zeros((len(u0), len(u1)))
    for a in prange(len(u0)):
        for b in range(len(u1)):
            for m in range(len(price)):
                out[a, b] += price[m] * max(0.0, u0[a, m] + u1[b, m] - owned[m])
    return out


@njit
def step(a, b, m, p0, w0, l0, d0, p1, w1, l1, d1, seq):
    """tap m (2 a piece) from (a, b): chance (0: closed), the state after success and after failure"""
    if m < 2:
        return (p0[a, m], w0[a, m], b, l0[a, m], b)
    if seq and not d0[a]:
        return (0.0, a, b, a, b)
    return (p1[b, m - 2], a, w1[b, m - 2], a, l1[b, m - 2])


@njit(parallel=True)
def optimum(cp, spend, budget, price, t):
    """most mean CP - price x gold with every tap inside the budget. Pairs at one `a + b` don't
    touch each other: each tap raises an index."""
    d0, d1 = t[3], t[7]
    na, nb = spend.shape
    v = np.empty((na, nb))
    for s in range(na + nb - 2, -1, -1):
        for a in prange(max(0, s - nb + 1), min(na, s + 1)):
            b = s - a
            best = cp[d0[a] + 2 * d1[b]] - price * spend[a, b]
            for m in range(4):
                p, wa, wb, la, lb = step(a, b, m, *t)
                if p > 0 and spend[wa, wb] <= budget:
                    best = max(best, p * v[wa, wb] + (1 - p) * v[la, lb])
            v[a, b] = best
    return v


@njit(parallel=True)
def bound(v, spend, budget, price, t, top, pick):
    """lower the bound to this price's, and where it does take its best affordable tap"""
    na, nb = spend.shape
    for a in prange(na):
        for b in range(nb):
            x = v[a, b] + price * budget
            if x < top[a, b] - 1e-12:
                top[a, b] = x
                pick[a, b] = choose(v, spend, budget, t, np.int64(a), np.int64(b))


@njit
def choose(v, spend, budget, t, a, b):
    best, out = -1e18, -1
    for m in range(4):
        p, wa, wb, la, lb = step(a, b, m, *t)
        if p > 0 and spend[wa, wb] <= budget:
            q = p * v[wa, wb] + (1 - p) * v[la, lb]
            if q > best + 1e-12:
                best, out = q, m
    return out


@njit(parallel=True)
def greedy(v, spend, budget, t):
    """the affordable tap with the best mean of v after it"""
    pick = np.empty(spend.shape, np.int8)
    for a in prange(spend.shape[0]):
        for b in range(spend.shape[1]):
            pick[a, b] = choose(v, spend, budget, t, np.int64(a), np.int64(b))
    return pick


@njit(parallel=True)
def follow(cp, pick, t):
    """exact mean CP of a policy from every state"""
    d0, d1 = t[3], t[7]
    na, nb = pick.shape
    v = np.empty((na, nb))
    for s in range(na + nb - 2, -1, -1):
        for a in prange(max(0, s - nb + 1), min(na, s + 1)):
            b = s - a
            if pick[a, b] < 0:
                v[a, b] = cp[d0[a] + 2 * d1[b]]
            else:
                p, wa, wb, la, lb = step(a, b, pick[a, b], *t)
                v[a, b] = p * v[wa, wb] + (1 - p) * v[la, lb]
    return v


@njit
def play(cp, pick, v, t, plays):
    """sd of a play's CP, plain and with v as the control variate"""
    d0, d1 = t[3], t[7]
    np.random.seed(1)
    x, y = np.empty(plays), np.empty(plays)
    for i in range(plays):
        a, b, c = 0, 0, 0.0
        while pick[a, b] >= 0:
            p, wa, wb, la, lb = step(a, b, pick[a, b], *t)
            mean = p * v[wa, wb] + (1 - p) * v[la, lb]
            a, b = (wa, wb) if np.random.random() < p else (la, lb)
            c += v[a, b] - mean
        x[i] = cp[d0[a] + 2 * d1[b]]
        y[i] = x[i] - c
    return x.std(), y.std(), y.mean()


def setup(case):
    parts = [local(u) for u in case["ups"]]
    spend = spending(parts[0][0], parts[1][0], np.array(case["owned"], float), np.array(case["price"], float))
    t = (*parts[0][1:5], *parts[1][1:5], case["sequential"])
    cp = np.array(case["cp"]) - case["cp"][0]
    adaptive = [json.loads(x) for x in (CASES.parent / "owned.jsonl").read_text(encoding="utf-8").splitlines()]
    known = next(r for r in adaptive if r["name"] == case["name"])
    rows = [{"frac": r["frac"], "budget": r["budget_gold"], "check": r["adaptive"] - known["cp0"],
             "frozen": r["frozen"] - known["cp0"]} for r in known["rows"]]
    return spend, t, cp, rows


@njit(parallel=True)
def ordered(spend, budget, t, first, juice):
    """one upgrade first, then the other; bit k of `juice`: upgrade k juiced on every tap.
    An upgrade whose next tap is unaffordable is skipped."""
    pick = np.full(spend.shape, -1, np.int8)
    for a in prange(spend.shape[0]):
        for b in range(spend.shape[1]):
            for k in (first, 1 - first):
                for j in (1, 0) if juice >> k & 1 else (0, 0):
                    p, wa, wb, _, _ = step(np.int64(a), np.int64(b), 2 * k + j, *t)
                    if pick[a, b] < 0 and p > 0 and spend[wa, wb] <= budget:
                        pick[a, b] = 2 * k + j
    return pick


def library(case):
    """Plans: 8 fixed orders with juice on all or no taps, and the fixed prices. Each is valued by
    its own CP under the budget; the policy takes the tap with the best mean of the best plan's."""
    spend, t, cp, rows = setup(case)
    relaxed = [optimum(cp, spend, 1e18, x, t).astype(np.float32) for x in np.geomspace(1e-6, 3e-4, 10)]
    for r in rows:
        b = r["budget"]
        r["opt"] = optimum(cp, spend, b, 0.0, t)[0, 0]
        best = {"orders": None, "prices": None}
        for name, picks in (("orders", (ordered(spend, b, t, f, j) for f in (0, 1) for j in range(4))),
                            ("prices", (greedy(v.astype(float), spend, b, t) for v in relaxed))):
            for pick in picks:
                v = follow(cp, pick, t)
                best[name] = v if best[name] is None else np.maximum(best[name], v)
        both = np.maximum(best["orders"], best["prices"])
        for name, v in (*best.items(), ("both", both)):
            r[name] = v[0, 0]
            pick = greedy(v, spend, b, t)
            after = follow(cp, pick, t)
            r[name + "_switch"] = after[0, 0]
        r["sd"], r["sd_control"], r["mean_control"] = play(cp, pick, both, t, 100_000)
    return {"name": case["name"], "rows": rows}


def solve(case):
    spend, t, cp, rows = setup(case)
    tops = [np.full(spend.shape, 1e18) for _ in rows]
    picks = [np.full(spend.shape, -1, np.int8) for _ in rows]
    start = [(1e18, 0.0)] * len(rows)
    for x in PRICES:
        v = optimum(cp, spend, 1e18, x, t)
        for i, r in enumerate(rows):
            bound(v, spend, r["budget"], x, t, tops[i], picks[i])
            start[i] = min(start[i], (v[0, 0] + x * r["budget"], x))
    for i, r in enumerate(rows):
        b = r["budget"]
        r["bound"], r["price"] = start[i]
        r["opt"] = optimum(cp, spend, b, 0.0, t)[0, 0]
        fixed = follow(cp, greedy(optimum(cp, spend, 1e18, r["price"], t), spend, b, t), t)
        again = follow(cp, picks[i], t)
        look = greedy(tops[i], spend, b, t)
        ahead = follow(cp, look, t)
        r |= {"fixed": fixed[0, 0], "again": again[0, 0], "look": ahead[0, 0]}
        r["fixed_roll"] = follow(cp, greedy(fixed, spend, b, t), t)[0, 0]
        r["again_roll"] = follow(cp, greedy(again, spend, b, t), t)[0, 0]
        r["look_roll"] = follow(cp, greedy(ahead, spend, b, t), t)[0, 0]
        r["sd"], r["sd_control"], r["mean_control"] = play(cp, look, tops[i], t, 100_000)
    return {"name": case["name"], "rows": rows}


def leftover(case):
    """The exact optimum with leftover gold worth `share` of a rate taken from the budget curve:
    the next budget's CP per gold, or (to compare) this one's. Prints mean CP and gold left, % of
    the pure optimum and of the budget; mean spend is the slope of the value in the rate."""
    spend, t, cp, rows = setup(case)
    for r in rows:
        b = r["budget"]
        now, both = (optimum(cp, spend, x, 0.0, t)[0, 0] for x in (b, 2 * b))
        cells = []
        for rate, share in (((both - now) / b, 1e-3), ((both - now) / b, 0.5), ((both - now) / b, 1.0), (now / b, 0.5), (now / b, 1.0)):
            x = rate * share
            e = max(x, 1e-9) * 1e-5
            lo, hi = (optimum(cp, spend, b, y, t)[0, 0] for y in (x, x + e))
            gold = (lo - hi) / e
            cells.append(f"{100 * (lo + x * gold) / now:.1f} / {100 * (1 - gold / b):.0f}")
        print(f"| {case['name']} | {r['frac']}x | {(both - now) / now:.2f} | " + " | ".join(cells) + " |", flush=True)


@njit(parallel=True)
def relaxed(cp, spend, budget, t, k0, k1, v, luck0, luck1):
    """For each draw of the luck (tap k of an upgrade succeeds if its draw is under the chance), the
    best play knowing it, charged for every tap the mean of v after it less v where it went: an
    upper bound on the optimum for any v, the optimum itself for its own v."""
    d0, d1 = t[3], t[7]
    na, nb = spend.shape
    out = np.empty(len(luck0))
    for i in prange(len(luck0)):
        w = np.empty((na, nb))
        for s in range(na + nb - 2, -1, -1):
            for a in range(max(0, s - nb + 1), min(na, s + 1)):
                b = s - a
                best = cp[d0[a] + 2 * d1[b]]
                for m in range(4):
                    p, wa, wb, la, lb = step(a, b, m, *t)
                    if p > 0 and spend[wa, wb] <= budget:
                        u = luck0[i, k0[a]] if m < 2 else luck1[i, k1[b]]
                        x, y = (wa, wb) if u < p else (la, lb)
                        best = max(best, p * v[wa, wb] + (1 - p) * v[la, lb] - v[x, y] + w[x, y])
                w[a, b] = best
        out[i] = w[0, 0]
    return out


def relax(case, budgets=(1, 3, 5), draws=(100, 40)):
    """Upper bounds by information relaxation against the optimum, on some of the budgets: no charge
    (knowing the luck; `draws[0]` draws), and charges (`draws[1]`) from the price DP at the price of
    the price bound, the best plan's value, and the policy's that switches between plans."""
    spend, t, cp, rows = setup(case)
    k0, k1 = (local(u)[5] for u in case["ups"])
    rng = np.random.default_rng(1)
    luck0, luck1 = rng.random((max(draws), k0.max() + 2)), rng.random((max(draws), k1.max() + 2))
    prices = [(x, optimum(cp, spend, 1e18, x, t)) for x in np.geomspace(1e-6, 3e-4, 10)]
    out = []
    for r in (rows[i] for i in budgets if i < len(rows)):
        b = r["budget"]
        opt = optimum(cp, spend, b, 0.0, t)
        plans = [follow(cp, ordered(spend, b, t, f, j), t) for f in (0, 1) for j in range(4)]
        plans += [follow(cp, greedy(v, spend, b, t), t) for _, v in prices]
        best = np.max(plans, axis=0)
        policy = follow(cp, greedy(best, spend, b, t), t)
        x, v = min(prices, key=lambda p: p[1][0, 0] + p[0] * b)
        r |= {"opt": opt[0, 0], "policy": policy[0, 0], "dual": v[0, 0] + x * b}
        for name, w, n in (("known", np.zeros_like(opt), draws[0]), ("price", v + x * (b - spend), draws[1]),
                           ("plans", best, draws[1]), ("policy", policy, draws[1])):
            y = relaxed(cp, spend, b, t, k0, k1, w, luck0[:n], luck1[:n])
            r["bound_" + name], r["se_" + name] = y.mean(), y.std() / n**0.5
        cells = " | ".join(f"{100 * r['bound_' + k] / r['opt']:.2f} ± {100 * r['se_' + k] / r['opt']:.2f}" for k in ("known", "price", "plans", "policy"))
        print(f"| {case['name']} | {r['frac']}x | {r['opt']:.2f} | {100 * r['policy'] / r['opt']:.2f} | {100 * r['dual'] / r['opt']:.1f} | {cells} |", flush=True)
        out.append(r)
    return {"name": case["name"], "rows": out}

TABLES = {
    "pilot": (solve, ["bound", "fixed", "fixed_roll", "again", "again_roll", "look", "look_roll"]),
    "library": (library, ["frozen", "orders", "orders_switch", "prices", "prices_switch", "both", "both_switch"]),
}


def report(name):
    cols = TABLES[name][1]
    print("| case | budget | optimum, CP | " + " | ".join(cols) + " | sd | sd with control |")
    print("| --- " * (len(cols) + 5) + "|")
    for c in json.loads((OUT / f"{name}.json").read_text(encoding="utf-8")):
        for r in c["rows"]:
            assert abs(r["opt"] - r["check"]) < 1e-3, (c["name"], r)
            pct = " | ".join(f"{100 * r[k] / r['opt']:.2f}" for k in cols)
            print(f"| {c['name']} | {r['frac']}x, {r['budget'] / 1e3:.0f}k | {r['opt']:.2f} | {pct} | {r['sd']:.1f} | {r['sd_control']:.2f} |")


if __name__ == "__main__":
    mode = sys.argv[1] if len(sys.argv) > 1 else "pilot"
    if mode == "relax":
        print("| case | budget | optimum, CP | policy | price bound | knowing the luck | charged by the price DP | by the best plan's value | by the policy's value |")
        print("| --- " * 9 + "|", flush=True)
        out = [relax(c) for c in json.loads(CASES.read_text(encoding="utf-8"))["cases"]]
        (OUT / "relax.json").write_text(json.dumps(out), encoding="utf-8", newline="\n")
        sys.exit()
    if mode == "leftover":
        for case in json.loads(CASES.read_text(encoding="utf-8"))["cases"][:4]:
            leftover(case)
        sys.exit()
    if mode != "report":
        out = []
        for case in json.loads(CASES.read_text(encoding="utf-8"))["cases"]:
            t0 = time.time()
            out.append(TABLES[mode][0](case))
            print(case["name"], f"{time.time() - t0:.0f}s", file=sys.stderr, flush=True)
            (OUT / f"{mode}.json").write_text(json.dumps(out), encoding="utf-8", newline="\n")
    for name in TABLES if mode == "report" else [mode]:
        report(name)
