# Daily series from the market dataset (research/income/market_dataset/market.parquet, pnpm market-dataset)
from pathlib import Path

import pandas as pd

ROOT = Path(__file__).resolve().parents[2]
DATASET = ROOT / "research" / "income" / "market_dataset" / "market.parquet"
RUNS = ROOT / "research" / "forecasting" / "runs"
EVENTS = ROOT / "scripts" / "market" / "events.csv"

# Mandatory honing materials as market slugs; shards priced by the large pouch
MANDATORY = {
    "T4": ["destiny-destruction-stone", "destiny-guardian-stone", "destiny-leapstone", "destiny-shard-pouch-l", "abidos-fusion-material"],
    "Serca": ["destiny-crystallized-destruction-stone", "destiny-crystallized-guardian-stone", "great-destiny-leapstone", "superior-abidos-fusion-material"],
}
MANDATORY_ALL = [i for v in MANDATORY.values() for i in v]


def load():
    return pd.read_parquet(DATASET)


def events():
    return pd.read_csv(EVENTS, parse_dates=["date"])


def daily(df, source, region, item, metric):
    # One value a day (the day's mean), every day from the first to the last, gaps as NaN
    s = df[(df.source == source) & (df.region == region) & (df.item == item) & (df.metric == metric)].set_index("time")["value"]
    s = s.groupby(s.index.floor("D")).mean()
    return s.asfreq("D")


def spikes(logy, jump, back):
    # One-day moves above `jump` (log) that reverse by more than `back` the next day
    r = logy.diff()
    nxt = r.shift(-1)
    return (r.abs() > jump) & (nxt * r < 0) & (nxt.abs() > back)
