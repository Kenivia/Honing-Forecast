# Paradise Hell: the expected bag of one rare key per week, region and key tier, the choice made at that week's prices
# with special honing always first (crates/arena/src/bin/hell_picks.rs, crates/hell). Cached in hell_keys.parquet.
import json
import subprocess

import numpy as np
import pandas as pd

from forecasting import costs
from forecasting.data import ROOT

BIN = ROOT / "target" / "release" / "hell_picks.exe"
PATH = costs.OUT / "hell_keys.parquet"
TIERS = [1640, 1680, 1700, 1730, 1750]
DRAWS = 20000


def build(df, regions=("nae", "euc")):
    if not BIN.exists():
        subprocess.run(["cargo", "build", "--release", "-p", "hf-arena", "--bin", "hell_picks"], cwd=ROOT, check=True)
    keys, queries = [], []
    for region in regions:
        for week, row in costs.prices(df, region).iterrows():
            p = {k: float(v) for k, v in row.items() if np.isfinite(v)}
            for tier in TIERS:
                keys.append((week, region, tier))
                queries.append({"item_level": tier, "prices": p})
    body = json.dumps({"draws": DRAWS, "queries": queries})
    bags = json.loads(subprocess.run([str(BIN)], input=body, capture_output=True, text=True, check=True).stdout)
    out = pd.DataFrame([(*k, label, x) for k, bag in zip(keys, bags) for label, x in bag.items()],
                       columns=["week", "region", "tier", "label", "units"])
    costs.OUT.mkdir(parents=True, exist_ok=True)
    out.to_parquet(PATH)
    return out


def table():
    # {(week, region, tier): {label: units}} from the cache
    d = pd.read_parquet(PATH)
    return {k: dict(zip(g.label, g.units)) for k, g in d.groupby(["week", "region", "tier"])}


if __name__ == "__main__":
    from forecasting.data import load

    print(build(load()).groupby(["region", "tier", "label"]).units.mean().round(1).to_string())
