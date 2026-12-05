# Player simulation: run it, then compare what the four models buy, and the simulated progression with lostark.bible's
import json

import pandas as pd
import plotly.express as px
import plotly.graph_objects as go
import streamlit as st
from common import dataset

from forecasting import runs, sim_inputs
from forecasting.models import simulation as model

st.header("Player simulation")
st.caption("One-character rosters buying what each committed path step needs beyond what they own, at observed prices. "
           "A player commits to its next step when the q-th percentile of the step's gold cost fits its tradable gold. "
           "Models b, a and 0 replay model c's commit counts: b picks players regardless of stock, a uses the step's mean stock, "
           "0 assumes nothing owned.")

with st.sidebar:
    st.subheader("New run")
    cfg = {k: v for k, v in model.DEFAULTS.items()}
    cfg["agents"] = st.number_input("Players per region", 1000, 1_000_000, 100_000, 10_000)
    mix = st.text_input("q mix (q:share, …)", ", ".join(f"{q}:{s}" for q, s in cfg["q_mix"]))
    cfg["q_mix"] = [[float(x) for x in part.split(":")] for part in mix.split(",") if part.strip()]
    inc = st.text_input("Income multiplier mix (m:share, …)", ", ".join(f"{m}:{s}" for m, s in cfg["income_mix"]))
    cfg["income_mix"] = [[float(x) for x in part.split(":")] for part in inc.split(",") if part.strip()]
    cfg["start_gold_weeks"] = st.number_input("Starting gold up to (weeks of income)", 0.0, 100.0, float(cfg["start_gold_weeks"]), 1.0)
    with st.expander("Parked characters and arrivals"):
        cfg["park_1640"] = st.number_input("Parked at the start, at 1640", 0.0, 1.0, cfg["park_1640"], 0.05)
        cfg["park_1730"] = st.number_input("Parked at the start, at 1730+", 0.0, 1.0, cfg["park_1730"], 0.05)
        cfg["dropout"] = st.number_input("Drop-out a week", 0.0, 1.0, cfg["dropout"], 0.005, format="%.3f")
        cfg["arrivals"] = st.number_input("Arrivals at 1640 a week (share of the start)", 0.0, 1.0, cfg["arrivals"], 0.001, format="%.3f")
    with st.expander("Sampling"):
        cfg["pool"] = st.number_input("Outcomes per step and week", 64, 16384, cfg["pool"], 256)
        cfg["check"] = st.number_input("Outcomes in the commit check", 16, 16384, cfg["check"], 64)
        cfg["seed"] = st.number_input("Seed", 0, 10**6, cfg["seed"])
    rebuild = st.checkbox("Rebuild inputs from the dataset", not sim_inputs.OUT.exists())
    if st.button("Run", type="primary", width="stretch"):
        with st.spinner("Simulating…"):
            st.session_state["sim_run"] = model.run(cfg, dataset() if rebuild else None)

listing = runs.listing(model.NAME)
if listing.empty:
    st.info("No runs yet: set one up in the sidebar and press Run.")
    st.stop()
labels = {r.id: f"q {json.dumps(r.q_mix)} · income {json.dumps(r.income_mix)} · parked {r.park_1640}/{r.park_1730} · "
                f"drop-out {r.dropout} · arrivals {r.arrivals} · {r.agents:,} players · seed {r.seed} · {r.id}"
          for r in listing.itertuples()}
ids = list(labels)
default = st.session_state.get("sim_run", ids[-1])
sel = st.selectbox("Run", ids, index=ids.index(default) if default in ids else 0, format_func=labels.get)
r = model.load(sel)
region = st.radio("Region", r["config"]["regions"], horizontal=True)
names = {i: s["name"] for i, s in enumerate(json.loads(sim_inputs.OUT.read_text())["steps"])}

tab_buy, tab_tot, tab_prog, tab_com = st.tabs(["Purchases", "Totals", "Progression", "Commits"])

with tab_buy:
    b = r["bought"][r["bought"].region == region]
    order = b.groupby("label").units.sum().sort_values(ascending=False).index.tolist()
    label = st.selectbox("Material", ["Gold spent"] + order)
    d = r["spent"].rename(columns={"gold": "units"}) if label == "Gold spent" else b[b.label == label]
    d = d[d.region == region] if "region" in d else d
    fig = go.Figure()
    for m, name in model.MODELS.items():
        s = d[d.model == m]
        fig.add_scatter(x=s.week, y=s.units, name=name, mode="lines+markers")
    fig.update_layout(yaxis_title="units a week per character", height=450, margin=dict(t=20))
    st.plotly_chart(fig, width="stretch")

with tab_tot:
    t = r["bought"][r["bought"].region == region].groupby(["model", "label"]).units.sum().unstack("label")
    t["Gold spent"] = r["spent"][r["spent"].region == region].groupby("model").gold.sum()
    t = t[["Gold spent"] + [c for c in order if c in t]]
    st.caption("Over the window, per character. Second table: each model against model c.")
    st.dataframe(t.rename(index=model.MODELS).round(0), width="stretch")
    st.dataframe((t / t.loc["c"]).rename(index=model.MODELS).round(2), width="stretch")

with tab_prog:
    obs = model.observed(dataset())
    sim = model.simulated(r["steps"])
    sim = sim[sim.region == region]
    steps = st.multiselect("Steps", list(names), default=[1, 3, 5, 6, 7], format_func=lambda i: f"{i}: {names[i]}")
    fig = go.Figure()
    for i, color in zip(steps, px.colors.qualitative.Plotly * 3):
        s, o = sim[sim.step == i], obs[obs.step == i]
        fig.add_scatter(x=s.week, y=s.share, name=f"{names[i]} (sim)", line=dict(color=color))
        fig.add_scatter(x=o.week, y=o.share, name=f"{names[i]} (lostark.bible)", line=dict(color=color, dash="dot"))
    fig.update_layout(yaxis_title="share of 1640+ characters past the step", height=450, margin=dict(t=20))
    st.plotly_chart(fig, width="stretch")

with tab_com:
    c = r["steps"][(r["steps"].region == region) & (r["steps"].model == "c") & (r["steps"].step < len(names))]
    p = c.pivot_table(index="step", columns="week", values="commits").rename(index=names)
    fig = px.imshow(p, aspect="auto", color_continuous_scale="Blues", labels=dict(color="commits per character"))
    fig.update_layout(height=450, margin=dict(t=20))
    st.plotly_chart(fig, width="stretch")
