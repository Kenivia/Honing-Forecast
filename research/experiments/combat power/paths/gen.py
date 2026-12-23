"""
Characters for the path explorer (../README.md "Paths of a 1770 character"): results/input.json for examples/paths.rs.

    python gen.py

Kenicards (the save's own materials; gear, skill gems and ark grid of its lostark.bible raid loadout, kept as
results/kenicards.json) and three DPS characters from crates/market's ark_grids.json, +19 everywhere with the vambrace at
+10, by how much their grid still has to gain. Those get the median stock of real saved states, by value. All get the
same made-up uncut gems: about a week's.
"""

import json
import random
import statistics as st
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "gem_tuning"))
import accounts  # noqa: E402
import gen as grids  # noqa: E402
import poc  # noqa: E402

OUT = HERE / "results"
CORES = {c["id"]: c for c in json.loads((HERE.parent / "game_data.json").read_text(encoding="utf-8"))["cores"]}
# (class, CP) of the characters in ark_grids.json
PICKS = [("Strong grid", "Breaker", 5204.68), ("Typical grid", "Guardianknight", 5347.33), ("Weak grid", "Striker", 5082.59)]
# 4-5 epics a week, uncommon : rare : epic about 6 : 2.5 : 1 (user)
WEEK = [5, 11, 27]
TOP = 25
# gold per 1% CP
GS = [100e3, 150e3, 200e3, 300e3, 400e3, 600e3, 800e3, 1200e3]
# gold a gem must be expected to earn
MINS = [0, 3000, 10000]


def uncut():
    rng = random.Random(1770)
    out = []
    for rarity, n in enumerate(WEEK):
        for k in range(n):
            name = f"{['Epic', 'Rare', 'Uncommon'][rarity]} {k + 1}"
            out.append({"name": name, "base": rng.randrange(3), "side": rng.randrange(2), "rarity": rarity, "sl": rng.sample(range(4), 2)})
    return out


def kenicards(ids):
    """as a row of ark_grids.json"""
    page = json.loads((OUT / "kenicards.json").read_text())
    cores = []
    for c in page["arkGridCores"]:
        gems = [{"active": True, "cost": ids[g["id"]], "efficiency": g["costReduc"], "points": g["corePoints"],
                 "effects": [[o["id"], o["level"]] for o in g["opts"]]} for g in c["gems"]]
        cores.append({"item": c["id"], "side": "chaos" if c["id"] // 100000 % 10 == 1 else "order", "grade": grids.GRADES[c["id"] % 10 - 3], "gems": gems})
    level = {65041061: (6, True, True), 65041080: (8, True, False), 65042080: (8, False, False)}
    gems = [dict(zip(("level", "damage", "bound"), level[g["id"]])) for g in page["gems"]]
    vambrace = next(x["data"]["honing"] for x in page["items"] if x["slot"] == "bracer")
    return {"region": "NAE", "cp": page["combatPower"]["score"], "cores": cores, "gems": gems, "vambrace": vambrace}


def model(vambrace, gems):
    ms, wp = accounts.others()
    v = accounts.GEAR["vambrace"]
    piece = lambda p: [accounts.wear({"piece": p, "tier": 1}, n) for n in range(TOP + 1)]
    return {"start": [19] * 6 + [vambrace], "main_stat": [piece(p) for p in range(5)], "weapon_power": piece(5),
            "main_stat_other": ms, "weapon_power_other": wp,
            "vambrace": {"main_stat": [x + accounts.VAMBRACE[0] for x in v["main_stat"]], "weapon_power": [x + accounts.VAMBRACE[1] for x in v["weapon_power"]],
                         "flat": v["flat"], "attack_other": accounts.ATTACK + sum(accounts.GEM_ATTACK[g["level"]] for g in gems)}}


def main():
    accounts.GEAR = json.loads((HERE.parent / "game_data.json").read_text(encoding="utf-8"))["gear"]
    price = json.loads((accounts.OUT / "prices.json").read_text())
    rows = json.loads((accounts.ROOT / "crates/market/packets/data/ark_grids.json").read_text(encoding="utf-8"))
    ids = {g["item"]: g["cost"] for d in rows for c in d["cores"] for g in c["gems"]}

    stock = [s for split in accounts.stocks().values() for s in split[1] if abs(s[0] - 19) <= 5]
    worth = lambda s: sum((b + r) * price["NAE"]["materials"].get(k, 0) for k, (b, r) in s[3].items())
    stock.sort(key=worth)
    middle = stock[len(stock) // 2]
    print(f"{len(stock)} stocks, worth {[round(worth(stock[len(stock) * q // 4]) / 1e6, 2) for q in (1, 2, 3)]}M at the quartiles")

    out = []
    for name, cls, cp in [("Kenicards", None, None)] + PICKS:
        d = next(x for x in rows if (x["class"], x["cp"]) == (cls, cp)) if cls else kenicards(ids)
        p = accounts.payload(1, middle[2], middle[3], price["NAE"])
        if not cls:
            save = json.loads(poc.SAVE.read_text(encoding="utf-8"))
            prof = next(x for x in save["profiles"] if x["char_name"] == name)
            bands = [prof["bound_budgets"]["values"], *(save[k][prof["roster_id"]]["values"] for k in ("roster_mats_owned", "tradable_mats_owned"))]
            for k, m in p["materials"].items():
                m["bound"], m["roster"], m["tradable"] = (float(b.get(k, 0)) for b in bands)
            # no market price in prices.json: silver and such
            print("not in the save:", [k for k in p["materials"] if k not in bands[0]])
        s = grids.scenario(d, CORES)
        out.append({"name": name, "cp": d["cp"], "payload": p, "model": model(d["vambrace"], d["gems"]), "cores": s["cores"], "grid": s["grid"], "uncut": uncut(),
                    "gems": [{k: g[k] for k in ("level", "damage", "bound")} for g in d["gems"]]})
        print(name, d["cp"], "vambrace", d["vambrace"], "gems", sorted(g["level"] for g in d["gems"]), "worn", [len(x) for x in s["grid"]],
              "mean cost", round(st.mean(g["req"] for x in s["grid"] for g in x), 2), "points", round(st.mean(g["pt"] for x in s["grid"] for g in x), 2))
    (OUT / "input.json").write_text(json.dumps({"characters": out, "gs": GS, "mins": MINS, "gem_price": price["NAE"]["gems"]}))


if __name__ == "__main__":
    main()
