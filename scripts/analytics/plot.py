# The analytics' plots (plotly), each answering one question about income or spending; app.py shows them.
# Every value is a gold value at NAE prices (spend.py), so the materials of both tiers add up.
import pandas as pd
import plotly.express as px

import derive
import spend
from spend import BAND_ORDER, FAMILIES, FAMILY_COLOR, SERIES

BAND_COLOR = dict(zip(BAND_ORDER, SERIES))
LAYOUT = dict(template="plotly_white", height=460, legend_title_text="")
SUBSET = ["Red", "Blue", "Leaps", "Shards", "Fusion", "Gold", "Total"]


def tables(d):
    g = derive.gains(d["gear"])
    m = derive.model(d)
    return dict(d=d, gains=g, windows=derive.windows(d, m, g), rosters=derive.roster_windows(d, m, g),
                rates=spend.rates(*derive.hf_rates(d, g)), model=m)


def diagonal(fig, lo, hi):
    fig.add_shape(type="line", x0=lo, y0=lo, x1=hi, y1=hi, line=dict(color="#8a8984", dash="dot", width=1.5))
    return fig


def income_check(t):
    # holdings change in windows with no honing, as a multiple of the model's income
    w = t["windows"]
    w = w[w.covered & ~w.honed]
    long = pd.concat([w.assign(material=f, ratio=w[f"seen {f}"] / w[f"model {f}"]) for f in SUBSET])
    long = long.dropna(subset=["ratio"])
    fig = px.box(long, x="material", y="ratio", color="band", color_discrete_map=BAND_COLOR, points="all",
                 category_orders=dict(band=BAND_ORDER, material=SUBSET), hover_data=["t0", "t1", "weeks"],
                 labels=dict(ratio="seen / model", material=""),
                 title=f"Bound income: weekly change in a character's bound holdings over the model, {len(w)} windows with no honing")
    fig.add_hline(y=1, line=dict(color="#8a8984", dash="dot"))
    fig.update_layout(**LAYOUT, boxmode="group").update_yaxes(range=[-2, 5])
    table = long.groupby(["material", "band"], observed=True).ratio.agg(windows="size", median="median").round(2)
    return [(fig, table.unstack("band").reset_index())]


def roster_check(t):
    # tradable gold and materials over a roster's export windows, against the model for its characters
    r = t["rosters"].assign(honing=lambda x: x.honed.map({True: "honing seen", False: "none seen"}))
    out = []
    for k, name in (("gold", "Tradable gold"), ("mats", "Tradable and roster-bound materials")):
        fig = px.scatter(r, x=f"model_{k}", y=f"seen_{k}", color="honing", color_discrete_sequence=SERIES,
                         hover_data=["band", "t0", "t1", "weeks"], title=f"{name}: roster's weekly change against model income",
                         labels={f"model_{k}": "model income a week", f"seen_{k}": "seen change a week"})
        hi = r[f"model_{k}"].max()
        diagonal(fig, 0, hi).update_traces(marker=dict(size=9, line=dict(color="white", width=2)))
        lo, top = r[f"seen_{k}"].quantile([0.02, 0.98])
        out.append((fig.update_layout(**LAYOUT).update_yaxes(range=[min(lo, -hi * 0.2), max(top, hi * 1.2)]), None))
    table = r.groupby(["band", "honing"]).apply(lambda x: pd.Series(dict(
        windows=len(x), gold_ratio=(x.seen_gold / x.model_gold).median(), mats_ratio=(x.seen_mats / x.model_mats).median())),
        include_groups=False).round(2)
    out.append((None, table.reset_index()))
    return out


def honing_rate(t):
    r = t["rates"]
    fig = spend.rate_fig(r, "HF users: expected cost of honing seen on lostark.bible, per character-week (simple rule)")
    return [(fig.update_layout(**LAYOUT), r.round(2).reset_index())]


