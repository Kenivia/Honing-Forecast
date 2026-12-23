"""
Real DPS grids for the gem cutting experiments (../README.md "Gem cutting with lookahead").

    python gen.py     results/tune.json and results/held.json: half the characters each, by item level band

Equipped grids of real characters (crates/market, ark_grids.json; not in this repo). Kept: six cores, none of
them a support core. No character can be told from a scenario: only the band, the cores and the gems are written.
Each has 30 made-up uncut gems (base cost, side and start effects uniform; a uniform number for the rarity, so
the same gems can be read under several rarity mixes). The Chaos Star core that works through weapon power is
kind 9 (files made before 2026-12-20 have it as a regular Chaos core, 2).
"""

import json
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(HERE.parent / "honing_poc"))
import poc  # noqa: E402

BANDS = [1700, 1740, 1760, 1780, 9999]
GRADES = ["epic", "legendary", "relic", "ancient"]
# core::kind by its 10-point DPS value
KIND = {150: 0, 100: 1, 50: 2, 0: 3}


def scenario(d, cores):
    out = {"cores": [None] * 6, "grid": [[], []]}
    sides = {"order": [], "chaos": []}
    for c in d["cores"]:
        row = cores[c["item"] // 10 * 10 + 3]["grades"][c["grade"]]
        if "support" in row or "support_hp" in row:
            return None
        sides[c["side"]].append((GRADES.index(c["grade"]), KIND[row["dps"][0]] if "dps" in row else 9))
        for g in c["gems"]:
            if g["active"]:
                st = [0, 0, 0]
                for e, level in g["effects"]:
                    if 2001 <= e <= 2003:
                        st[e - 2001] += level
                out["grid"][c["side"] == "chaos"].append({"req": g["cost"] - g["efficiency"], "pt": g["points"], "st": st})
    if [len(s) for s in sides.values()] != [3, 3]:
        return None
    out["cores"] = sides["order"] + sides["chaos"]
    return out


def sets():
    """set -> [(scenario, the character behind it)]"""
    cores = {c["id"]: c for c in json.loads((HERE.parent / "game_data.json").read_text(encoding="utf-8"))["cores"]}
    data = json.loads((ROOT / "crates/market/packets/data/ark_grids.json").read_text(encoding="utf-8"))
    rng = random.Random(20261212)
    out = {"tune": [], "held": []}
    for lo, hi in zip(BANDS, BANDS[1:]):
        band = [(s, d) for d in data if lo <= d["ilvl"] < hi and len(d["cores"]) == 6 and (s := scenario(d, cores))]
        rng.shuffle(band)
        for i, (s, d) in enumerate(band):
            s["band"] = lo
            s["uncut"] = []
            for _ in range(30):
                sl = rng.sample(range(4), 2)
                s["uncut"].append({"base": rng.randrange(3), "side": rng.randrange(2), "sl": sl, "r": rng.random()})
            out["tune" if i % 2 else "held"].append((s, d))
    for name, rows in out.items():
        # bands in turn, so a run cut short covers them evenly
        by = [[r for r in rows if r[0]["band"] == b] for b in BANDS[:-1]]
        out[name] = [b[i] for i in range(max(map(len, by))) for b in by if i < len(b)]
        for i, (s, _) in enumerate(out[name]):
            s["id"] = i
    return out


def main():
    pay = poc.payload()
    pay["special_budget"] = 0
    model = {"start": poc.NOW, "main_stat": [[poc.MS[p](n) for n in range(poc.CAP + 1)] for p in poc.PIECES[:5]],
             "weapon_power": [poc.WP(n) for n in range(poc.CAP + 1)], "main_stat_other": poc.MS_OTHER, "weapon_power_other": poc.WP_OTHER}
    for name, rows in sets().items():
        rows = [s for s, _ in rows]
        (HERE / "results" / f"{name}.json").write_text(json.dumps({"payload": pay, "model": model, "scenarios": rows}))
        print(name, len(rows))


if __name__ == "__main__":
    main()
