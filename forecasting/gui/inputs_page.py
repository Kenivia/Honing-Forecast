# The structural model's inputs: progression (lostark.bible), expected materials per honing step (plan_costs), income
import pandas as pd
import plotly.express as px
import streamlit as st
from common import add_events, dataset, marker_picker

from forecasting import costs, data, hell, income, population

df = dataset()
st.header("Inputs")
kinds = marker_picker()
tab_pop, tab_cost, tab_inc = st.tabs(["Progression", "Step costs", "Income"])


@st.cache_data
def _crossings(mtime):
    return population.weekly(df), population.crossings(df)


with tab_pop:
    w, c = _crossings(data.DATASET.stat().st_mtime)
    st.subheader("Share of characters at or above each item level")
    picked = st.multiselect("Item levels", list(w.columns), default=[b for b in [1640, 1680, 1700, 1720, 1730, 1750, 1770, 1780] if b in w.columns])
    fig = px.line(w[picked], log_y=True, labels={"index": "week", "value": "% of characters", "variable": "ilvl"})
    add_events(fig, kinds, w.index.min(), w.index.max())
    st.plotly_chart(fig, width="stretch")
    st.subheader("Completing each step a week")
    piv = c.pivot_table(index="week", columns="name", values="crossed")
    piv = piv[[n for n in c.sort_values("ilvl").name.unique() if n in piv]]
    fig = px.line(piv, labels={"value": "% of characters a week", "variable": "step"})
    add_events(fig, kinds, piv.index.min(), piv.index.max())
    st.plotly_chart(fig, width="stretch")
    st.caption("lostark.bible, NA + CE together, one curve for both regions; the change of the share at or above each step's "
               "item level to the next week. Pages exist from 2026-03-31; the June–October gap is the estimate above 1720 and a "
               "straight line below it.")

with tab_cost:
    path = costs.OUT / "step_costs.parquet"
    if st.button("Rebuild (prices to plans and hell picks, ~30 s)") or not path.exists() or not hell.PATH.exists():
        with st.spinner("plan_costs and hell_picks per week and region"):
            costs.build(df)
            hell.build(df)
            income.HELL.clear()
    steps = pd.read_parquet(path)
    region = st.radio("Region", sorted(steps.region.unique()), horizontal=True)
    label = st.selectbox("Material", sorted(steps.label.unique()), index=sorted(steps.label.unique()).index("Red"))
    s = steps[(steps.region == region) & (steps.label == label)]
    piv = s.pivot_table(index="week", columns="name", values="use")
    piv = piv[[n for n in s.sort_values("ilvl").name.unique() if n in piv]]
    fig = px.line(piv, log_y=True, labels={"value": f"{label} per step", "variable": "step"})
    add_events(fig, kinds, piv.index.min(), piv.index.max())
    st.plotly_chart(fig, width="stretch")
    st.caption("Expected use per character completing the step (armour counted five times), nothing owned, normal plans by the "
               "`simple` rule at that week's prices, advanced full on grace; advanced 1–20 cut on 2025-12-17, T4 gold +25% before "
               "2026-02-04, grace orbs doubled from 2026-09-16 (timeline.py).")
    with st.expander("This week's steps"):
        last = steps[(steps.region == region) & (steps.week == steps.week.max())]
        st.dataframe(last.pivot_table(index=["step", "name", "ilvl"], columns="label", values="use").round(0), width="stretch")

with tab_inc:
    with st.sidebar:
        st.subheader("Income parameters")
        p = {k: st.number_input(k, value=float(v), step=0.01 if v < 1 else 1.0) for k, v in income.PARAMS.items()}
        p["raids"] = int(p["raids"])
    ilvl = st.select_slider("Item level", [1640, 1660, 1680, 1700, 1710, 1720, 1730, 1740, 1750, 1770, 1780], value=1720)
    label = st.selectbox("Material ", ["Red", "Blue", "Leaps", "Shards", "Fusion", "Gold", "Serca Red", "Serca Blue", "Serca Leaps",
                                       "Lava's Breath", "Glacier's Breath"])
    inc_region = st.radio("Region ", ["euc", "nae"], horizontal=True, help="Only hell picks depend on the region (prices).")
    weeks = pd.date_range("2025-07-09", pd.Timestamp.today(), freq="7D")
    t = income.table(weeks, [ilvl], p, inc_region)
    t = t[t.label == label].assign(kind=lambda d: d.source + " (" + d.band + ")" + d.scope.map({"roster": ", per roster", "character": ""}))
    piv = t.pivot_table(index="week", columns="kind", values="units", aggfunc="sum").reindex(weeks)
    fig = px.area(piv, labels={"index": "week", "value": f"{label} a week", "variable": ""})
    add_events(fig, kinds, weeks.min(), weeks.max())
    st.plotly_chart(fig, width="stretch")
    st.caption("One character at this item level, today's amounts rolled back by the content dates and patch notes (income.py); "
               "bands character-bound / roster-bound / tradable; \"per roster\" sources (field boss, event shops) are once a roster, "
               "shown in full; hell is 3 rare keys a week, each the best pick at the week's prices with special honing first "
               "(hell.py); the bots are not in yet.")
