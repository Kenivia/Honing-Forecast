# Model 1 (baseline): fit runs, then inspect a run's level, forecasts, backtest and parameters
import numpy as np
import pandas as pd
import plotly.graph_objects as go
import streamlit as st
from common import add_events, dataset, marker_picker

from forecasting import runs
from forecasting.data import DATASET, MANDATORY_ALL
from forecasting.models import baseline as model

df = dataset()
st.header("Model 1: baseline")
st.caption("log price = hidden level + weekday effect + noise. The level moves as a random walk; the weekday effect repeats every week. "
           "Fitted by Metropolis–Hastings (PyMC) on the days up to the cutoff; after it the parameters stay fixed and the level keeps updating from new prices.")

with st.sidebar:
    st.subheader("New fit")
    cfg = dict(model.DEFAULTS)
    sources = sorted(df["source"].unique())
    cfg["source"] = st.selectbox("Source", sources, index=sources.index(cfg["source"]))
    sub = df[df["source"] == cfg["source"]]
    cfg["region"] = st.radio("Region", sorted(sub["region"].unique()), horizontal=True)
    sub = sub[sub["region"] == cfg["region"]]
    metrics = sorted(sub["metric"].unique())
    cfg["metric"] = st.selectbox("Metric", metrics, index=metrics.index(cfg["metric"]) if cfg["metric"] in metrics else 0)
    items = sorted(sub[sub["metric"] == cfg["metric"]]["item"].unique())
    items = [i for i in MANDATORY_ALL if i in items] + [i for i in items if i not in MANDATORY_ALL]
    cfg["item"] = st.selectbox("Item", items)
    times = sub[(sub["item"] == cfg["item"]) & (sub["metric"] == cfg["metric"])]["time"]
    lo, hi = times.min().date(), times.max().date()
    cfg["start"] = str(st.date_input("Start", lo, lo, hi))
    cfg["cutoff"] = str(st.date_input("Training cutoff", max(lo, hi - pd.Timedelta(days=90)), lo, hi))
    with st.expander("Spike filter"):
        cfg["spike_jump"] = st.number_input("Jump (log)", 0.05, 3.0, cfg["spike_jump"], 0.05)
        cfg["spike_back"] = st.number_input("Reversal next day (log)", 0.05, 3.0, cfg["spike_back"], 0.05)
    with st.expander("Priors (half-normal / zero-sum normal scales, log units)"):
        cfg["prior_level"] = st.number_input("Level step σ", 0.001, 2.0, cfg["prior_level"], 0.01, format="%.3f")
        cfg["prior_obs"] = st.number_input("Noise σ", 0.001, 2.0, cfg["prior_obs"], 0.01, format="%.3f")
        cfg["prior_season"] = st.number_input("Weekday effect σ", 0.001, 1.0, cfg["prior_season"], 0.01, format="%.3f")
    with st.expander("Sampler"):
        cfg["draws"] = st.number_input("Draws per chain", 200, 50000, cfg["draws"], 500)
        cfg["tune"] = st.number_input("Tuning steps per chain", 200, 50000, cfg["tune"], 500)
        cfg["chains"] = st.number_input("Chains", 1, 8, cfg["chains"])
        cfg["seed"] = st.number_input("Seed", 0, 10**6, cfg["seed"])
    rid = runs.run_id(cfg)
    if (runs.RUNS / model.NAME / rid).exists():
        st.caption(f"Already fitted as {rid}.")
    if st.button("Fit", type="primary", width="stretch"):
        with st.spinner("Sampling…"):
            draws, summary, meta = model.fit(df, cfg)
        st.session_state["baseline_run"] = runs.save(model.NAME, cfg, draws, summary, meta)

listing = runs.listing(model.NAME)
if listing.empty:
    st.info("No runs yet: set up a fit in the sidebar and press Fit.")
    st.stop()

with st.expander("All runs", expanded=False):
    st.dataframe(listing, width="stretch", hide_index=True)
labels = {r.id: f"{r.item} · {r.region} · {r.source}/{r.metric} · {r.start} → cutoff {r.cutoff} · {r.id}" for r in listing.itertuples()}
ids = list(labels)
default = st.session_state.get("baseline_run", rid if rid in labels else ids[-1])
sel = st.selectbox("Run", ids, index=ids.index(default) if default in ids else 0, format_func=labels.get)
cfg_r, meta, draws, summary = runs.load(model.NAME, sel)


@st.cache_data(max_entries=8)
def filtered(rid, mtime):
    c, _, d, _ = runs.load(model.NAME, rid)
    s = model.series(dataset(), c)
    return s, model.states(d, s)


s, stt = filtered(sel, DATASET.stat().st_mtime)
cut = pd.Timestamp(cfg_r["cutoff"])
first = int((s.index <= cut).sum())
gold = np.exp

tab_level, tab_fc, tab_bt, tab_par = st.tabs(["Price and level", "Forecast", "Backtest", "Parameters"])

with tab_level:
    kinds = marker_picker()
    lv = model.level(stt)
    fig = go.Figure()
    fig.add_scatter(x=lv.index, y=gold(lv["hi"]), line=dict(width=0), showlegend=False, hoverinfo="skip")
    fig.add_scatter(x=lv.index, y=gold(lv["lo"]), fill="tonexty", line=dict(width=0), fillcolor="rgba(99,110,250,0.2)", name="level 90%")
    fig.add_scatter(x=lv.index, y=gold(lv["mean"]), line=dict(color="rgb(99,110,250)"), name="level")
    fig.add_scatter(x=s.index, y=gold(s["y"]), mode="markers", marker=dict(size=4, color="black"), name="daily price")
    sp = s[s["spike"]]
    if len(sp):
        fig.add_scatter(x=sp.index, y=gold(sp["raw"]), mode="markers", marker=dict(symbol="x", size=9, color="red"), name="spike (left out)")
    fig.add_vline(x=cut, line=dict(color="orange", dash="dash"))
    add_events(fig, kinds, s.index.min(), s.index.max())
    fig.update_layout(height=550, yaxis_type="log", hovermode="x unified", yaxis_title="gold")
    st.plotly_chart(fig, width="stretch")
    st.caption("The level is the filtered estimate (from prices up to each day), mixed over posterior draws. Orange: training cutoff.")

