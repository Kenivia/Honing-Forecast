# Local site of the analytics plots: pnpm analytics (pulls first), or streamlit run app.py
import streamlit as st

import plot
from load import load

NOTES = {
    "income_check": "Windows of 2-28 days between a character's own exports, with lookups on both sides and no honing seen. "
                    "1 means bound holdings grew as the model says; bound gold is spent as it comes, so it sits near 0.",
    "roster_check": "Roster-wide bands between any two exports of a roster with gold read. Sales, purchases and the "
                    "Market move these, so expect a wide spread; the diagonal is the model.",
    "holdings_weeks": "How many weeks of income a character keeps in bound materials (log scale).",
    "honing_rate": "First to last lookup of each character 5+ days apart. Each level costed at the `simple` rule's mean "
                   "cost (research/forecasting/costs.py level_costs). Compare with Lobby stats' Gear tab.",
    "spend_check": "Windows with honing. At 1, holdings and the cost model agree; below, the honing "
                   "cost more than holdings show (bought, or taken from roster / tradable bands); above, holdings fell by more than "
                   "the honing explains. Vambrace +20 to +25 in early December is a large share of the cost.",
}

st.set_page_config(page_title="HF analytics", layout="wide")
t = st.cache_data(lambda: plot.tables(load()))()


def show(plots):
    for name, f in plots.items():
        st.subheader(name.replace("_", " ").capitalize())
        st.caption(NOTES.get(name, ""))
        parts = f(t)
        cols = st.columns(sum(1 for fig, _ in parts if fig is not None) or 1)
        i = 0
        for fig, table in parts:
            if fig is not None:
                cols[i].plotly_chart(fig, use_container_width=True)
                i += 1
            if table is not None:
                with st.expander("table"):
                    st.dataframe(table, hide_index=True)


tab_i, tab_s, tab_d = st.tabs(["Income", "Spending", "Data"])
with tab_i:
    show(plot.INCOME)
with tab_s:
    show(plot.SPENDING)
with tab_d:
    show(plot.DATA)
