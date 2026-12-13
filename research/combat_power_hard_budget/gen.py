"""
Scenarios for the hard-budget honing policies (README.md, "Honing policy").

    python gen.py     results/pairs.json (40 scenarios of 2 upgrades), tune.json (40 of 3-6), bare.json (20 of 3-5,
                      nothing owned), large.json (12 of 7-9), and held.json (60 of 3-6, from other rosters)

    python gen.py gems    small.json (12: 2 upgrades, nothing owned, an order and a chaos gem), mixed.json (60 of 3-6
                          upgrades and 6-30 uncut gems) and mixed_held.json (100, other rosters, the other half of the grids)

Gems: real DPS grids (../combat power/gem_tuning) of the item level the honing state has; uncut gems made up, 12 / 26 / 62%
epic / rare / uncommon as a week's income (user).
As ../combat power/policy_tuning/gen.py (real Serca states, stock cut to the upgrades kept), with bound gold: none for
a third, else up to the gold fees of those upgrades. Budgets are set by the runner.
"""

import json
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "combat power/policy_tuning"))
import gen as tuning  # noqa: E402

GRIDS = HERE.parent / "combat power/gem_tuning/results"


def fees(r):
    start = r["model"]["start"]
    return sum(tuning.demand(p, ui)["Gold"] for p in range(6) for ui in range(start[p], r["top"][p]))


def bare(r):
    for m in r["payload"]["materials"].values():
        m["bound"] = m["roster"] = m["tradable"] = 0.0


def uncut(rng, rarity, side):
    return {"name": "", "base": rng.randrange(3), "side": side, "rarity": rarity, "sl": rng.sample(range(4), 2)}


def gems(by_split):
    for file, split, half, n, seed in [("small", "dev", "tune", 12, 21), ("mixed", "dev", "tune", 60, 22), ("mixed_held", "test", "held", 100, 23)]:
        rng, chars, grids = random.Random(seed), by_split[split], json.loads((GRIDS / f"{half}.json").read_text())["scenarios"]
        rows = []
        for i in range(n):
            shape = {"pieces": (1, 2), "ups": (2, 2)} if file == "small" else {}
            r = tuning.scenario(rng, f"{file}{i}", chars, **shape)
            r["payload"]["materials"]["Gold"]["bound"] = fees(r) * max(0.0, rng.uniform(-0.5, 1.0))
            level = 1675 + 5 * sum(r["model"]["start"]) / 6
            band = max(b for b in (1700, 1740, 1760, 1780) if b <= max(level, 1700))
            grid = rng.choice([g for g in grids if g["band"] == band])
            if file == "small":
                bare(r)
                # an epic in a third: far more states to solve
                r["uncut"] = [uncut(rng, 0 if i % 3 == 0 and s == 0 else rng.choice((1, 2)), s) for s in (0, 1)]
            else:
                r["uncut"] = [uncut(rng, rng.choices((0, 1, 2), (12, 26, 62))[0], rng.randrange(2)) for _ in range(rng.randint(6, 30))]
            rows.append({**r, "band": band, "cores": grid["cores"], "grid": grid["grid"]})
        (HERE / f"results/{file}.json").write_text(json.dumps(rows), encoding="utf-8", newline="\n")
        print(file, n, "bands", sorted(r["band"] for r in rows))


if __name__ == "__main__":
    by_split = tuning.states()
    if sys.argv[1:] == ["gems"]:
        gems(by_split)
        sys.exit()
    (HERE / "results").mkdir(exist_ok=True)
    for file, split, n, seed, shape in [("pairs", "dev", 40, 11, {"pieces": (1, 2), "ups": (2, 2)}),
                                        ("tune", "dev", 40, 12, {}),
                                        ("bare", "dev", 20, 13, {"pieces": (2, 3), "ups": (3, 5)}),
                                        ("large", "dev", 12, 14, {"pieces": (3, 4, 5), "ups": (7, 9)}),
                                        ("held", "test", 60, 15, {})]:
        rng, chars = random.Random(seed), by_split[split]
        if file == "large":
            chars = {k: [s for s in v if len(s[0]) >= 5 and max(s[0].values()) <= 22] for k, v in chars.items()}
            chars = {k: v for k, v in chars.items() if v}
        rows = []
        for i in range(n):
            r = tuning.scenario(rng, f"{file}{i}", chars, **shape)
            r["payload"]["materials"]["Gold"]["bound"] = fees(r) * max(0.0, rng.uniform(-0.5, 1.0))
            if file == "bare":
                bare(r)
            rows.append(r)
        (HERE / f"results/{file}.json").write_text(json.dumps(rows), encoding="utf-8", newline="\n")
        print(file, n)
