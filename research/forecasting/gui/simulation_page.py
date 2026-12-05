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
st.caption("One-character rosters, each with its own gear, buying what each commitment needs beyond what they own, at "
           "observed prices. A player commits when the q-th percentile of the commitment's gold cost fits its tradable gold; T4 "
           "pieces move to Serca as thorns allow. Models b, a and 0 replay model c's commitments: b picks players regardless of "
           "stock, a uses the step's mean stock, 0 assumes nothing owned.")

with st.sidebar:
    st.subheader("New run")
    cfg = {k: v for k, v in model.DEFAULTS.items()}
    cfg["agents"] = st.number_input("Players per region", 1000, 1_000_000, 100_000, 10_000)
    mix = st.text_input("q mix (q:share, …)", ", ".join(f"{q}:{s}" for q, s in cfg["q_mix"]))
    cfg["q_mix"] = [[float(x) for x in part.split(":")] for part in mix.split(",") if part.strip()]
    inc = st.text_input("Income multiplier mix (m:share, …)", ", ".join(f"{m}:{s}" for m, s in cfg["income_mix"]))
    cfg["income_mix"] = [[float(x) for x in part.split(":")] for part in inc.split(",") if part.strip()]
    sizes = {"step": "The rest of the path step", "piece": "One level on one piece", "q": "Share q of a step",
             "inverse": "Share 1 − q of a step", "uniform": "Uniform share of a step (per player)"}
    cfg["commit"] = st.selectbox("Commitment size", list(sizes), format_func=sizes.get,
                                 help="The next upgrades the gear lacks within its current path step, as a share of the step's "
                                      "upgrades (one level on one piece each): 0 one piece, 1 the whole step. Fixed per player.")
    rule = st.radio("Starting stock and gold", ["Time since the last commitment", "Guesses"], horizontal=True,
                    help="Time since the last commitment: a uniform share of the weeks the commit rule takes from nothing, at the income of "
                         "the week before Serca. Guesses: stones a uniform share of pity, gold uniform up to a number of weeks.")
    cfg["start_rule"] = "age" if rule.startswith("Time") else "uniform"
    if cfg["start_rule"] == "age":
        cfg["age_cap"] = st.number_input("At most (weeks)", 1.0, 520.0, float(cfg["age_cap"]), 4.0)
        cfg["zero_labels"] = st.multiselect("Left at 0", ["Shards", "Fusion", "Serca Fusion", "Red", "Blue", "Leaps"], cfg["zero_labels"])
    else:
        cfg["start_gold_weeks"] = st.number_input("Starting gold up to (weeks of income)", 0.0, 100.0, float(cfg["start_gold_weeks"]), 1.0)
    with st.expander("Parked characters and arrivals"):
        if st.checkbox("Parked by lostark.bible's active share", True):
            cfg["active_scale"] = st.number_input("Active scale below 1730 (parked = 1 - scale × active share)", 0.0, 1.0, cfg["active_scale"], 0.05)
            cfg["active_top"] = st.number_input("Active scale from 1730", 0.0, 1.0, cfg["active_top"], 0.05)
        else:
            cfg["active_scale"] = cfg["active_top"] = None
            cfg["park_1640"] = st.number_input("Parked at the start, at 1640", 0.0, 1.0, cfg["park_1640"], 0.05)
            cfg["park_1730"] = st.number_input("Parked at the start, at 1730+", 0.0, 1.0, cfg["park_1730"], 0.05)
        cfg["dropout"] = st.number_input("Drop-out a week", 0.0, 1.0, cfg["dropout"], 0.005, format="%.3f")
        cfg["arrivals"] = st.number_input("Arrivals a week (share of the start)", 0.0, 1.0, cfg["arrivals"], 0.001, format="%.3f")
        if not st.checkbox("Arrivals spread from 1680 like the start (else all at 1640)", True):
            cfg["arrive_from"] = None
    cfg["top_gold"] = st.number_input("Tradable gold income × from 1730 (roster gold)", 1.0, 20.0, float(cfg["top_gold"]), 0.5)
    with st.expander("Sampling"):
        cfg["pool"] = st.number_input("Outcomes per step and week", 64, 16384, cfg["pool"], 256)
        cfg["check"] = st.number_input("Outcomes in the commit check", 16, 16384, cfg["check"], 64)
        cfg["seed"] = st.number_input("Seed", 0, 10**6, cfg["seed"])
    rebuild = st.checkbox("Rebuild inputs from the dataset", not sim_inputs.OUT.exists())
    if st.button("Run", type="primary", width="stretch"):
        with st.spinner("Simulating…"):
            st.session_state["sim_run"] = model.run(cfg, dataset() if rebuild else None)

listing = runs.listing(model.NAME)
if not listing.empty:  # runs from before the gear-level rework have no ilvl.csv
    listing = listing[[(model.RUNS / model.NAME / i / "ilvl.csv").exists() for i in listing.id]]
if listing.empty:
    st.info("No runs yet: set one up in the sidebar and press Run.")
    st.stop()
def parked(r):
    k = getattr(r, "active_scale", None)
    return f"active × {k}" if k is not None and k == k else f"parked {r.park_1640}/{r.park_1730}"


labels = {r.id: f"{r.commit} · q {json.dumps(r.q_mix)} · income {json.dumps(r.income_mix)} · {parked(r)} · {r.start_rule} start · "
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
    sim = model.simulated(r["ilvl"])
    sim = sim[sim.region == region]
    m = model.fit(r["ilvl"], obs)
    c = r["ilvl"][(r["ilvl"].model == "c") & (r["ilvl"].region == region)]
    top, low = c[c.ilvl >= 1730], c[c.ilvl < 1730]
    st.caption(f"Error (both regions averaged, every week and bin from 1650 to 1790): RMS {(m.d ** 2).mean() ** 0.5:.4f}, "
               f"mean {m.d.mean():+.4f}. Active characters committing in a week: {top.committing.sum() / top.active.sum():.2f} "
               f"at 1730+, {low.committing.sum() / low.active.sum():.2f} below (the site's analytics: 0.26 of all tracked "
               "character-weeks past 1730, 0.44 of those that hone at all).")
    bins = st.multiselect("At or above", sorted(obs.ilvl.unique()), default=[1660, 1680, 1700, 1720, 1730, 1750, 1760, 1770])
    fig = go.Figure()
    for b, color in zip(bins, px.colors.qualitative.Plotly * 3):
        s, o = sim[sim.ilvl == b], obs[obs.ilvl == b]
        fig.add_scatter(x=s.week, y=s.share, name=f"{b}+ (sim)", line=dict(color=color))
        fig.add_scatter(x=o.week, y=o.share, name=f"{b}+ (lostark.bible)", line=dict(color=color, dash="dot"))
    fig.update_layout(yaxis_title="share of 1640+ characters at or above", height=450, margin=dict(t=20))
    st.plotly_chart(fig, width="stretch")

with tab_com:
    c = r["steps"][(r["steps"].region == region) & (r["steps"].model == "c") & (r["steps"].step < len(names))]
    p = c.pivot_table(index="step", columns="week", values="commits").rename(index=names)
    fig = px.imshow(p, aspect="auto", color_continuous_scale="Blues", labels=dict(color="commits per character"))
    fig.update_layout(height=450, margin=dict(t=20))
    st.plotly_chart(fig, width="stretch")
