# Market viewer: loa-buddy's daily average prices or lostark.bible item level spread (the local copy of D1 hf-market, pnpm market-dataset), with game release markers. Run: pnpm market
import re
from pathlib import Path

import pandas as pd
import plotly.express as px
import streamlit as st
from dataset import MARKET, SRC, parse_estimate, parse_population, parse_prices

HERE = Path(__file__).parent
ROOT = HERE.parents[1]
SOURCES = {"prices": [MARKET], "population": [MARKET], "estimate": [MARKET, SRC / "uwuowo2.jsonl", SRC / "wayback_cpd.jsonl"]}
CACHE = HERE / ".cache"
DEFAULT_MATS = ["destiny-guardian-stone", "destiny-destruction-stone", "destiny-leapstone", "abidos-fusion-material"]
DEFAULT_THRESHOLDS = [1640, 1680, 1700, 1720, 1740, 1760, 1780]
DASHES = ["solid", "dot", "dash", "longdash", "dashdot", "longdashdot"]
KIND_STYLE = {"raid": ("gray", "solid"), "event": ("gray", "dash"), "mode": ("gray", "dot"), "honing": ("teal", "solid"),
              "income": ("orange", "solid"), "catchup": ("orange", "dot"), "shop": ("orange", "dash"), "market": ("red", "solid")}


@st.cache_data
def site_colors():
    # Site graph colour per slug: MarketDataFetcher slug -> MATERIAL_TABLE colour -> theme.css
    front = ROOT / "frontend"
    fetcher = (front / "Utils" / "MarketDataFetcher.ts").read_text(encoding="utf-8")
    block = fetcher[fetcher.index("ITEM_SLUG_TO_LABEL: Record") :]
    slug_label = re.findall(r'"([a-z0-9-]+)":\s*\[?"([^"]+)"', block[: block.index("};")])
    consts = (front / "Utils" / "Constants.ts").read_text(encoding="utf-8")
    table = consts[consts.index("const MATERIAL_TABLE") :]
    label_color = {k.strip(): c for k, c in re.findall(r'"?([^"\n:]+?)"?:\s*\[\s*\[[\d, ]*\],\s*"(\w+)"', table[: table.index("\n};")])}
    hexes = dict(re.findall(r"--series-(\w+):\s*(#\w+)", (front / "theme.css").read_text(encoding="utf-8")))
    return {slug: hexes[label_color[label]] for slug, label in slug_label}


@st.cache_data
def load(name, mtime):
    path = CACHE / f"{name}.parquet"
    if path.exists() and path.stat().st_mtime > mtime:
        return pd.read_parquet(path)
    df = {"prices": parse_prices, "population": parse_population, "estimate": parse_estimate}[name]()
    CACHE.mkdir(exist_ok=True)
    df.to_parquet(path)
    return df


def broken(wide):
    # Lines break over gaps > 7 days
    gaps = wide.index.to_series().diff() > pd.Timedelta(days=7)
    breaks = pd.DataFrame(index=wide.index[gaps] - pd.Timedelta(days=1), columns=wide.columns)
    return pd.concat([wide, breaks]).sort_index().astype(float)


def add_events(fig, events, kinds, start, end):
    shown = events[events["kind"].isin(kinds) & (events["date"].dt.date >= start) & (events["date"].dt.date <= end)]
    for date, group in shown.groupby("date"):
        for r in group.itertuples():
            color, dash = KIND_STYLE[r.kind]
            fig.add_shape(type="line", x0=date, x1=date, y0=0, y1=1, yref="paper", line=dict(color=color, width=1, dash=dash))
        text = " · ".join(f"<span style='color:{KIND_STYLE[r.kind][0]}'>{r.name}</span>" for r in group.itertuples())
        fig.add_annotation(x=date, y=1, yref="paper", text=text, textangle=-90, xanchor="right", yanchor="top", showarrow=False, font=dict(size=11))


def mtime(name):
    return max(p.stat().st_mtime for p in SOURCES[name])


