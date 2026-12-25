# Expected materials of each honing path step per week and region: the calculator's `simple` plans at that
# week's prices (crates/arena/src/bin/plan_costs.rs), scaled by the date's cost rules (timeline.py)
import json
import subprocess

import numpy as np
import pandas as pd

from forecasting import timeline
from forecasting.data import ROOT

BIN = ROOT / "target" / "release" / "plan_costs.exe"
OUT = ROOT / "research" / "forecasting" / "inputs"
# loa-buddy slug -> (calculator label, units per listed bundle); frontend/Utils/MarketDataFetcher.ts and Constants.ts
SLUGS = {
    "destiny-destruction-stone": ("Red", 100), "destiny-guardian-stone": ("Blue", 100), "destiny-leapstone": ("Leaps", 1),
    "abidos-fusion-material": ("Fusion", 1), "destiny-shard-pouch-l": ("Shards", 3000),
    "destiny-crystallized-destruction-stone": ("Serca Red", 100), "destiny-crystallized-guardian-stone": ("Serca Blue", 100),
    "great-destiny-leapstone": ("Serca Leaps", 1), "superior-abidos-fusion-material": ("Serca Fusion", 1),
    "glaciers-breath": ("Glacier's Breath", 1), "lavas-breath": ("Lava's Breath", 1),
    "tailoring-hellfire-11-14": ("11-14 Armor", 1), "metallurgy-hellfire-11-14": ("11-14 Weapon", 1),
    "tailoring-hellfire-15-18": ("15-18 Armor", 1), "metallurgy-hellfire-15-18": ("15-18 Weapon", 1),
    "tailoring-hellfire-19-20": ("19-20 Armor", 1), "metallurgy-hellfire-19-20": ("19-20 Weapon", 1),
}
FIXED = {"Gold": 1.0, "Silver": 0.0}  # silver has no market price
SERCA_MISSING = {"Serca Red": "Red", "Serca Blue": "Blue", "Serca Leaps": "Leaps", "Serca Fusion": "Fusion"}  # x5 before Serca listed


def week_of(t):
    # the Wednesday (West reset) a day's week starts on
    t = pd.DatetimeIndex(t).normalize()
    return t - pd.to_timedelta((t.dayofweek - 2) % 7, "D")


def prices(df, region):
    # gold per unit by week (rows) and label (columns), loa-buddy daily averages
    d = df[(df.source == "loa-buddy daily") & (df.region == region) & (df.metric == "avg") & df.item.isin(list(SLUGS))]
    item = d.item.astype(str)
    d = d.assign(label=item.map(lambda s: SLUGS[s][0]), value=d.value / item.map(lambda s: SLUGS[s][1]).astype(float))
    w = d.assign(week=week_of(d.time)).pivot_table(index="week", columns="label", values="value", aggfunc="mean", observed=True)
    for serca, t4 in SERCA_MISSING.items():
        w[serca] = w.get(serca, pd.Series(np.nan, index=w.index)).fillna(w[t4] * 5)
    for k, v in FIXED.items():
        w[k] = v
    return w.ffill()


def ensure_bin():
    if not BIN.exists():
        subprocess.run(["cargo", "build", "--release", "-p", "hf-arena", "--bin", "plan_costs"], cwd=ROOT, check=True)


def run(tier, prices_row, upgrades, double_balls):
    body = {"tier": tier, "prices": {k: float(v) for k, v in prices_row.items() if np.isfinite(v)}, "double_balls": double_balls,
            "scrolls": True, "upgrades": [{"piece": p, "level": lv, "advanced": a} for p, lv, a in upgrades]}
    out = json.loads(subprocess.run([str(BIN)], input=json.dumps(body), capture_output=True, text=True, check=True).stdout)
    return out["labels"], out["use"]


def upgrade_use(df, regions=("nae", "euc")):
    # expected use per single upgrade, week and region, with the date's rules applied (long table)
    ensure_bin()
    rows = []
    for region in regions:
        p = prices(df, region)
        for week, row in p.iterrows():
            steps = [u for _, _, ups in timeline.path(week) for u in ups]
            for tier in sorted({u[0] for u in steps}):
                ups = sorted({(u[1], u[2], u[3]) for u in steps if u[0] == tier})
                labels, use = run(tier, row, ups, week >= timeline.DOUBLE_BALLS)
                for (piece, level, adv), amounts in zip(ups, use):
                    for label, x in zip(labels, amounts):
                        if x:
                            rows.append((week, region, tier, piece, level, adv, label, x * timeline.scale(week, tier, level, adv, label)))
    return pd.DataFrame(rows, columns=["week", "region", "tier", "piece", "level", "advanced", "label", "use"])


def step_costs(use):
    # expected use per path step (all its upgrades, armour x5), week and region (long table)
    key = use.set_index(["week", "region", "tier", "piece", "level", "advanced"])
    rows = []
    for (week, region), g in key.groupby(level=["week", "region"]):
        g = g.droplevel(["week", "region"])
        for i, (name, ilvl, ups) in enumerate(timeline.path(week)):
            total = pd.concat([g.loc[(t, p, lv, a)].set_index("label")["use"] * n for t, p, lv, a, n in ups]).groupby(level=0).sum()
            rows += [(week, region, i, name, ilvl, label, x) for label, x in total.items()]
    return pd.DataFrame(rows, columns=["week", "region", "step", "name", "ilvl", "label", "use"])


def level_costs(df, region="nae"):
    # expected use and gold value of every single upgrade at the latest week's prices, for turning honing seen in the
    # analytics and lobby data into materials: (tier, piece, level, advanced, label, use, gold); vambrace Serca only
    ensure_bin()
    p = prices(df, region)
    week, row = p.index.max(), p.iloc[-1]
    rows = []
    for tier, pieces in ((0, ("armor", "weapon")), (1, ("armor", "weapon", "vambrace"))):
        ups = [(p, lv, False) for p in pieces for lv in range(1, 26)]
        ups += [(p, b, True) for p in ("armor", "weapon") for b in range(4)] if tier == 0 else []
        labels, use = run(tier, row, ups, True)
        for (piece, level, adv), amounts in zip(ups, use):
            for label, x in zip(labels, amounts):
                if x:
                    x *= timeline.scale(week, tier, level, adv, label)
                    rows.append((tier, piece, level, adv, label, x, x * row.get(label, 0)))
    out = pd.DataFrame(rows, columns=["tier", "piece", "level", "advanced", "label", "use", "gold"])
    out.to_csv(OUT / "level_costs.csv", index=False)
    return out


def build(df):
    OUT.mkdir(parents=True, exist_ok=True)
    use = upgrade_use(df)
    use.to_parquet(OUT / "upgrade_use.parquet")
    steps = step_costs(use)
    steps.to_parquet(OUT / "step_costs.parquet")
    return use, steps


if __name__ == "__main__":
    from forecasting.data import load

    use, steps = build(load())
    print(steps[steps.label.isin(["Red", "Blue", "Serca Red"])].groupby(["region", "name", "label"]).use.mean().round(0).to_string())
