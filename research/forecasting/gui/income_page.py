# One income source at a time: each material's weekly units, character-bound shaded, then roster-bound (dotted) and
# tradable (solid) stacked on top
import pandas as pd
import plotly.graph_objects as go
import streamlit as st
from common import add_events, dataset, income_params, marker_picker

from forecasting import income
from forecasting.costs import week_of

# fixed per material across sources; Serca a darker shade of its T4 material
COLORS = {"Red": "#e53935", "Serca Red": "#8e1b1b", "Blue": "#1e88e5", "Serca Blue": "#0d3f8a", "Leaps": "#43a047",
          "Serca Leaps": "#1b5e20", "Special Leap": "#9ccc65", "Serca Special Leap": "#5f7f1f", "Shards": "#8d6e63",
          "Fusion": "#00897b", "Serca Fusion": "#004d40", "Gold": "#fbc02d", "Lava's Breath": "#fb8c00",
          "Glacier's Breath": "#4dd0e1", "Gems": "#f06292"}
SOURCES = ["chaos", "chaos gate", "cube", "event shop", "fate ember", "field boss", "guardian", "hell", "hourglass", "raids"]
BANDS = [("character", None), ("roster", "dot"), ("tradable", "solid")]

df = dataset()
st.header("Income")
kinds = marker_picker()
p = income_params()
c1, c2 = st.columns(2)
ilvl = c1.select_slider("Item level", [1640, 1660, 1680, 1700, 1710, 1720, 1730, 1740, 1750, 1770, 1780], value=1720)
log = c2.checkbox("Log scale", value=True, help="Materials differ by up to 1000x.")

start = week_of([df[df.source == "loa-buddy daily"].time.min()])[0]  # market prices start
weeks = pd.date_range(start, pd.Timestamp.today(), freq="7D")
t = income.table(weeks, [ilvl], p)
# fixed options, so the pick survives item level changes
source = st.selectbox("Source", SOURCES, key="income_source")
if source not in set(t.source):
    st.info(f"No {source} income at {ilvl}.")
    st.stop()
s = t[t.source == source].pivot_table(index="week", columns=["label", "band"], values="units", aggfunc="sum").reindex(weeks).fillna(0)

fig = go.Figure()
# largest first, so smaller fills are drawn over it
for label in s.T.groupby(level=0).sum().max(axis=1).sort_values(ascending=False).index:
    base = pd.Series(0.0, index=weeks)
    for band, dash in BANDS:
        if (label, band) not in s or not s[(label, band)].any():
            continue
        part = s[(label, band)]
        base = base + part
        line = dict(color=COLORS[label], width=1 if dash is None else 2, dash=dash)
        fig.add_scatter(x=weeks, y=base, name=f"{label} ({band})", legendgroup=label, line=line, customdata=part,
                        fill="tozeroy" if dash is None else None, hovertemplate="%{customdata:,.1f} (stack %{y:,.1f})")
fig.update_layout(yaxis_title="units a week" + (" (gems in lv 1)" if "Gems" in s else ""), hovermode="x unified",
                  yaxis_type="log" if log else "linear")
add_events(fig, kinds, weeks.min(), weeks.max())
st.plotly_chart(fig, width="stretch")
st.caption("One character at this item level from the first market price on (income.py). Per material: character-bound shaded, "
           "roster-bound (dotted) and tradable (solid) stacked on it. Gems as lv 1 equivalents. Field boss and event shops are "
           "once a roster, shown in full. Materials of unknown binding count as character-bound.")
