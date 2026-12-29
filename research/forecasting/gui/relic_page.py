# Relic book prices (KR): fit, forecast under a scenario, backtest inside the training window
import numpy as np
import pandas as pd
import plotly.graph_objects as go
import streamlit as st

from forecasting import runs
from forecasting.models import relic as model

COLORS = ["#257de0", "#f47230", "#00b894", "#f2a600"]
MEANING = {
    "spread": "How fast a DPS book gets cheaper as its richest buyers finish", "spread_sup": "The same for the four books of supports",
    "base": "Books a week per kind at launch (log)", "raid": "Books each raid release adds (log: 0.26 is +30%)",
    "shock": "Weekly movement of prices the model doesn't explain (log)", "noise": "The same for books dropped (log)"}

st.header("Relic books (KR)")
st.caption("Each week's books go to the rosters that pay most for 1% damage. A roster stops buying a book at 20, so the price is what the next "
           "roster in line pays: it follows the book's gain, how many use it and how many have finished it. Prices also rise with the raid "
           "gold a roster earns, by half as much (assumed), and with the share of it left after cutting astrogems, event shops and the vambrace.")
if not model.OPEN:
    st.info(f"Test data is locked: nothing after {model.LOCK.date()} is read (`OPEN` in `models/relic.py`).")

cfg = dict(model.DEFAULTS)
cfg["cutoff"] = st.select_slider("Training cutoff", model.cutoffs(), model.cutoffs()[-1], help="The model sees prices and trades up to this day and forecasts from there.")

with st.sidebar:
    st.subheader("Fit")
    cfg["pouch"] = st.number_input("Choice pouches a roster a month", 0.0, 10.0, cfg["pouch"], 0.1, help="Untradable, from Act 3. Each is opened for "
                                   "the dearest book its player uses, so it moves on once another book is dearer.")
    cfg["netherworld"] = st.number_input("Random bound books, × Paradise's odds", 0.0, 5.0, cfg["netherworld"], 0.25, help="From Paradise's Netherworld, since "
                                         "2025-11-12: about 5 a roster a week with 3 rare keys a character, leaving after the first strike. Spread evenly over all "
                                         "43 kinds and never traded, so not part of the supply.")
    with st.expander("Sampler"):
        cfg["draws"] = st.number_input("Draws per chain", 200, 5000, cfg["draws"], 100)
        cfg["tune"] = st.number_input("Tuning steps per chain", 200, 5000, cfg["tune"], 100)
        cfg["chains"] = st.number_input("Chains", 1, 8, cfg["chains"])
        cfg["seed"] = st.number_input("Seed", 0, 10**6, cfg["seed"])
    st.subheader("Scenario after the cutoff")
    sc = {"raid": st.slider("Books added by later raids, × fitted (log)", 0.0, 3.0, 1.0, 0.1, help="Also stands for how hard the raid is and how many can "
                            "enter it: more Hard and Nightmare clears drop more books."),
          "gold": st.slider("Raid gold of later raids, ×", 0.5, 2.0, 1.0, 0.05),
          "link": st.slider("How strongly prices follow raid gold", 0.0, 1.0, model.LINK, 0.1, help="0: not at all, 1: fully. The data can't tell, so it is "
                            "assumed; the fit takes 0.5."),
          "vambrace": st.slider("Gold spent on the vambrace, × the West's", 0.0, 4.0, 1.0, 0.25),
          "grid": st.slider("Gold spent on cutting astrogems, × 36k a character a week", 0.0, 2.0, 1.0, 0.1),
          "pouch": st.slider("Choice pouches a month", 0.0, 4.0, cfg["pouch"], 0.1),
          "netherworld": st.slider("Random bound books, × Paradise's odds", 0.0, 5.0, cfg["netherworld"], 0.25)}

if not (model.stored(cfg) / "forecast.npz").exists():
    st.info("No fit with these settings at this cutoff yet.")
    if st.button("Fit, about 30 s", type="primary"):
        with st.spinner("Sampling…"):
            model.run(cfg)
        st.rerun()
    st.stop()


@st.cache_data(max_entries=32)
def forecast(rid, scenario):
    c, _, d, _ = runs.load(model.NAME, rid)
    return model.view(d, c, dict(scenario))


_, meta, draws, summary = runs.load(model.NAME, runs.run_id(cfg))
plain = {**model.SCENARIO, "pouch": cfg["pouch"], "netherworld": cfg["netherworld"]}
view = dict(np.load(model.stored(cfg) / "forecast.npz")) if sc == plain else forecast(runs.run_id(cfg), tuple(sc.items()))
weeks, h0, ref = pd.DatetimeIndex(view["weeks"]), int(view["h0"]), int(view["ref"])
q, qs, ratio, q_sold, q_wanted, need, owned = (view[k] for k in ("price", "supply", "ratio", "sold", "wanted", "need", "owned"))
price, drops, pouches = st.cache_data(model.load)()
gold, cut, ahead = np.exp(price), weeks[h0], weeks[h0:]