with tab_fc:
    c1, c2 = st.columns([3, 1])
    origin = c1.slider("Forecast from", s.index[0].date(), s.index[-1].date(), s.index[-1].date(), format="YYYY-MM-DD")
    horizon = c2.number_input("Days ahead", 1, 120, 28)
    t = int(s.index.get_loc(pd.Timestamp(origin)))
    fc = model.forecast(stt, t, horizon)
    past = s.iloc[max(0, t - 3 * horizon): t + horizon + 1]
    fig = go.Figure()
    fig.add_scatter(x=fc.index, y=gold(fc["q95"]), line=dict(width=0), showlegend=False, hoverinfo="skip")
    fig.add_scatter(x=fc.index, y=gold(fc["q05"]), fill="tonexty", line=dict(width=0), fillcolor="rgba(239,85,59,0.15)", name="90%")
    fig.add_scatter(x=fc.index, y=gold(fc["q75"]), line=dict(width=0), showlegend=False, hoverinfo="skip")
    fig.add_scatter(x=fc.index, y=gold(fc["q25"]), fill="tonexty", line=dict(width=0), fillcolor="rgba(239,85,59,0.3)", name="50%")
    fig.add_scatter(x=fc.index, y=gold(fc["q50"]), line=dict(color="rgb(239,85,59)"), name="median")
    fig.add_scatter(x=past.index, y=gold(past["y"]), mode="lines+markers", marker=dict(size=4), line=dict(color="black", width=1), name="daily price")
    fig.add_vline(x=pd.Timestamp(origin), line=dict(color="gray", dash="dot"))
    fig.update_layout(height=500, yaxis_type="log", hovermode="x unified", yaxis_title="gold")
    st.plotly_chart(fig, width="stretch")
    st.caption("Uses prices up to the chosen day only. Before the cutoff the parameters have seen the outcome (in sample).")

with tab_bt:
    c1, c2 = st.columns([3, 1])
    which = c1.radio("Forecast origins", ["After the cutoff (out of sample)", "Training period (in sample)"], horizontal=True)
    bh = c2.number_input("Horizons up to (days)", 1, 120, 28, key="bt_h")
    if which.startswith("After"):
        ev = model.evaluate(stt, first, bh)
    else:
        ev = model.evaluate({**stt, "y": np.where(np.arange(len(stt["y"])) < first, stt["y"], np.nan)}, 0, bh)
    if ev.empty:
        st.info("No forecast with an observed outcome in this window.")
    else:
        ev["rmse vs naive"] = ev["rmse %"] / ev["naive rmse %"]
        fig = go.Figure()
        fig.add_scatter(x=ev.index, y=ev["rmse %"], name="model")
        fig.add_scatter(x=ev.index, y=ev["naive rmse %"], name="naive (last price)")
        fig.update_layout(height=350, xaxis_title="days ahead", yaxis_title="RMSE of log price, %")
        c1, c2 = st.columns(2)
        c1.plotly_chart(fig, width="stretch")
        fig = go.Figure()
        fig.add_scatter(x=ev.index, y=ev["cover 50%"], name="50% interval")
        fig.add_scatter(x=ev.index, y=ev["cover 90%"], name="90% interval")
        for y in (0.5, 0.9):
            fig.add_hline(y=y, line=dict(color="gray", dash="dot"))
        fig.update_layout(height=350, xaxis_title="days ahead", yaxis_title="share of outcomes inside", yaxis_range=[0, 1])
        c2.plotly_chart(fig, width="stretch")
        st.dataframe(ev.round(3), width="stretch")
        st.caption("Naive: the last observed price. Coverage below the dotted line means the bands are too narrow. "
                   "Log score: mean log predictive density, higher is better.")

with tab_par:
    c1, c2 = st.columns(2)
    c1.metric("Underlying price, typical daily move", f"{100 * draws['sigma_level'].mean():.1f}%")
    c2.metric("Day-to-day noise around it", f"{100 * draws['sigma_obs'].mean():.1f}%")
    wd = draws[[f"weekday_{i}" for i in range(7)]] * 100
    fig = go.Figure(go.Bar(x=model.WEEKDAYS, y=wd.mean(), error_y=dict(type="data", symmetric=False,
                                                                     array=wd.quantile(0.95) - wd.mean(), arrayminus=wd.mean() - wd.quantile(0.05))))
    fig.update_layout(height=300, yaxis_title="% above the week's level", title="Weekday effect (90% interval)")
    st.plotly_chart(fig, width="stretch")
    st.dataframe(summary, width="stretch")
    st.caption(f"Fitted in {meta['seconds']} s on {meta['train_days']} days ({meta['spikes']} spikes left out). "
               "r_hat near 1.00 and ess_bulk in the hundreds or more mean the chains agree.")
    p = st.selectbox("Trace", model.PARAMS)
    fig = go.Figure([go.Scatter(x=g["draw"], y=g[p], name=f"chain {c}", line=dict(width=1)) for c, g in draws.groupby("chain")])
    fig.update_layout(height=300, xaxis_title="draw")
    st.plotly_chart(fig, width="stretch")
