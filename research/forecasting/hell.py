# Paradise Hell: the exact expected bag of one rare key per key tier, the chest picked by type in the user's order, plus
# streak gold from season 4 (crates/arena/src/bin/hell_picks.rs, crates/hell). Needs no prices.
import json
import subprocess

import pandas as pd

from forecasting.data import ROOT

BIN = ROOT / "target" / "release" / "hell_picks.exe"
TIERS = [1640, 1680, 1700, 1730, 1750]
STREAKS_FROM = pd.Timestamp("2026-07-15")  # season 4: 30k bound gold a 3rd same roll in a row


def table():
    # {(tier, streaks): {label: units}}
    subprocess.run(["cargo", "build", "--release", "-p", "hf-arena", "--bin", "hell_picks"], cwd=ROOT, check=True)  # no-op when current
    keys = [(tier, streaks) for tier in TIERS for streaks in (False, True)]
    body = json.dumps({"queries": [{"item_level": t, "streaks": s} for t, s in keys]})
    bags = json.loads(subprocess.run([str(BIN)], input=body, capture_output=True, text=True, check=True).stdout)
    return dict(zip(keys, bags))


if __name__ == "__main__":
    print(pd.DataFrame(table()).round(1).to_string())
