# Tables behind the plots: honing seen on lostark.bible, windows between exports with their holdings change, the income
# model (research/forecasting/income.py) for each, and the expected cost of the honing inside them (spend.py).
import numpy as np
import pandas as pd

from spend import BAND_ORDER, FAMILIES, band, family, gain_use, piece_of, prices, tier_of

PLACEHOLDER = 999_999_999  # cap / typed placeholder, not an amount
MIN_DAYS, MAX_DAYS = 2, 28
def gains(gear):
    # one row per slot whose normal or advanced honing rose between a character's lookups (most recent loadout of each);
    # a different item at a lower level (T4 to Serca) restarts the slot, a higher one (vambrace stages) is honing
    g = gear[(gear.reason == "gear") & gear.honing.notna()]
    best = g.sort_values("updated").groupby(["char", "upload"]).loadout.last()
    g = g.join(best.rename("best"), on=["char", "upload"])
    g = g[g.loadout == g.best].sort_values("received")
    rows = []
    for ch, x in g.groupby("char"):
        top = {}
        for slot, item, h, a, t, il, ro in zip(x.slot, x.id, x.honing, x.adv.fillna(0), x.updated, x.ilvl, x.roster):
            if slot in top:
                i0, h0, a0 = top[slot]
                if h > h0 or (item == i0 and a > a0):
                    rows.append(dict(roster=ro, char=ch, time=t, slot=slot, tier=tier_of(item, slot), piece=piece_of(slot),
                                     h0=h0, h1=max(h, h0), a0=a0 if item == i0 else a, a1=a, ilvl=il))
            if slot not in top or h > top[slot][1] or item != top[slot][0] or a > top[slot][2]:
                top[slot] = (item, h, a)
    out = pd.DataFrame(rows)
    return out.reset_index(drop=True)


def honing_events(gear):
    # per character, (time, text) of each lookup that showed honing (research/forecasting/holdings.py)
    g = gains(gear)
    return {ch: [(t, ", ".join(f"{s} {a:.0f}->{b:.0f}" for s, a, b in zip(y.slot, y.h0, y.h1))) for t, y in x.groupby("time")]
            for ch, x in g.groupby("char")}


def lookups(gear):
    g = gear[gear.reason == "gear"].drop_duplicates(["char", "upload"])
    return g[["roster", "char", "received", "updated", "ilvl"]].sort_values("received")


def model(d):
    # weekly units by (week, ilvl bin, band, scope, family), and their gold value, from the income model
    from forecasting import income

    t0, t1 = d["snaps"].time.min(), d["snaps"].time.max()
    weeks = pd.date_range(week_of(t0), week_of(t1), freq="7D")
    t = income.table(weeks, list(range(1640, 1810, 10)))
    t = t[t.label != "Gems"]
    p = prices()
    t = t.assign(family=t.label.map(family), gold=t.units * t.label.map(p).fillna(0).where(t.label != "Gold", 1))
    return t.groupby(["week", "ilvl", "band", "scope", "family"])[["units", "gold"]].sum()


def week_of(t):
    t = pd.Timestamp(t).normalize()
    return t - pd.Timedelta(days=(t.dayofweek - 2) % 7)


