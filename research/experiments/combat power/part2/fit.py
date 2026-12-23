"""Fits the Part 2 DPS combat power on characters.json: python fit.py [--cv] [--off]

CP = 288 x e^c0 x base attack / 10^6 x prod(1 + factor) + orb. --cv holds out whole rosters, --off lists the characters that don't fit.
"""
import json
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from scipy.optimize import least_squares

sys.stdout.reconfigure(encoding="utf8")
SUPPORTS = {"바드", "도화가", "홀리나이트", "발키리"}
GRUDGE = "원한"
MAIN = {"저주받은 인형", "타격의 대가", "바리케이드", "안정된 상태", "달인의 저력", "질량 증가", "돌격대장", "아드레날린", "예리한 둔기",
        "기습의 대가", "결투의 대가", "속전속결", "슈퍼 차지", "마나 효율 증가"}
GEM_DAMAGE = np.array([0, 8, 12, 16, 20, 24, 28, 32, 36, 40, 44, 48, 50.0])
CARDS = np.log(np.array([500, 450, 400, 350, 300, 200, 0]) / 1e4 + 1) - np.log(1.05)


def core_bp(order, slot, name, points, grade):
    """Old factors of the ark grid cores, held: they did not change."""
    i = sum(points >= p for p in (10, 14, 17)) - 1
    if i < 0:
        return 0
    if order == "질서":
        v = {"해": (150, 400, 750), "달": (150, 400, 750), "별": (100, 250, 450)}[slot]
    elif name in ("현란한 공격", "불타는 일격", "공격"):
        v = (50, 100, 250)
    else:
        v = (0, 0, 0) if name in ("무기", "생명", "속도", "방어", "구원") else (0, 50, 150)
    i = min(i, {"전설": 1, "영웅": 0}.get(grade, 2))
    return v[i] + (100 if grade == "고대" and i == 2 else 0) + ((0, 17, 33, 50)[min(points, 20) - 17] if i == 2 else 0)


D = [c for c in json.loads(Path(__file__).with_name("characters.json").read_text(encoding="utf8"))
     if c["class"] not in SUPPORTS and c["ilvl"] >= 1675 and len(c["engravings"]) == 5 and all(e[0] in MAIN | {GRUDGE} for e in c["engravings"])]
col = lambda k: np.array([c[k] for c in D], float)
names, prior, width = [], [], []


def par(name, x, s):
    names.append(name), prior.append(x), width.append(s)
    return len(names) - 1


c0, prowess = par("c0", 1, 3), par("prowess, bp a point", 3, 2)
main = [par("engraving, relic step 0", 1400, 0.01), par("engraving, relic step 4", 1700, 60), par("engraving, slot level 7", 525, 60)]
grudge = [par("Grudge, relic step 0", 1800, 40), par("Grudge, relic step 4", 2100, 40), par("Grudge, slot level 7", 525, 40)]
gems = np.array([np.bincount(c["damage_gems"] + c["cooldown_gems"], minlength=13) for c in D])
gem = {l: par(f"gem level {l}", 10.7 * GEM_DAMAGE[l], 60) for l in range(1, 13) if gems[:, l].sum() > 5}
node = {k: par(f"node {k}, 120 levels", x, 300) for k, x in (("attack", 650), ("additional", 900), ("boss", 1200))}
line = {k: par(f"{k}, bp a unit", x, s) for k, x, s in (("skill_power", 130, 50), ("skill_damage", 100, 50), ("extreme", 5, 5), ("esther", 200, 200))}
orbs = {o: (par(f"orb {o}, CP flat", 0, 30), par(f"orb {o}, CP a million", 4, 3)) for o in sorted({c["orb"][0] for c in D if c["orb"][1] > 3})}
prior, width = np.array(prior, float), np.array(width, float)

