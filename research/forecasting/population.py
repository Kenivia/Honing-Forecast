# Progression from lostark.bible (NA + CE together, Market.md): the share of characters at or above each item level
# by week, and the share that passes each honing path step a week (the demand driver; shared by both regions)
import json

import numpy as np
import pandas as pd

from forecasting import timeline
from forecasting.costs import week_of
from forecasting.data import ROOT


def shares(df):
    # percent of characters at or above each 10-ilvl bin, one row per page; the gap estimate where no page
    d = df[(df.source == "bible stats") & (df.item == "characters") & (df.metric == "share_at_least")]
    w = d.pivot_table(index="time", columns="ilvl", values="value", observed=True)
    e = df[(df.source == "bible estimate") & (df.metric == "share_at_least_estimate")]
    e = e.pivot_table(index="time", columns="ilvl", values="value", observed=True)
    return pd.concat([w, e]).sort_index().groupby(level=0).first()


def weekly(df):
    # the shares on each week's first day, each bin linear in time between its points (NaN outside them)
    s = shares(df)
    weeks = pd.date_range(week_of([s.index.min()])[0] + pd.Timedelta(days=7), s.index.max(), freq="7D")
    t = s.index.astype("int64")
    out = {}
    for b in s.columns:
        ok = s[b].notna().to_numpy()
        x, y = t[ok], s[b].to_numpy()[ok]
        out[int(b)] = np.where((weeks.astype("int64") >= x.min()) & (weeks.astype("int64") <= x.max()), np.interp(weeks.astype("int64"), x, y), np.nan)
    return pd.DataFrame(out, index=weeks).sort_index(axis=1)


def at(row, ilvl):
    # share at or above any item level, log-linear between bins
    r = row.dropna()
    r = r[r > 0]
    return float(np.exp(np.interp(ilvl, r.index.to_numpy(float), np.log(r.to_numpy())))) if len(r) > 1 and ilvl <= r.index.max() else np.nan


CPD = ROOT / "research" / "income" / "data_fetcher" / "wayback_cpd.jsonl"
ACTIVE_EDGES = [1640, 1660, 1680, 1700, 1720, 1740]


def active(df, date, days=21):
    # share of the characters lostark.bible has seen that are in its combat power sample (recently active), per
    # 20-ilvl bracket from each edge (the last open): archived character pages of the `days` before `date` (the
    # middle page per class, both combat power types) against the last stats page by then, summed over the classes in both
    lo, hi = (date - pd.Timedelta(days=days)).strftime("%Y%m%d"), date.strftime("%Y%m%d")
    pages = {}
    for line in open(CPD, encoding="utf8"):
        e = json.loads(line)
        if not e.get("cpd") or not lo <= e["timestamp"][:8] < hi:
            continue
        for cls, dist in e["cpd"].items():
            c = {}
            for k, v in dist.items():
                b = k.split("-")[1]
                if b.isdigit():
                    c[int(b)] = c.get(int(b), 0) + v["count"]
            pages.setdefault(cls, []).append((e["timestamp"], c))
    s = df[(df.source == "bible stats") & (df.metric == "at_least") & df.item.str.startswith("class/") & (df.time < date)]
    s = s[s.time == s.time.max()]
    cp, st = np.zeros(len(ACTIVE_EDGES)), np.zeros(len(ACTIVE_EDGES))
    for cls, ps in pages.items():
        g = s[s.item == "class/" + cls].set_index("ilvl").value
        if len(g) == 0:
            continue
        c = sorted(ps)[len(ps) // 2][1]
        cp += [sum(v for b, v in c.items() if b >= e) for e in ACTIVE_EDGES]
        st += [g.get(e, 0) for e in ACTIVE_EDGES]
    cp, st = cp - np.append(cp[1:], 0), st - np.append(st[1:], 0)
    return dict(zip(ACTIVE_EDGES, cp / st))


def crossings(df):
    # percent of characters completing each step in the week starting on each date: the change of the share at or
    # above the step's item level to the next week (can be negative from noise or new characters looked up)
    w = weekly(df)
    rows = []
    for week, nxt in zip(w.index[:-1], w.index[1:]):
        for i, (name, ilvl, _) in enumerate(timeline.path(week)):
            rows.append((week, i, name, ilvl, at(w.loc[week], ilvl), at(w.loc[nxt], ilvl) - at(w.loc[week], ilvl)))
    return pd.DataFrame(rows, columns=["week", "step", "name", "ilvl", "share", "crossed"])
