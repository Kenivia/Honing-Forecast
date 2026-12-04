"""Option 2: the average player's plan scored on random stocks, against the measured error.
Run after `arena income --fixed`: python -P research/income/income_noise/fixed.py [mode]"""

import json
import sys
from pathlib import Path

import numpy as np

RUNS = Path(__file__).parent / "runs"
MODE = sys.argv[1] if len(sys.argv) > 1 else "both"
SHOWN = ["Serca Fusion", "Lava's Breath", "Serca Blue"]


def load(name):
    return [json.loads(line) for line in (RUNS / f"{name}.jsonl").open()]


def by_week(rows):
    out = {}
    for row in rows:
        out.setdefault(row["week"], {})[row["player"]] = row
    return out


plan = {r["week"]: r for r in load("fixed_plan")}
average = {r["week"]: r for r in load("average")}
players, fixed = by_week(load(f"players_{MODE}")), by_week(load(f"fixed_{MODE}"))
rng = np.random.default_rng(0)
print("| week | measured error | ±95% | fixed-plan correction | left over | K=32 sd | mirrored | 16 pairs sd | " + " | ".join(f"{k} measured / corrected" for k in SHOWN) + " |")
print("|---" * (8 + len(SHOWN)) + "|")
for week in sorted(plan):
    ids = sorted(players[week])
    real = np.array([players[week][p]["cost"] for p in ids])
    held = np.array([fixed[week][p]["cost"] for p in ids])
    measured = real.mean() - average[week]["cost"]
    correction = held.mean() - plan[week]["cost"]
    # spread of the correction from 32 random stocks
    k32 = np.std([rng.choice(held, 32).mean() for _ in range(2000)])
    pair = (held + np.array([fixed[week][p]["audit"][0] for p in ids])) / 2
    mirrored = pair.mean() - plan[week]["cost"]
    p16 = np.std([rng.choice(pair, 16).mean() for _ in range(2000)])
    cells = []
    for k in SHOWN:
        a = average[week]["chance"][k][2]
        m = np.mean([players[week][p]["chance"][k][2] for p in ids]) - a
        c = np.mean([fixed[week][p]["chance"][k][2] for p in ids]) - plan[week]["chance"][k][2]
        cells.append(f"{100 * m:+.1f} / {100 * c:+.1f}")
    print(
        f"| {week} | {measured:+,.0f} | {1.96 * real.std(ddof=1) / len(real) ** 0.5:,.0f} | {correction:+,.0f} | "
        f"{measured - correction:+,.0f} | {k32:,.0f} | {mirrored:+,.0f} | {p16:,.0f} | " + " | ".join(cells) + " |"
    )