def bin_of(il):
    return min(1800, max(1640, int(il // 10 * 10)))


def char_income(m, t, il, bands=("character",)):
    # gold value a week by family, one character's own income in the given bands
    x = m.loc[(min(week_of(t), m.index.levels[0].max()), bin_of(il))]
    x = x[x.index.get_level_values("band").isin(bands) & (x.index.get_level_values("scope") == "character")]
    return x.groupby("family").gold.sum().reindex(FAMILIES, fill_value=0)


def holdings(d, bands=("bound", "special")):
    # gold value by (hash, char, family) of each character's own bands in exports; placeholder amounts -> NaN
    p = prices()
    m = d["mats"][d["mats"].band.isin(bands) & d["mats"].char.notna()]
    m = m.assign(family=m.label.map(family), v=m.amount * m.label.map(p).fillna(0).where(m.label != "Gold", 1))
    m = m.assign(bad=m.amount >= PLACEHOLDER)
    k = ["hash", "char", "family"]
    v = m.groupby(k).v.sum().unstack(fill_value=0).reindex(columns=FAMILIES, fill_value=0)
    bad = m.groupby(k).bad.any().unstack(fill_value=False).reindex(columns=FAMILIES, fill_value=False)
    return v.mask(bad)


def windows(d, m, g):
    # consecutive own exports of a character, MIN_DAYS to MAX_DAYS apart: change in its bound holdings and model income
    # a week by family (gold value), whether lookups cover it (one before its start, one after its end), honing in it
    s = d["snaps"][(d["snaps"].kind == "After export") & ~d["snaps"].ignored & d["snaps"].by.notna()]
    s = s.sort_values("time").drop_duplicates(["by", "time"])
    h = holdings(d)
    lk = lookups(d["gear"])
    use = gain_use(g)
    use = use.assign(family=use.label.map(family)).pivot_table(index="row", columns="family", values="gold", aggfunc="sum")
    rows = []
    for c, x in s.groupby("by"):
        mine = lk[lk.char == c]
        for a, b in zip(x.itertuples(), x.iloc[1:].itertuples()):
            days = (b.time - a.time).total_seconds() / 86400
            if not MIN_DAYS <= days <= MAX_DAYS or (a.hash, c) not in h.index or (b.hash, c) not in h.index or mine.empty:
                continue
            il = mine.ilvl.iloc[(mine.received - b.time).abs().argmin()]
            inside = g[(g.char == c) & (g.time > a.time) & (g.time <= b.time)]
            spent = use.reindex(inside.index).sum().reindex(FAMILIES, fill_value=0)
            wk = days / 7
            r = dict(roster=a.roster, char=c, t0=a.time, t1=b.time, weeks=wk, ilvl=il, band=band(il),
                     covered=bool((mine.received <= a.time).any() and (mine.received >= b.time).any()),
                     honed=len(inside) > 0, levels=(inside.h1 - inside.h0).sum() + (inside.a1 - inside.a0).sum() / 10)
            dh = (h.loc[(b.hash, c)] - h.loc[(a.hash, c)]) / wk
            inc = char_income(m, a.time + (b.time - a.time) / 2, il)
            r.update({f"seen {f}": dh[f] for f in FAMILIES})
            r.update({f"model {f}": inc[f] for f in FAMILIES})
            r.update({f"cost {f}": spent[f] / wk for f in FAMILIES})
            rows.append(r)
    w = pd.DataFrame(rows)
    for k in ("seen", "model", "cost"):
        w[f"{k} Total"] = w[[f"{k} {f}" for f in FAMILIES]].sum(axis=1, min_count=len(FAMILIES))
    return w


def roster_windows(d, m, g):
    # consecutive exports of a roster: change in its tradable gold and tradable + roster-bound materials a week, against
    # its characters' model income in those bands (the roster's once, at its highest character)
    s = d["snaps"][(d["snaps"].kind == "After export") & ~d["snaps"].ignored].sort_values("time").drop_duplicates(["roster", "time"])
    p = prices()
    x = d["mats"][d["mats"].band.isin(["tradable", "roster"]) & d["mats"].hash.isin(s.hash) & (d["mats"].amount < PLACEHOLDER)]
    x = x.assign(v=x.amount * x.label.map(p).fillna(0).where(x.label != "Gold", 1), gold=x.label == "Gold")
    v = x.pivot_table(index="hash", columns="gold", values="v", aggfunc="sum").reindex(columns=[True, False])
    has_gold = x[x.gold].hash.unique()
    il = lookups(d["gear"]).groupby("char").ilvl.last()
    chars = d["gear"].groupby("roster").char.unique()
    rows = []
    for ro, y in s.groupby("roster"):
        ils = [il[c] for c in chars.get(ro, []) if il.get(c, 0) >= 1640]
        if not ils:
            continue
        for a, b in zip(y.itertuples(), y.iloc[1:].itertuples()):
            days = (b.time - a.time).total_seconds() / 86400
            if not MIN_DAYS <= days <= MAX_DAYS or a.hash not in has_gold or b.hash not in has_gold:
                continue
            mid = a.time + (b.time - a.time) / 2
            wk = min(week_of(mid), m.index.levels[0].max())
            inc = sum(char_income(m, mid, i, ("tradable", "roster")) for i in ils)
            top = m.loc[(wk, bin_of(max(ils)))]
            top = top[top.index.get_level_values("band").isin(["tradable", "roster"]) & (top.index.get_level_values("scope") == "roster")]
            inc = inc + top.groupby("family").gold.sum().reindex(FAMILIES, fill_value=0)
            dv = (v.loc[b.hash] - v.loc[a.hash]).fillna(0) / (days / 7)
            honed = ((g.roster == ro) & (g.time > a.time) & (g.time <= b.time)).any()
            rows.append(dict(roster=ro, t0=a.time, t1=b.time, weeks=days / 7, band=band(max(ils)), honed=honed,
                             seen_gold=dv[True], model_gold=inc["Gold"], seen_mats=dv[False], model_mats=inc.drop("Gold").sum()))
    return pd.DataFrame(rows)


def hf_rates(d, g):
    # first and last lookup of each character at least 5 days apart: the rows spend.rates takes
    lk = lookups(d["gear"])
    f = lk.groupby("char").agg(roster=("roster", "first"), a=("received", "first"), b=("received", "last"), ilvl=("ilvl", "first"))
    f = f[(f.b - f.a) >= pd.Timedelta(days=5)]
    f = f.assign(weeks=(f.b - f.a).dt.total_seconds() / 604800)
    return f, g[g.char.isin(f.index)]
