"""
Toy model of when the order of steps matters under a hard budget, valued exactly (README.md, "Order").

Items are like upgrades: taps of a fixed cost, each succeeding with a chance, sure at the last (pity); the value
comes only on success. Gold left is worth `r` a gold (a made-up price: what gems or anything else would make of it).
An item, once started, is tapped until it succeeds or is dropped for good, as a step is in `steps.rs`.

    python order_toy.py            the example, then random cases: how big the gain from choosing the order can get
"""

import itertools
import random
import sys
from functools import lru_cache


def fixed(items, budget, r, order):
    """best play with the items tried in this order, each tapped on or dropped for good"""

    @lru_cache(None)
    def v(gold, k, taps):
        if k == len(order):
            return r * gold
        best = v(gold, k + 1, 0)
        c, p, n, val = items[order[k]]
        if gold >= c:
            q = 1.0 if taps + 1 == n else p
            best = max(best, q * (val + v(gold - c, k + 1, 0)) + (1 - q) * v(gold - c, k, taps + 1))
        return best

    return v(budget, 0, 0)


def adaptive(items, budget, r):
    """best play choosing the next item after seeing how the last ones went"""

    @lru_cache(None)
    def start(gold, left):
        best = r * gold
        for i in range(len(items)):
            if left >> i & 1:
                best = max(best, on(gold, left & ~(1 << i), i, 0))
        return best

    @lru_cache(None)
    def on(gold, left, i, taps):
        c, p, n, val = items[i]
        best = start(gold, left)
        if gold >= c:
            q = 1.0 if taps + 1 == n else p
            best = max(best, q * (val + start(gold - c, left)) + (1 - q) * on(gold - c, left, i, taps + 1))
        return best

    return start(budget, (1 << len(items)) - 1)


def report(items, budget, r):
    orders = {o: fixed(items, budget, r, o) for o in itertools.permutations(range(len(items)))}
    best = max(orders, key=orders.get)
    a = adaptive(items, budget, r)
    for o, x in sorted(orders.items(), key=lambda t: -t[1]):
        print(f"  order {' '.join('ABCDEFGH'[i] for i in o)}: {x:.3f}")
    print(f"  choosing as it goes: {a:.3f}, {a / orders[best] - 1:+.1%} over the best fixed order")
    return a, orders[best]


def item(rng):
    n = rng.randint(1, 4)
    return (rng.randint(1, 4), rng.choice([0.25, 0.5, 0.75]), n, rng.randint(1, 10))


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    # A: a gamble, either cheap or dear. B and C: sure, and only one fits after A goes badly.
    items = [(2, 0.5, 2, 6.0), (4, 1.0, 1, 6.0), (2, 1.0, 1, 2.5)]
    print("example: A two taps of 2 at 50% (sure on the 2nd), worth 6; B one tap of 4, worth 6; C one tap of 2, worth 2.5; budget 6")
    for r in (0.0, 0.5):
        print(f" gold left worth {r} a gold:")
        report(items, 6, r)

    # how big the gain gets on random cases, and whether it shrinks as cases grow
    rng = random.Random(1)
    for count in (2, 3, 4, 5):
        gaps = []
        for _ in range(300 if count < 5 else 60):
            its = [item(rng) for _ in range(count)]
            mean_cost = sum(c * (1 / p if n > 1 else 1) for c, p, n, _ in its)
            budget = rng.randint(2, max(3, int(mean_cost)))
            r = rng.choice([0.0, 0.5, 1.0])
            orders = [fixed(its, budget, r, o) for o in itertools.permutations(range(count))]
            a = adaptive(its, budget, r)
            gaps.append(a / max(orders) - 1 if max(orders) > 0 else 0.0)
        gaps.sort()
        print(f"{count} items: gain from choosing as it goes, median {gaps[len(gaps) // 2]:.1%}, 90th percentile {gaps[len(gaps) * 9 // 10]:.1%}, most {gaps[-1]:.1%}; zero in {sum(g < 1e-9 for g in gaps)} of {len(gaps)}")


if __name__ == "__main__":
    main()
