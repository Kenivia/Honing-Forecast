# Shared by the GUI pages: the dataset (loaded once per file change) and release markers
import streamlit as st

from forecasting import data

KIND_STYLE = {"raid": ("gray", "solid"), "event": ("gray", "dash"), "mode": ("gray", "dot"), "honing": ("teal", "solid"),
              "income": ("orange", "solid"), "catchup": ("orange", "dot"), "shop": ("orange", "dash"), "market": ("red", "solid")}


@st.cache_resource
def _dataset(mtime):
    return data.load()


def dataset():
    if not data.DATASET.exists():
        st.error(f"No dataset at {data.DATASET}. Run `pnpm market-dataset` first.")
        st.stop()
    return _dataset(data.DATASET.stat().st_mtime)


def add_events(fig, kinds, start, end):
    ev = data.events()
    ev = ev[ev["kind"].isin(kinds) & (ev["date"] >= start) & (ev["date"] <= end)]
    for date, group in ev.groupby("date"):
        for r in group.itertuples():
            color, dash = KIND_STYLE[r.kind]
            fig.add_shape(type="line", x0=date, x1=date, y0=0, y1=1, yref="paper", line=dict(color=color, width=1, dash=dash))
        text = " · ".join(r.name for r in group.itertuples())
        fig.add_annotation(x=date, y=1, yref="paper", text=text, textangle=-90, xanchor="right", yanchor="top", showarrow=False, font=dict(size=10))


def marker_picker():
    return st.multiselect("Release markers", list(KIND_STYLE), default=["raid", "honing"])


def income_params():
    from forecasting import income

    with st.sidebar:
        st.subheader("Income parameters")
        p = {k: st.number_input(k, value=float(v), step=0.01 if v < 1 else 1.0) for k, v in income.PARAMS.items()}
    p["raids"] = int(p["raids"])
    return p
