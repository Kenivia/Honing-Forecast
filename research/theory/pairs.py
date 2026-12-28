"""Two made-up systems of luck and a sure one, solved exactly: what finishing one before the other begins costs, and which
should go first (README.md, "What is proved about the order"). A system is steps of rising price, each with a random gain.

apart <cases>    gains add up
shared <cases>   in % CP together they give a + b + k a b; k is -0.01 for two systems that only add to one percentage
"""
import sys
from multiprocessing import Pool

import numpy as np


class System:
    def __init__(self, rng, grid, gain, slope, start, spread, most, top):
        self.gain, slope, start = rng.uniform(*gain), 10 ** rng.uniform(*slope), rng.uniform(*start)
        steps = int(min(most, max(3, np.ceil((top - start) / slope / self.gain + 3))))
        self.price = start + slope * self.gain * (np.arange(steps) + 0.5)
        self.costs = self.price * self.gain
        # nothing or one size, with the mean and spread asked for
        hit = 1 / (1 + rng.choice(spread) * rng.uniform(0.7, 1.4))
        low, part = divmod(self.gain / hit / grid, 1)
        law = {0: 1 - hit}
        for j, w in ((int(low), hit * (1 - part)), (int(low) + 1, hit * part)):
            law[j] = law.get(j, 0) + w
        self.law = list(law.items())
        self.step = sum(w * (j * grid) ** 2 for j, w in self.law) - self.gain**2
        self.turn = 1 / slope

    def luck(self, price):
        return self.step * np.count_nonzero(self.price <= price)


def mean(v, law, ax=0):
    """the value after a random gain; past the end is the end"""
    n = v.shape[ax]
    return sum(w * np.take(v, np.minimum(np.arange(n) + j, n - 1), axis=ax) for j, w in law)


def alone(s, end, ax=0):
    """the value by steps done if only this system is left"""
    v = [end]
    for cost in s.costs[::-1]:
        v.insert(0, np.minimum(end, cost + mean(v[0], s.law, ax)))
    return v


def free(a, b, end, ax=0):
    """changing over at will"""
    after = alone(b, end, ax)
    for cost in a.costs[::-1]:
        now = [np.minimum(end, cost + mean(v, a.law)) for v in after]
        for i in range(len(b.costs))[::-1]:
            now[i] = np.minimum(now[i], b.costs[i] + mean(now[i + 1], b.law, ax))
        after = now
    return after[0].flat[0]


def gives(s, end):
    """the law of what a system gives if it is played best for this end, and what its steps cost"""
    n = len(end)
    now, law, paid = np.eye(1, n)[0], np.zeros(n), 0.0
    for v, cost in zip(alone(s, end), [*s.costs, 0]):
        stop = v >= end - 1e-12
        law, now = law + now * stop, now * ~stop
        paid += cost * now.sum()
        now = sum(np.bincount(np.minimum(np.arange(n) + j, n - 1), w * now, n) for j, w in s.law)
    return [(j, w) for j, w in enumerate(law) if w > 0], paid


def blind(a, b, end):
    """neither sees how the other went: each played best against what the other gives, in turn"""
    best = np.inf
    for x, y in ((a, b), (b, a)):
        law, paid, last = [(0, 1.0)], 0.0, np.inf
        while (total := alone(x, mean(end, law))[0][0] + paid) < last - 1e-9:
            last = total
            law, paid = gives(x, mean(end, law))
            x, y = y, x
        best = min(best, last)
    return best


def apart(seed):
    rng, grid = np.random.default_rng(seed), 0.02
    n = int(rng.integers(100, 400))
    rise = rng.choice([0.03, 0.1, 0.3, 1.0]) * rng.uniform(0.7, 1.4)
    size = rng.choice([1, 5, 15, 40])
    left = np.ceil(np.arange(n, -1, -1) / size) * size * grid
    end = left + rise * left**2 / 2
    a, b = (System(rng, grid, (0.06, 0.4), (-1.3, 0.5), (0.3, 1.2), (0, 0.5, 2, 6), 60, 1 + rise * n * grid) for _ in "ab")
    # the price at which all together give what is needed
    at = np.linspace(0, 2 + rise * n * grid, 2000)
    got = [sum(s.gain * np.count_nonzero(s.price <= p) for s in (a, b)) + max(0, p - 1) / rise for p in at]
    price = at[np.searchsorted(got, n * grid)]
    ab, ba = alone(a, alone(b, end)[0])[0][0], alone(b, alone(a, end)[0])[0][0]
    return a.luck(price), b.luck(price), a.turn, b.turn, free(a, b, end), ab, ba, blind(a, b, end)


SHARED = (-0.08, -0.04, 0, 0.04, 0.08)


def shared(seed):
    rng, grid = np.random.default_rng(seed), 0.1
    need, rise = rng.uniform(3, 6), rng.choice([0, 0.05, 0.2, 0.6]) * rng.uniform(0.7, 1.4)
    a, b = (System(rng, grid, (0.25, 0.7), (-0.9, 0.3), (0.4, 0.9), (0, 0.5, 1.5, 4), 14, 1.6) for _ in "ab")
    x, y = np.meshgrid(*[np.arange(0, 9.05, grid)] * 2, indexing="ij")
    out = []
    for k in SHARED:
        left = np.maximum(need - (x + y + k * x * y), 0)
        end = left + rise * left**2 / 2
        ab, ba = alone(a, alone(b, end, 1)[0])[0][0, 0], alone(b, alone(a, end)[0], 1)[0][0, 0]
        out += [free(a, b, end, 1), ab, ba]
    return out


def rule(name, first, ab, ba, free):
    """how often it names the cheaper order, where they differ by over 0.01%, and what following it costs"""
    near = np.abs(ab - ba) > 1e-4 * free
    gold = np.where(first, ab, ba)
    print(f"{name}: right in {np.mean((first == (ab < ba))[near]):.0%} of {near.sum()}, dearer than at will by {gold.sum() / free.sum() - 1:.2%}")


if __name__ == "__main__":
    mode, cases = sys.argv[1], int(sys.argv[2])
    with Pool() as p:
        r = np.array(p.map(globals()[mode], range(cases), chunksize=4)).T
    if mode == "apart":
        va, vb, fa, fb, free, ab, ba, none = r
        for name, x in (("better order", np.minimum(ab, ba)), ("worse order", np.maximum(ab, ba)), ("neither sees the other", none)):
            print(f"{name}: dearer than at will by {x.sum() / free.sum() - 1:.2%}, {(x / free).max() - 1:.1%} at worst")
        rule("more luck first", va >= vb, ab, ba, free)
        rule("more luck by flexibility first", va / fa >= vb / fb, ab, ba, free)
        over = np.concatenate([(ab - free) - (none - ba), (ba - free) - (none - ab)]) / np.tile(free, 2)
        print(f"no way back loses at most what the second's luck is worth to the first: {np.mean(over < 1e-6):.0%}, broken by {over.max():.1%} at worst")
    else:
        plain = r[7] - r[8]
        for k, free, ab, ba in zip(SHARED, r[::3], r[1::3], r[2::3]):
            clear = (np.abs(ab - ba) > 1e-3 * free) & (np.abs(plain) > 1e-3 * r[6])
            print(f"k {k:+}: better order dearer than at will by {np.minimum(ab, ba).sum() / free.sum() - 1:.2%}, the same as without sharing in {np.mean(((ab < ba) == (plain < 0))[clear]):.0%} of {clear.sum()}")