def spend_check(t):
    # honing windows: what holdings imply was spent (model income minus the change) against the honing's expected cost
    w = t["windows"]
    w = w[w.covered & w.honed]
    w = w.assign(ratio=(w["model Total"] - w["seen Total"]) / w["cost Total"], cost=w["cost Total"]).dropna(subset=["ratio"])
    fig = px.scatter(w, x="cost", y="ratio", color="band", color_discrete_map=BAND_COLOR, log_x=True,
                     category_orders=dict(band=BAND_ORDER), hover_data=["t0", "t1", "weeks", "levels"],
                     labels=dict(cost="expected cost of the honing a week (gold value)", ratio="implied / expected"),
                     title=f"Bound spending: model income minus holdings change, over the honing's expected cost ({len(w)} windows)")
    fig.add_hline(y=1, line=dict(color="#8a8984", dash="dot"))
    fig.update_traces(marker=dict(size=9, line=dict(color="white", width=2)))
    fig.update_layout(**LAYOUT).update_yaxes(range=[-1.5, 3])
    table = pd.DataFrame({f: (w[f"model {f}"] - w[f"seen {f}"]) / w[f"cost {f}"].where(w[f"cost {f}"] > 0)
                          for f in SUBSET}).groupby(w.band).median().round(2)
    return [(fig, table.reset_index().rename(columns=dict(band="implied / expected, median")))]


def holdings_weeks(t):
    # each character's bound holdings at its latest own export, in weeks of its model income
    d, m = t["d"], t["model"]
    s = d["snaps"][(d["snaps"].kind == "After export") & ~d["snaps"].ignored & d["snaps"].by.notna()].sort_values("time")
    s = s.groupby("by").tail(1)
    h = derive.holdings(d)
    lk = derive.lookups(d["gear"]).groupby("char").ilvl.last()
    rows = []
    for x in s.itertuples():
        if (x.hash, x.by) not in h.index or x.by not in lk:
            continue
        inc = derive.char_income(m, x.time, lk[x.by])
        held = h.loc[(x.hash, x.by)]
        for f in SUBSET[:-1] + ["Total"]:
            v, i = (held.sum(), inc.sum()) if f == "Total" else (held[f], inc[f])
            if i > 0:
                rows.append(dict(char=x.by, band=spend.band(lk[x.by]), material=f, weeks=max(v / i, 0.01)))
    r = pd.DataFrame(rows).dropna()
    fig = px.box(r, x="material", y="weeks", color="band", color_discrete_map=BAND_COLOR, log_y=True,
                 category_orders=dict(band=BAND_ORDER, material=SUBSET), labels=dict(weeks="weeks of model income", material=""),
                 title=f"Bound holdings at each character's latest export, in weeks of its model income ({r.char.nunique()} characters)")
    fig.update_layout(**LAYOUT, boxmode="group")
    return [(fig, r.groupby(["material", "band"]).weeks.median().round(1).unstack("band").reset_index())]


def uploads(t):
    s = t["d"]["snaps"].drop_duplicates("upload")
    day = s.assign(day=pd.to_datetime(s.received, unit="ms").dt.floor("D")).groupby(["day", "region"]).size().rename("uploads")
    fig = px.bar(day.reset_index(), x="day", y="uploads", color="region", color_discrete_sequence=SERIES, title="Uploads per day")
    return [(fig.update_traces(marker_line_color="white", marker_line_width=2).update_layout(**{**LAYOUT, "height": 320}), None)]


def raids(t):
    logs = t["d"]["raids"][t["d"]["raids"].reason == "logs"]
    weekly = logs.groupby("week").agg(clears=("boss", "size"), characters=("char", "nunique")).reset_index()
    weekly = weekly[weekly.week >= weekly.week.max() - pd.Timedelta(weeks=12)]
    fig = px.line(weekly.melt(id_vars="week"), x="week", y="value", color="variable", markers=True, color_discrete_sequence=SERIES,
                  title="Logged clears per week (last 12)", labels=dict(value="count", variable=""))
    return [(fig.update_layout(**{**LAYOUT, "height": 320}), None)]


INCOME = dict(income_check=income_check, roster_check=roster_check, holdings_weeks=holdings_weeks)
SPENDING = dict(honing_rate=honing_rate, spend_check=spend_check)
DATA = dict(uploads=uploads, raids=raids)
