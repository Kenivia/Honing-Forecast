# Inputs of the player simulation (crates/simulation, AI notes/Forecasting/Simulation.md): one JSON with the window's
# weeks, path (each upgrade with its cost rule scale), prices per region, one character's income by 10-ilvl bin and week
# (and the week before the window, for the start) and the starting gear states with their shares and active shares
import json

import numpy as np
import pandas as pd

from forecasting import costs, income, population, timeline
from forecasting.data import ROOT

OUT = ROOT / "research" / "forecasting" / "inputs" / "sim_inputs.json"
START, END = timeline.SERCA, timeline.VAMBRACE  # one path era
REGIONS = ("nae", "euc")
SKIP = {"Gems", "Special Leap", "Serca Special Leap"}  # free taps and gems are not modelled
BINS = list(range(1640, 1810, 10))


def steps(week):
    return [{"name": n, "ilvl": i, "upgrades": [{"tier": t, "piece": p, "level": lv, "advanced": a, "count": c} for t, p, lv, a, c in ups]}
            for n, i, ups in timeline.path(week)]


def scale(week, u):
    # timeline.scale of an upgrade, as {label: factor} where not 1
    f = {lb: timeline.scale(week, u["tier"], u["level"], u["advanced"], lb) for lb in [*timeline.ADV_CUT_SCALE, "Gold"]}
    return {k: v for k, v in f.items() if v != 1.0}


def incomes(weeks, ilvls):
    # per week, per item level: {label: [bound units, tradable units]} (roster scope in full: one-character rosters)
    t = income.table(weeks, ilvls)
    t = t[~t.label.isin(SKIP)]
    t = t.assign(kind=np.where(t.band == "tradable", 1, 0))
    g = t.groupby(["week", "ilvl", "label", "kind"]).units.sum()
    out = []
    for w in weeks:
        row = []
        for s in ilvls:
            d = {}
            for (lb, k), v in g.loc[(w, s)].items():
                d.setdefault(lb, [0.0, 0.0])[k] = float(v)
            row.append(d)
        out.append(row)
    return out


def ilvl6(gear):
    # six times the item level: T4 1590 + 5 a level + 1 an advanced level, Serca 1675 + 5 a level
    return sum(1590 + 5 * lv + adv if t == 0 else 1675 + 5 * lv for t, lv, adv in gear)


def path_states():
    # every gear state on the T4 path before Serca from 1640, one piece at a time (by level, weapon then armour)
    g = [[0, 10, 0] for _ in range(6)]
    out = [[p[:] for p in g]]
    for _, _, ups in timeline.T4_START + timeline.T4_END:
        moves = sorted((lv, p, adv) for _, piece, lv, adv, _ in ups for p in ([0] if piece == "weapon" else range(1, 6)))
        for lv, p, adv in moves:
            g[p][2 if adv else 1] = 10 * (lv + 1) if adv else lv
            out.append([p[:] for p in g])
    return out


def start_states(df):
    # characters at Serca's launch: lostark.bible's last page before it by 10-ilvl bin (the site stopped at 1740: 1750+
    # from the last two bins' ratio, nothing past the T4 cap), each bin's share split evenly over the path states in it
    s = population.shares(df)
    row = s[s.index < START].iloc[-1]
    at = {b: row[b] for b in range(1640, 1750, 10)}
    at[1750], at[1760] = at[1740] ** 2 / at[1730], 0.0
    states = path_states()
    bins = [1640 + 10 * ((ilvl6(g) - 6 * 1640) // 60) for g in states]
    active = population.active(df, START)
    out = []
    for g, b in zip(states, bins):
        il = ilvl6(g) / 6
        out.append({"gear": g, "ilvl": il, "share": (at[b] - at[b + 10]) / at[1640] / bins.count(b),
                    "active": float(active[max(e for e in active if e <= il)])})
    return out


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
        "income": incomes(weeks, BINS),
        "pre_income": incomes([START - pd.Timedelta(days=7)], BINS)[0],
        "start_states": start_states(df),
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(out))
    return out


if __name__ == "__main__":
    from forecasting.data import load

    o = build(load())
    st = pd.DataFrame(o["start_states"])
    st["bin"] = (st.ilvl // 10 * 10).astype(int)
    print(len(o["weeks"]), "weeks,", len(st), "starting states")
    print(st.groupby("bin").agg(states=("share", "size"), share=("share", "sum"), active=("active", "first")).round(4).to_string())