st.set_page_config(page_title="Market prices", layout="wide")
view = st.radio("Show", ["Prices", "Population"], horizontal=True, label_visibility="collapsed")
events = pd.read_csv(HERE / "events.csv", parse_dates=["date"])

with st.sidebar:
    if view == "Prices":
        df = load("prices", mtime("prices"))
        region = st.radio("Region", sorted(df["region"].unique()), horizontal=True)
        df = df[df["region"] == region]
        items = sorted(df["item"].unique())
        mats = st.multiselect("Materials", items, default=[m for m in DEFAULT_MATS if m in items])
    else:
        df = load("population", mtime("population"))
        unit = st.radio("Count", ["characters", "rosters"], horizontal=True)
        df = df[df["unit"] == unit]
        brackets = sorted(x for x in df["ilvl"].unique() if x > 0)
        thresholds = st.multiselect("Item level at or above", brackets, default=[x for x in DEFAULT_THRESHOLDS if x in brackets])
    lo, hi = df["time"].min().date(), df["time"].max().date()
    start, end = st.slider("Timeframe", lo, hi, (lo, hi), format="YYYY-MM-DD", key=f"range_{view}")
    log = st.checkbox("Log scale")
    kinds = st.multiselect("Markers", list(KIND_STYLE), default=["raid", "event", "honing"])

df = df[(df["time"].dt.date >= start) & (df["time"].dt.date <= end)]
if view == "Prices":
    sel = df[df["item"].isin(mats)]
    if sel.empty:
        st.info("Pick at least one material.")
        st.stop()
    fig = px.line(sel, x="time", y="price", color="item", category_orders={"item": mats}, log_y=log, render_mode="webgl")
    # Selected materials sharing a site colour get distinct dashes, in selection order
    colors, used = site_colors(), {}
    for trace in fig.data:
        if trace.name in colors:
            color = colors[trace.name]
            used[color] = used.get(color, -1) + 1
            trace.line.update(color=color, dash=DASHES[used[color] % len(DASHES)])
    caption = "Daily average prices."
else:
    if df.empty or not thresholds:
        st.info("Pick at least one item level.")
        st.stop()
    thresholds = sorted(thresholds)
    palette = dict(zip(thresholds, px.colors.sample_colorscale("Viridis", [i / max(len(thresholds) - 1, 1) for i in range(len(thresholds))])))
    wide = broken(df[df["ilvl"].isin(thresholds)].pivot(index="time", columns="ilvl", values="share"))
    fig = px.line(wide.rename(columns=lambda x: f"{x}+"), markers=True, log_y=log, color_discrete_sequence=list(palette.values()), labels={"index": "time", "value": f"% of {unit}", "variable": ""})
    caption = f"Share of {unit} lostark.bible has seen (NA + CE) at or above each item level; it only knows characters someone looked up."
    if unit == "characters":
        est = load("estimate", mtime("estimate"))
        est = est[est["ilvl"].isin(thresholds) & (est["time"].dt.date >= start) & (est["time"].dt.date <= end)]
        for (x, kind), g in est.groupby(["ilvl", "kind"]):
            style = dict(mode="lines", line=dict(color=palette[x], dash="dash")) if kind == "estimate" else dict(mode="markers", marker=dict(color=palette[x], symbol="circle-open", size=10))
            fig.add_scatter(x=g["time"], y=g["share"], name=f"{x}+ {kind}", legendgroup=kind, **style)
        caption += " Dashed: estimate through the gap from lostark.bible's daily bard combat power sample; hollow: check from archived pages of nearly every class (scripts/market/app.py, parse_estimate)."
add_events(fig, events, kinds, start, end)
fig.update_layout(height=650, hovermode="x unified", legend_title=None)
st.plotly_chart(fig, width="stretch")
st.caption(caption + " Markers (scripts/market/events.csv): grey solid raid, dashed event, dotted mode; teal honing change; orange income change, dotted catch-up event, dashed event shop; red market change.")
