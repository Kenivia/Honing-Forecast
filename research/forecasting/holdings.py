# Holdings, to pin the commit rule's q (AI notes/Forecasting/Simulation.md): the site's analytics (tradable gold in weeks
# of the roster's tradable gold income; the share of gold a hone takes) against a simulation run's sample (held.csv,
# hones.csv), characters at 1730+
import json
import sys

import numpy as np
import pandas as pd

from forecasting import income, sim_inputs
from forecasting.data import ROOT, RUNS

Q = [0.1, 0.25, 0.5, 0.75, 0.9]
BINS = list(range(1640, 1810, 10))
WEEK = pd.Timestamp("2026-11-04")  # income for the analytics' weeks
LAST = 8  # the window's last weeks, against the analytics (after it)


def bin_of(il):
    return min(1800, max(1640, int(il // 10 * 10)))


def quantiles(x, w=None):
    # weighted quantiles Q
    x = np.asarray(x, float)
    w = np.ones_like(x) if w is None else np.asarray(w, float)
    o = np.argsort(x)
    c = np.cumsum(w[o]) / w.sum()
    return [float(x[o][np.searchsorted(c, q)]) for q in Q]


def analytics():
    # (gold weeks per roster-day, weighted so each roster counts once; spent share per hone where gold fell)
    sys.path.insert(0, str(ROOT / "scripts" / "analytics"))
    from load import load
    from derive import honing_events

    d = load()
    s = d["snaps"][(d["snaps"].kind == "After export") & ~d["snaps"].ignored]
    m = d["mats"]
    gold = m[(m.label == "Gold") & (m.band == "tradable")].groupby("hash").amount.max()  # no row: not read
    s = s.assign(gold=s.hash.map(gold)).dropna(subset=["gold"]).sort_values("time")
    gear = d["gear"][d["gear"].reason == "gear"].sort_values("received")
    il = gear.groupby("char").ilvl.last()
    chars = gear.groupby("roster").char.unique()
    t = income.table([WEEK], BINS)
    g = t[(t.label == "Gold") & (t.band == "tradable")].groupby(["ilvl", "scope"]).units.sum()

    def weekly(r):
        # the roster's tradable gold income: each character's own, the roster's once at its main; and the main's bin
        b = [bin_of(il[c]) for c in chars.get(r, []) if c in il and il[c] >= 1640]
        return (sum(g.get((x, "character"), 0) for x in b) + g.get((max(b), "roster"), 0), max(b)) if b else (np.nan, 0)

    days = s.assign(day=s.time.dt.floor("D")).groupby(["roster", "day"]).tail(1)
    inc = {r: weekly(r) for r in days.roster.unique()}
    days = days.assign(weeks=days.gold / days.roster.map(lambda r: inc[r][0]), main=days.roster.map(lambda r: inc[r][1]))
    days = days[days.main >= 1730].dropna(subset=["weeks"])
    days = days.assign(weight=1 / days.groupby("roster").roster.transform("size"))
    owner = d["gear"].drop_duplicates("char").set_index("char").roster
    rows = []
    for ch, ev in honing_events(d["gear"]).items():
        if il.get(ch, 0) < 1730:
            continue
        x = s[s.roster == owner.get(ch)]
        for t_, _ in ev:
            t_ = pd.Timestamp(t_)
            b, a = x[x.time <= t_], x[x.time > t_]
            if len(b) and len(a) and (t_ - b.time.iloc[-1]).total_seconds() <= 72 * 3600 \
                    and (a.time.iloc[0] - t_).total_seconds() <= 72 * 3600:
                rows.append((b.gold.iloc[-1], a.gold.iloc[0]))
    h = pd.DataFrame(rows, columns=["before", "after"])
    h = h[(h.before > 0) & (h.after < h.before)]  # gold fell (unchanged: not read; rose: income or sales)
    return days[["weeks", "weight"]], (1 - h.after / h.before).rename("spent")


def simulated(rid):
    # the same from a run's sample: active characters at 1730+ in the window's last weeks
    path = RUNS / "simulation" / rid
    inputs = json.loads(sim_inputs.OUT.read_text())
    weeks = inputs["weeks"][-LAST:]
    base = {(w, b): inputs["income"][i][BINS.index(b)].get("Gold", [0, 0])[1] for i, w in enumerate(inputs["weeks"]) for b in BINS}
    held = pd.read_csv(path / "held.csv")
    held = held[held.week.isin(weeks) & (held.ilvl >= 1730)]
    gw = held.gold.clip(lower=0) / [base[(w, b)] for w, b in zip(held.week, held.ilvl)]
    hones = pd.read_csv(path / "hones.csv")
    hones = hones[hones.week.isin(weeks) & (hones.ilvl >= 1730) & (hones.gold_before > 0) & (hones.gold_after < hones.gold_before)]
    return gw, (1 - hones.gold_after.clip(lower=0) / hones.gold_before).rename("spent")


def compare(rid, obs=None):
    # quantiles side by side, and the distances: gold weeks on log(1 + weeks), spent share as is
    days, spent = obs or analytics()
    gw, sp = simulated(rid)
    o_g, s_g, o_s, s_s = quantiles(days.weeks, days.weight), quantiles(gw), quantiles(spent), quantiles(sp)
    table = pd.DataFrame({"gold weeks (analytics)": o_g, "gold weeks (sim)": s_g, "spent share (analytics)": o_s,
                          "spent share (sim)": s_s}, index=Q)
    d_gold = float(np.mean(np.abs(np.log1p(o_g) - np.log1p(s_g))))
    d_spent = float(np.mean(np.abs(np.array(o_s) - np.array(s_s))))
    return table, d_gold, d_spent
