"""Tables and plots of `pnpm arena income`. Run: python research/income/income_noise/analyse.py [runs folder]

cost: expected tradable gold spent less leftover value (positive = gold still needed).
total = mean of random players - average player
      = averaging (mean of costs - cost of the mean stock) + mean income (mean stock - average player)
"""

import json
import sys
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np

RUNS = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).parent / "runs")
MODES = [m for m in ("both", "rift", "hell") if (RUNS / f"mean_{m}.jsonl").exists()]
SHOWN = ["Serca Red", "Serca Blue", "Serca Leaps", "Serca Fusion", "Lava's Breath", "Glacier's Breath"]


def load(name):
    return [json.loads(line) for line in (RUNS / f"{name}.jsonl").open()]


def by_week(rows):
    out = {}
    for row in rows:
        out.setdefault(row["week"], []).append(row)
    return out


def features(rows):
    keys = sorted({(b, k) for r in rows for b in range(3) for k in r["stock"]["owned"][b]})
    x = np.array([[r["stock"]["owned"][b].get(k, 0) for b, k in keys] + [r["stock"]["special"]] for r in rows])
    return x - x.mean(0)


average = {r["week"]: r for r in load("average")}
report = []
data = {}
for mode in MODES:
    players, mean = by_week(load(f"players_{mode}")), {r["week"]: r for r in load(f"mean_{mode}")}
    table = []
    for week in sorted(players):
        rows = players[week]
        cost = np.array([r["cost"] for r in rows])
        n = len(cost)
        x = features(rows)
        x = x / np.where(x.std(0) > 0, x.std(0), 1)
        # the linear part of a player's cost cancels against the mean stock, so it is not noise there
        fit = np.linalg.lstsq(x, cost - cost.mean(), rcond=None)[0]
        resid = cost - cost.mean() - x @ fit
        chance = {k: np.mean([r["chance"][k] for r in rows], 0) for k in average[week]["chance"]}
        table.append(
            dict(
                week=week,
                n=n,
                average=average[week]["cost"],
                players=cost.mean(),
                mean_stock=mean[week]["cost"],
                total=cost.mean() - average[week]["cost"],
                total_ci=1.96 * cost.std(ddof=1) / n**0.5,
                averaging=cost.mean() - mean[week]["cost"],
                averaging_ci=1.96 * resid.std(ddof=1) / n**0.5,
                income=mean[week]["cost"] - average[week]["cost"],
                spread=cost.std(ddof=1),
                p5=np.percentile(cost, 5),
                p95=np.percentile(cost, 95),
                chance=chance,
                chance_mean=mean[week]["chance"],
            )
        )
    data[mode] = table

    weekly = -np.diff([t["average"] for t in table]).mean() if len(table) > 1 else np.nan
    report.append(f"\n## {mode}: {table[0]['n']} players, average player's cost falls {weekly:,.0f} a week\n")
    report.append("| week | average player | random players | total error | ±95% | averaging | ±95% | mean income | player spread (sd) |")
    report.append("|---|---|---|---|---|---|---|---|---|")
    for t in table:
        report.append(
            "| {week} | {average:,.0f} | {players:,.0f} | {total:+,.0f} | {total_ci:,.0f} | {averaging:+,.0f} | "
            "{averaging_ci:,.0f} | {income:+,.0f} | {spread:,.0f} |".format(**t)
        )
    report.append("\nChance to afford (bound + roster + tradable), random players' mean less the average player's, in points:\n")
    report.append("| week | " + " | ".join(SHOWN) + " |")
    report.append("|---" * (len(SHOWN) + 1) + "|")
    for t in table:
        cells = []
        for k in SHOWN:
            a, p = average[t["week"]]["chance"][k][2], t["chance"][k][2]
            cells.append(f"{100 * (p - a):+.1f} ({100 * a:.0f}%)")
        report.append(f"| {t['week']} | " + " | ".join(cells) + " |")

    audit = np.sum([r["audit"] for r in load(f"players_{mode}")], 0)
    if audit[0]:
        report.append(
            f"\nQuick ranking against full runs: {int(audit[1])}/{int(audit[0])} picks within 1 g, "
            f"mean loss {audit[2] / audit[0]:,.0f} g a pick."
        )

(RUNS / "tables.md").write_text("\n".join(report) + "\n", encoding="utf-8")

fig, axes = plt.subplots(len(MODES), 2, figsize=(13, 3.6 * len(MODES)), squeeze=False)
for (left, right), mode in zip(axes, MODES):
    t = data[mode]
    w = [r["week"] for r in t]
    left.fill_between(w, [r["p5"] for r in t], [r["p95"] for r in t], alpha=0.2, label="players 5-95%")
    left.plot(w, [r["players"] for r in t], label="random players (mean)")
    left.plot(w, [r["average"] for r in t], "--", label="average player")
    left.set_title(f"{mode}: cost")
    left.legend()
    for key, ci, label in (("total", "total_ci", "total"), ("averaging", "averaging_ci", "averaging"), ("income", None, "mean income")):
        y = np.array([r[key] for r in t])
        right.plot(w, y, label=label)
        if ci:
            c = np.array([r[ci] for r in t])
            right.fill_between(w, y - c, y + c, alpha=0.2)
    right.axhline(0, color="grey", lw=0.8)
    right.set_title(f"{mode}: error (gold)")
    right.legend()
    for ax in (left, right):
        ax.set_xlabel("week")
fig.tight_layout()
fig.savefig(RUNS / "cost.png", dpi=120)

fig, axes = plt.subplots(len(MODES), len(SHOWN), figsize=(3 * len(SHOWN), 3 * len(MODES)), squeeze=False)
for row, mode in zip(axes, MODES):
    t = data[mode]
    w = [r["week"] for r in t]
    for ax, k in zip(row, SHOWN):
        ax.plot(w, [100 * r["chance"][k][2] for r in t], label="random players (mean)")
        ax.plot(w, [100 * average[x]["chance"][k][2] for x in w], "--", label="average player")
        ax.set_title(f"{mode}: {k}", fontsize=9)
        ax.set_ylim(-3, 103)
axes[0][0].legend(fontsize=7)
fig.tight_layout()
fig.savefig(RUNS / "chance.png", dpi=110)
print("\n".join(report))
