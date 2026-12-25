"""
Writes the Part 2 constants JSON (tier 2 of the core) from the client's numbers in
research/combat-power-gate/data/tables.json. Part 2 has no failure bonus, unlocks, advanced honing, leapstones, shards,
books or free taps: those rows stay 0, so every tier keeps one shape.

    python scripts/game_files/honing_part2.py
"""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "crates/core/src/constants/Part 2 Dec 2026.json"
PIECES = ["armour", "weapon", "vambrace"]  # the core's piece types, in its order
NAMES = {"armour": "ARMOR", "weapon": "WEAPON", "vambrace": "VAMBRACE"}
NO_FREE_TAP = 9999999  # as T4's vambrace

honing = json.loads((ROOT / "research/combat-power-gate/data/tables.json").read_text(encoding="utf-8"))["honing"]


def zeros(rows, cols):
    return [[0] * cols for _ in range(rows)]


rates = [honing[p]["rate_bp"] for p in PIECES]
out = {
    "EVENT_NORMAL_EXTRA_CHANCE": zeros(3, 25),
    "EVENT_ARTISAN_MULTIPLIER": [[100] * 25 for _ in PIECES],
    "EVENT_NORMAL_COST_MULTIPLIER": [[1] * 25 for _ in range(7)],
    "EVENT_NORMAL_UNLOCK_MULTIPLIER": [[1] * 25 for _ in range(7)],
    "EVENT_ADV_UNLOCK_MULTIPLIER": [[1] * 4 for _ in range(7)],
    "EVENT_ADV_COST_MULTIPLIER": [[1] * 4 for _ in range(7)],
    "EVENT_ADV_JUICE_MULTIPLIER": [],
    "NORMAL_CHANCES": rates,
    "NORMAL_FAIL_BONUS": zeros(3, 25),
    "NORMAL_FAIL_BONUS_MAX": zeros(3, 25),
    "ARTISAN_THRESHOLD": [[21500] * 25 for _ in PIECES],
    # id 0 the needle, 1 the ember; a full stack doubles the rate, out of 100,000
    "JUICE_BOOKS_AVAIL": [
        [juice, 0, t, n + 1, rates[t][n] * 10, honing[PIECES[t]]["juice"][n], 0, 0]
        for juice, types in [(0, [0]), (1, [1, 2])]
        for t in types
        for n in range(25)
    ],
    "SPECIAL_LEAPS_COST": [[NO_FREE_TAP] * 25 for _ in PIECES],
}
for p in PIECES:
    t, none = honing[p], [0] * 25
    red, blue = (none, t["stone"]) if p == "armour" else (t["stone"], none)
    out[f"NORMAL_{NAMES[p]}_COST"] = [red, blue, none, none, t["fusion"], t["gold"], t["silver"]]
    out[f"NORMAL_{NAMES[p]}_UNLOCK"] = zeros(7, 25)
for p in ["WEAPON", "ARMOR"]:
    out[f"ADV_{p}_COST"] = zeros(7, 4)
    out[f"ADV_{p}_UNLOCK"] = zeros(7, 4)
OUT.write_text(json.dumps(out) + "\n", encoding="utf-8", newline="\n")
