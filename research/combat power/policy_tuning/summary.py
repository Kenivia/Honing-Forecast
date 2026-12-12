"""
Pools the per-scenario tables of pilot.rs outputs: each policy's gain over the best fixed plan, and over B taps.

    python summary.py results/<run>.txt...
"""

import math
import sys


def rows(path):
    out, names = [], None
    for line in open(path, encoding="utf-8"):
        w = line.split()
        if w[:3] == ["name", "char", "G"]:
            names = w[7:]
        elif names and len(w) == len(names) + 7 and w[2].endswith("k"):
            out.append({"name": w[0], "g": float(w[2][:-1]), "ups": int(w[3]), "fixed": float(w[6]),
                        **{n: float(x) for n, x in zip(names, w[7:])}})
    return names, out


def mean(xs):
    m = sum(xs) / len(xs)
    return m, math.sqrt(sum((x - m) ** 2 for x in xs) / max(len(xs) - 1, 1) / len(xs))


def show(xs):
    return "{:+.4f} ± {:.4f}".format(*mean(xs))


names, data = [], []
for path in sys.argv[1:]:
    names, more = rows(path)
    data += more
sys.stdout.reconfigure(encoding="utf-8")
print(len(data), "scenarios, best fixed plan", show([r["fixed"] for r in data]))
for n in names:
    d = sorted(r[n] - r["B_taps"] for r in data)
    print(f"{n:18} {show([r[n] for r in data])}   - B taps {show(d)}, median {d[len(d) // 2]:+.4f}, "
          f"without the best {show(d[:-1])}, over 0.001 / under -0.001: {sum(x > 1e-3 for x in d)} / {sum(x < -1e-3 for x in d)}")
d = [(r, r["juice_taps"] - r["B_taps"]) for r in data]
for lo, hi in ((200, 342), (342, 585), (585, 1001)):
    part = [x for r, x in d if lo <= r["g"] < hi]
    if part:
        print(f"juice taps - B taps at G {lo}-{hi}k ({len(part)}):", show(part))