group, y = np.array([c["group"] for c in D]), np.log(col("cp"))
E = [[(grudge if n == GRUDGE else main, l / 7, s / 4) for n, l, s in c["engravings"]] for c in D]
low, high, slot = (np.array([[e[0][i] for e in r] for r in E]) for i in range(3))
slot_level, step = (np.array([[e[i] for e in r] for r in E]) for i in (1, 2))
fixed = np.log(col("base_attack") * 288e-6) + np.array([sum(np.log1p(core_bp(*k) / 1e4) for k in c["cores"]) for c in D])
rest = [l for l in range(1, 13) if l not in gem]
fixed += (gems[:, rest] * np.log1p(10.7 * GEM_DAMAGE[rest] / 1e4)).sum(1)
stats = 3 * (col("crit") + col("spec") + col("swift"))
points, lines = {k: np.array([c["grid"].get(k, 0) for c in D]) / 120 for k in node}, {k: col(k) for k in line}
orb_name, orb_power = np.array([c["orb"][0] for c in D]), np.array([c["orb"][1] for c in D])
cards = np.zeros(len(D))


def model(x):
    o = x[c0] + fixed + cards + np.log1p((stats + x[prowess] * col_prowess) / 1e4)
    o += np.log1p((x[low] + (x[high] - x[low]) * step + x[slot] * slot_level) / 1e4).sum(1)
    for l, k in gem.items():
        o += gems[:, l] * np.log1p(x[k] / 1e4)
    for k, j in [*node.items(), *line.items()]:
        o += np.log1p(x[j] * (points[k] if k in points else lines[k]) / 1e4)
    o = np.exp(o)
    for n, (a, b) in orbs.items():
        o += np.where((orb_name == n) & (orb_power > 0), x[a] + x[b] * orb_power, 0)
    return np.log(np.maximum(o, 1))


col_prowess = col("prowess")


def fit(mask):
    z = np.zeros(len(names))

    def loss(z, t):
        r = (model(prior + width * z) - y)[mask] / t
        return np.r_[np.sign(r) * np.sqrt(2 * np.log1p(r * r / 2)), z * 0.3]

    for t in (0.01, 0.002, 0.0007):
        r = least_squares(loss, z, max_nfev=25, args=(t,))
        z = r.x
    return prior + width * z, np.sqrt(np.diag(np.linalg.pinv(r.jac.T @ r.jac))) * width


def held_out(k):
    order = np.random.default_rng(0).permutation(np.unique(group))
    test = np.isin(group, order[k::6])
    return np.where(test, model(fit(~test)[0]) - y, 0)


def spread(e):
    return " ".join(f"{n} {100 * np.quantile(abs(e), q):.2f}%" for n, q in (("median", 0.5), ("p75", 0.75), ("p90", 0.9)))


if __name__ == "__main__":
    print(len(D), "DPS")
    if "--cv" in sys.argv:  # without the card ranks, which are read off the CP
        with ProcessPoolExecutor(6) as ex:
            print("held out by roster:", spread(sum(ex.map(held_out, range(6)))))
    for _ in range(2):  # card rank of a roster: the step that fits all its characters
        x, _sd = fit(np.ones(len(D), bool))
        e = model(x) - y - cards
        for g in np.unique(group):
            q = group == g
            if q.sum() > 1:
                cards[q] = min(CARDS, key=lambda c: np.minimum(abs(e[q] + c), 0.004).sum() + (0.001 if c else 0))
    e = model(x) - y
    good = abs(e) < 0.0045
    print("all:", spread(e), "| within 0.45%:", good.sum())
    x, sd = fit(good)
    for n, v, s in zip(names, x, sd):
        print(f"{n:34} {v:8.2f} ± {s:.2f}")
    if "--off" in sys.argv:
        for i in np.argsort(-abs(e))[: (~good).sum()]:
            c = D[i]
            print(f"{100 * e[i]:+.2f}%", c["class"], c["roster_level"], c["ilvl"], c["cp"], c["engravings"], c["cores"])
