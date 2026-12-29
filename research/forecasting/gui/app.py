# Forecasting workbench: browse the market dataset, fit models and inspect them. Run: pnpm forecast
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

import streamlit as st

st.set_page_config(page_title="Forecasting", layout="wide")
st.navigation([st.Page("data_page.py", title="Data"), st.Page("inputs_page.py", title="Inputs"), st.Page("income_page.py", title="Income"), st.Page("baseline_page.py", title="Model 1: baseline"), st.Page("simulation_page.py", title="Player simulation"), st.Page("relic_page.py", title="Relic books (KR)")]).run()