def band(fig, x, q, name, rgb="37,125,224", wide=True):
    # 90% (if wide) and 50% bands with the median
    for lo, hi, a, label in ((0, 4, 0.12, "90%"), (1, 3, 0.25, "50%"))[not wide:]:
        fig.add_scatter(x=x, y=q[hi], line=dict(width=0), showlegend=False, hoverinfo="skip")
        fig.add_scatter(x=x, y=q[lo], fill="tonexty", line=dict(width=0), fillcolor=f"rgba({rgb},{a})", name=label, showlegend=rgb == "37,125,224", hoverinfo="skip")
    fig.add_scatter(x=x, y=q[2], line=dict(color=f"rgb({rgb})", width=2), name=name)


def finish(fig, title, height=450, log=True):
    fig.add_vline(x=cut, line=dict(color="gray", dash="dot"))
    for date, names in model.calendar().groupby("date").name:
        if weeks[0] < date <= weeks[-1]:
            fig.add_vline(x=date, line=dict(color="lightgray", width=1))
            fig.add_annotation(x=date, y=0, yref="paper", text=" + ".join(n.split(",")[0] for n in names), textangle=-90, xanchor="right", yanchor="bottom", showarrow=False, font=dict(size=10))
    fig.update_layout(height=height, hovermode="x unified", yaxis_title=title, margin=dict(t=20))
    if log:
        fig.update_yaxes(type="log", dtick="D2", tickformat="~s")
    st.plotly_chart(fig, width="stretch")


tab_price, tab_ratio, tab_both, tab_supply, tab_gold, tab_back, tab_par, tab_in = st.tabs(["Price", "Against grudge", "Supply and demand", "Books sold", "Gold", "Backtest", "Parameters", "Inputs"])

with tab_price:
    book = st.selectbox("Book", model.NAMES)
    j = model.NAMES.index(book)
    fig = go.Figure()
    band(fig, ahead, q[:, :, j], "forecast")
    fig.add_scatter(x=gold.index, y=gold[book], line=dict(color="black", width=1.5), name="price")
    fig.update_yaxes(range=np.log10([gold[book].min() / 4, gold[book].max() * 3]))  # the same at every cutoff
    finish(fig, "gold a book")
    st.caption("Weekly median of the day's lowest price. Dotted: the cutoff. The model knows the dates and gold of later raids and the dates "
               "of events; how many books they bring is drawn from what was seen before the cutoff, times the scenario.")
    st.dataframe(pd.DataFrame({"price at the cutoff": gold.iloc[h0 - 1], f"forecast for {weeks[-1].date()}": q[2, -1], "90% from": q[0, -1], "90% to": q[4, -1]}, index=model.NAMES)
                 .round(-2).astype(int), width="stretch")

with tab_ratio:
    picks = st.multiselect("Books", [b for b in model.NAMES if b != "Grudge"], ["Adrenaline", "Keen Blunt Weapon", "Raid Captain", "Cursed Doll"], max_selections=4)
    fig = go.Figure()
    for b, col in zip(picks, COLORS):
        fig.add_scatter(x=gold.index, y=gold[b] / gold["Grudge"], line=dict(color=col, width=2), name=b)
        fig.add_scatter(x=ahead, y=ratio[:, model.NAMES.index(b)], line=dict(color=col, width=2, dash="dash"), name=b + ", forecast")
    finish(fig, "price ÷ grudge's", log=False)
    st.caption("What the model is built to predict: which books gain on others as rosters finish them.")

with tab_both:
    which = st.selectbox("Books", [f"All {len(model.NAMES)} books"] + model.NAMES)
    every = which.startswith("All")
    j = len(model.NAMES) if every else model.NAMES.index(which)
    day = weeks[ref].date()
    fig = go.Figure()
    band(fig, weeks, q_wanted[:, :, j], "wanted (demand)", "244,114,48", wide=False)
    band(fig, weeks, q_sold[:, :, j], "sold (supply)", wide=False)
    finish(fig, f"gold, at {day}'s prices" if every else "books since launch", log=False)
    st.caption(f"Sold: all books traded since launch. Wanted: how many players would have bought in all if that week's price were {day}'s. It can't be "
               f"observed, so it is worked back from prices, and the lines meet on {day}. Wanted above sold means a price above {day}'s, and the "
               "other way round. Bands: 50%." + (" All books are added up at their price that week, so dear books count more." if every else ""))
    unit = lambda v: f"{v / 1e9:,.0f}bn" if every else f"{v / 1e6:.1f}M" if v >= 1e6 else f"{v / 1e3:,.0f}k"
    a, b, c = st.columns(3)
    a.metric("Sold by the cutoff", unit(q_sold[2, h0 - 1, j]))
    b.metric("Needed for every user to finish", unit(need[j]), help=f"With {model.ROSTERS:,.0f} rosters, a guess.")
    c.metric("Wanted / sold, end of forecast", f"{unit(q_wanted[2, -1, j])} / {unit(q_sold[2, -1, j])}", help=f"Wanted, 90%: {unit(q_wanted[0, -1, j])} to {unit(q_wanted[4, -1, j])}")

