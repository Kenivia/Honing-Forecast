# Expected materials of honing seen as level changes, from the `simple` rule's mean cost of each upgrade
# (research/forecasting/costs.py level_costs, built on first use). Shared with scripts/lobby_stats.
import os
import sys

import pandas as pd

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "research"))
TABLE = os.path.join(ROOT, "research", "forecasting", "inputs", "level_costs.csv")
FAMILIES = ["Red", "Blue", "Leaps", "Shards", "Fusion", "Gold", "Other"]


def family(label):
    # one name for both tiers' materials; juice, books, scrolls and special leaps are Other
    f = label.removeprefix("Serca ")
    return f if f in FAMILIES else "Other"


def tier_of(item, slot):
    # Serca armour and weapons are 13462xxxx; every vambrace is Serca
    return 1 if slot in ("bracer", 34) or int(item) // 10000 == 13462 else 0


def piece_of(slot):
    return {"weapon": "weapon", 0: "weapon", "bracer": "vambrace", 34: "vambrace"}.get(slot, "armor")


def costs():
    if not os.path.exists(TABLE):
        from forecasting import costs as fc
        from forecasting.data import load

        fc.level_costs(load())
    t = pd.read_csv(TABLE)
    return {k: list(zip(x.label, x.use, x.gold)) for k, x in t.groupby(["tier", "piece", "advanced", "level"])}


def prices():
    # gold per unit of each label (NAE, the cost table's week); unlisted labels 0
    t = pd.read_csv(TABLE)
    t = t[t.use > 0]
    return (t.gold / t.use).groupby(t.label).first()


def gain_use(gains):
    # gains: rows of tier, piece, h0, h1, a0, a1 (normal and advanced levels before and after) -> long table of
    # (row index, label, use, gold); advanced costs a block's mean spread evenly over its 10 levels
    c = costs()
    rows = []
    for i, r in zip(gains.index, gains.itertuples()):
        parts = [((r.tier, r.piece, False, lv), 1.0) for lv in range(int(r.h0) + 1, int(r.h1) + 1)]
        parts += [((0, r.piece, True, lv // 10), 0.1) for lv in range(int(r.a0), int(r.a1))] if r.tier == 0 else []
        for key, w in parts:
            rows += [(i, lab, u * w, g * w) for lab, u, g in c.get(key, [])]
    return pd.DataFrame(rows, columns=["row", "label", "use", "gold"])


SERIES = ["#257de0", "#f47230", "#00b894", "#f2a600", "#ee7fac", "#008a17", "#6a4ce2", "#ec4647"]
FAMILY_COLOR = dict(zip(FAMILIES, SERIES))
BANDS = [1640, 1700, 1730, 1750, 1770]


def band(il):
    for lo, hi in zip(BANDS, BANDS[1:] + [None]):
        if il >= lo and (hi is None or il < hi):
            return f"{lo}+" if hi is None else f"{lo}-{hi - 1}"
    return None


BAND_ORDER = [band(b) for b in BANDS]


def rates(chars, gains):
    # chars: one row per character (index the gains' `char` key) with weeks watched and starting ilvl; gains: their
    # level rises -> per item level band: characters, share that honed, levels a week, gold value spent a week by family
    use = gain_use(gains)
    use = use.assign(char=gains.char.reindex(use.row).values, family=use.label.map(family))
    per = use.pivot_table(index="char", columns="family", values="gold", aggfunc="sum").reindex(chars.index).fillna(0)
    lv = ((gains.h1 - gains.h0) + (gains.a1 - gains.a0) / 10).groupby(gains.char).sum().reindex(chars.index).fillna(0)
    c = chars.assign(band=chars.ilvl.map(band), levels=lv, honed=lv > 0).dropna(subset=["band"])
    out = c.groupby("band").agg(characters=("weeks", "size"), weeks=("weeks", "median"), honed=("honed", "mean"))
    out["levels a week"] = (c.levels.groupby(c.band).sum() / c.weeks.groupby(c.band).sum())
    for f in FAMILIES:
        if f in per:
            out[f] = per[f].reindex(c.index).groupby(c.band).sum() / c.weeks.groupby(c.band).sum()
    return out.reindex([b for b in BAND_ORDER if b in out.index])


def rate_fig(r, title):
    # gold value spent per character-week by item level band, stacked by material
    import plotly.express as px

    long = r[[f for f in FAMILIES if f in r]].reset_index().melt(id_vars="band", var_name="material", value_name="gold")
    fig = px.bar(long, x="band", y="gold", color="material", color_discrete_map=FAMILY_COLOR, title=title,
                 labels=dict(band="item level", gold="gold value a character-week"), category_orders=dict(band=BAND_ORDER))
    fig.update_traces(marker_line_color="white", marker_line_width=2)
    for b, row in r.iterrows():
        fig.add_annotation(x=b, y=row[[f for f in FAMILIES if f in r]].sum(), yshift=10, showarrow=False,
                           text=f"{row.honed:.0%} honed, n={row.characters:.0f}")
    return fig
