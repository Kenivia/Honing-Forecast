# Paradise Hell keys for the site: frontend/Data/hell_keys.json, {key tier: {rare, epic, legendary: {label: units}}}, the
# exact expected bag of one key (crates/arena/src/bin/hell_picks.rs: the chest picked by type in a fixed order, season 4
# streak gold included). Re-run when paradise.json or the hell rules change.
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BIN = ROOT / "target" / "release" / "hell_picks.exe"
TIERS = [1640, 1680, 1700, 1730, 1750]
GRADES = {"rare": 5, "epic": 6, "legendary": 7}

subprocess.run(["cargo", "build", "--release", "-p", "hf-arena", "--bin", "hell_picks"], cwd=ROOT, check=True)
keys = [(tier, grade) for tier in TIERS for grade in GRADES]
body = json.dumps({"queries": [{"item_level": t, "streaks": True, "descents": GRADES[g]} for t, g in keys]})
bags = json.loads(subprocess.run([str(BIN)], input=body, capture_output=True, text=True, check=True).stdout)
out = {}
for (tier, grade), bag in zip(keys, bags):
    out.setdefault(str(tier), {})[grade] = {label: round(units, 3) for label, units in sorted(bag.items())}
(ROOT / "frontend" / "Data" / "hell_keys.json").write_text(json.dumps(out, indent=1) + "\n", encoding="utf-8")
print(f"{len(keys)} bags")
