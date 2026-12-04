# Any series of the market dataset, by source / region / metric, with what each source covers
import numpy as np
import pandas as pd
import plotly.express as px
import streamlit as st
from common import add_events, dataset, marker_picker

from forecasting.data import MANDATORY_ALL, daily, spikes

df = dataset()
st.header("Data")

with st.sidebar:
    source = st.selectbox("Source", sorted(df["source"].unique()), index=sorted(df["source"].unique()).index("loa-buddy daily"))
    sub = df[df["source"] == source]
    region = st.radio("Region", sorted(sub["region"].unique()), horizontal=True)
    sub = sub[sub["region"] == region]
    metric = st.selectbox("Metric", sorted(sub["metric"].unique()))
    sub = sub[sub["metric"] == metric]
    items = sorted(sub["item"].unique())
    picked = st.multiselect("Items", items, default=[i for i in MANDATORY_ALL[:4] if i in items] or items[:1])
    log = st.checkbox("Log scale", value=True)
    show_spikes = st.checkbox("Mark one-day spikes", value=True)
    kinds = marker_picker()

if not picked:
    st.info("Pick at least one item.")
    st.stop()

wide = pd.DataFrame({i: daily(df, source, region, i, metric) for i in picked})
fig = px.line(wide, log_y=log, labels={"index": "day", "value": metric, "variable": ""})
if show_spikes:
    for i in picked:
        s = wide[i].dropna()
        sp = spikes(np.log(s[s > 0]), 0.4, 0.3)
        hit = s[sp.reindex(s.index, fill_value=False)]
        if len(hit):
            fig.add_scatter(x=hit.index, y=hit.values, mode="markers", marker=dict(symbol="x", size=9, color="red"), name=f"{i} spikes")
add_events(fig, kinds, wide.index.min(), wide.index.max())
fig.update_layout(height=600, hovermode="x unified")
st.plotly_chart(fig, width="stretch")
st.caption("One value a day (the day's mean). Spikes: a move over 40% (log) that reverses by over 30% the next day.")

with st.expander("Coverage of every source"):
    cov = df.groupby(["source", "region", "metric"], observed=True).agg(rows=("value", "size"), items=("item", "nunique"), start=("time", "min"), end=("time", "max"))
    st.dataframe(cov, width="stretch")