with tab_supply:
    fig = go.Figure()
    band(fig, ahead, qs, "forecast")
    fig.add_scatter(x=price.index, y=drops + pouches, line=dict(color="black", width=1.5), name="sold")
    fig.add_scatter(x=price.index, y=drops, line=dict(color=COLORS[2], width=1.5), name="of which drops")
    finish(fig, "books a week, of a kind with drop rate 1")
    st.caption("Trades on the market. Books a player reads without selling are not in them. The gap between the lines is random pouches from events: "
               "they add the same number of every kind, while drops follow the drop rates, so the two can be told apart.")

with tab_gold:
    gold_all = model.income(weeks, h0, sc["gold"])[0]
    events = np.append(pouches[:h0], np.zeros(len(weeks) - h0))
    left = np.exp(model.level(weeks, h0, events, {**sc, "link": 1}))
    pays = np.exp(model.level(weeks, h0, events, sc))
    fig = go.Figure()
    for name, v, col in (("raid gold", gold_all, "black"), ("after astrogems, event shops and the vambrace", left, COLORS[2]),
                         ("what prices follow", pays * left[h0 - 1] / pays[h0 - 1], COLORS[0])):
        fig.add_scatter(x=weeks, y=v / 1000, line=dict(color=col, width=2), name=name)
    finish(fig, "thousand gold a roster a week", log=False)
    st.caption(f"A roster of {len(model.GAPS)}: a main at the front and alts {', '.join(map(str, model.GAPS[1:]))} item levels behind, who follow it slowly. "
               "Each clears its best 3 raids. Prices follow the blue line 1:1: it moves with the share left, but only partly with raid gold. Only its shape "
               "matters, so it is drawn to meet the green line at the cutoff. Honing and all else come out of the gold too, at a share that is taken to stay the same.")

with tab_back:
    left = int((price.index >= cut).sum())
    if left == 0:
        st.info("This cutoff uses the whole training window. Move it back to see the forecast against prices.")
    else:
        s = model.score(price, view)
        fig = go.Figure()
        for name, col, dash in (("ratio rmse", COLORS[0], None), ("same-ratio rmse", COLORS[0], "dot"), ("level error", COLORS[1], None), ("same-price level error", COLORS[1], "dot")):
            fig.add_scatter(x=s.week, y=s[name], line=dict(color=col, width=2, dash=dash), name=name)
        fig.update_layout(height=380, xaxis_title="weeks after the cutoff", yaxis_title="error in log price", hovermode="x unified")
        st.plotly_chart(fig, width="stretch")
        st.caption("Ratio: each book against the mean of all; level: that mean. Solid is the model, dotted is keeping the last price. Events that "
                   "start after the cutoff are taken to be as big as Thaemine Extreme.")
        st.dataframe(s.round(3), width="stretch", hide_index=True)

with tab_par:
    rows = [{"parameter": MEANING[k], "median": draws[k].median(), "5%": draws[k].quantile(0.05), "95%": draws[k].quantile(0.95)} for k in MEANING if k in draws]
    st.dataframe(pd.DataFrame(rows).map(lambda v: f"{v:,.0f}" if not isinstance(v, str) and abs(v) >= 100 else v if isinstance(v, str) else f"{v:.2f}"),
                 width="stretch", hide_index=True)
    st.caption(f"{meta['weeks']} weeks, {meta['seconds']} s, {meta['divergences']} divergences, highest r_hat {summary['r_hat'].astype(float).max():.2f}.")

with tab_in:
    first = model.dearest(price.iloc[h0 - 1].to_numpy()) * model.usage()
    t = model.BOOKS.assign(usage=100 * model.usage(), first=100 * first, now=owned[h0 - 1], end=owned[-1])
    st.dataframe(t.rename(columns={"gain": "% damage per 5 books", "drop": "drop rate", "usage": "% of characters using it (West, Dec 2026)",
                                   "first": "% for whom it is the dearest, at the cutoff", "now": "bound books per user not done, cutoff", "end": "bound books per user not done, end"})
                 .drop(columns="kr_id").round(2), width="stretch", hide_index=True)
    st.dataframe(model.calendar().rename(columns={"level": "item level of the front"}), width="stretch", hide_index=True)
    st.dataframe(model.raids().rename(columns=lambda d: f"gold from {d.date()}").reset_index(), width="stretch", hide_index=True)
