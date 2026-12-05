# Inputs of the player simulation (crates/simulation, AI notes/Forecasting/Simulation.md): one JSON with the window's
# weeks, path (each upgrade with its cost rule scale), prices per region, one character's income by step and week, and the starting shares
import json

import numpy as np
import pandas as pd

from forecasting import costs, income, population, timeline
from forecasting.data import ROOT

OUT = ROOT / "research" / "forecasting" / "inputs" / "sim_inputs.json"
START, END = timeline.SERCA, timeline.VAMBRACE  # one path era
REGIONS = ("nae", "euc")
SKIP = {"Gems", "Special Leap", "Serca Special Leap"}  # free taps and gems are not modelled


def steps(week):
    # the path's steps with the item level a character on each sits at
    path = timeline.path(week)
    starts = [1640] + [ilvl for _, ilvl, _ in path[:-1]]
    return [{"name": n, "start": s, "ilvl": i, "upgrades": [{"tier": t, "piece": p, "level": lv, "advanced": a, "count": c} for t, p, lv, a, c in ups]}
            for (n, i, ups), s in zip(path, starts)]


def scale(week, u):
    # timeline.scale of an upgrade, as {label: factor} where not 1
    f = {lb: timeline.scale(week, u["tier"], u["level"], u["advanced"], lb) for lb in [*timeline.ADV_CUT_SCALE, "Gold"]}
    return {k: v for k, v in f.items() if v != 1.0}


def incomes(weeks, starts):
    # per week, per step: {label: [bound units, tradable units]} (roster scope in full: one-character rosters)
    t = income.table(weeks, sorted(set(starts)))
    t = t[~t.label.isin(SKIP)]
    t = t.assign(kind=np.where(t.band == "tradable", 1, 0))
    g = t.groupby(["week", "ilvl", "label", "kind"]).units.sum()
    out = []
    for w in weeks:
        row = []
        for s in starts:
            d = {}
            for (lb, k), v in g.loc[(w, s)].items():
                d.setdefault(lb, [0.0, 0.0])[k] = float(v)
            row.append(d)
        out.append(row)
    return out


def start_shares(df, path):
    # share of characters at 1640+ on each step at the window's start; the last entry is done (1800+)
    row = population.weekly(df).loc[START]
    at = [population.at(row, st["start"]) for st in path] + [population.at(row, path[-1]["ilvl"])]
    at = [0.0 if np.isnan(a) else a for a in at]
    mass = [at[i] - at[i + 1] for i in range(len(path))] + [at[-1]]
    return [m / at[0] for m in mass]


def build(df):
    weeks = list(pd.date_range(START, END - pd.Timedelta(days=1), freq="7D"))
    path = steps(weeks[0])
    assert all(timeline.path(w) == timeline.path(weeks[0]) for w in weeks)
    for u in (u for st in path for u in st["upgrades"]):
        u["scale"] = scale(weeks[0], u)
        assert u["scale"] == scale(weeks[-1], u)
    prices = {}
    for r in REGIONS:
        p = costs.prices(df, r).reindex(weeks, method="ffill")
        prices[r] = [{k: float(v) for k, v in row.items() if np.isfinite(v)} for _, row in p.iterrows()]
    out = {
        "weeks": [str(w.date()) for w in weeks],
        "double_balls": [bool(w >= timeline.DOUBLE_BALLS) for w in weeks],
        "steps": path, "prices": prices,
        "income": incomes(weeks, [st["start"] for st in path]),
        "start": start_shares(df, path),
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(out))
    return out


if __name__ == "__main__":
    from forecasting.data import load

    o = build(load())
    print(len(o["weeks"]), "weeks;", [round(x, 4) for x in o["start"]])
