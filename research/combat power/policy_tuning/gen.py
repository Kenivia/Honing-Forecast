"""
Scenarios for the policy tuning experiment (../README.md "Tuning a policy on its results").

    python gen.py     results/tune.json (150), results/held.json (100) and results/large.json (40, from the tuning
                      rosters: 3-5 pieces, 7-9 upgrades), results/pairs.json (60, tuning rosters, 2 upgrades)

Each is a real Serca state (analytics, real3) with 2-3 of its pieces and 3-6 upgrades kept, its stock cut to
those upgrades' share of demand, prices and stock jittered, and G log-uniform. Tuning scenarios come from the
"dev" rosters, held-out ones from the "test" rosters. States with nothing owned are left out: with every
material at market price luck changes no decision.
"""

import collections
import json
import math
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE.parent / "honing_poc"))
import poc  # noqa: E402

DATA = json.loads((ROOT / "crates/core/src/constants/Serca Oct 2026.json").read_text(encoding="utf-8"))
G_RANGE = (2e5, 1e6)
MAX_LEVEL = 25


def demand(piece, ui):
    """rough use of each base material, and which breath: enough to share stock out"""
    t = int(piece == 5)
    cost = DATA[["NORMAL_ARMOR_COST", "NORMAL_WEAPON_COST"][t]]
    out = {m: cost[i][ui] / DATA["NORMAL_CHANCES"][t][ui] for i, m in enumerate(poc.LABELS[:7])}
    out[["Glacier's Breath", "Lava's Breath"][t]] = 1 / DATA["NORMAL_CHANCES"][t][ui]
    return out


def total(ups):
    out = collections.Counter()
    for u in ups:
        out.update(demand(*u))
    return out


def states():
    """roster split -> character -> [(levels by piece, listed upgrades, materials)]"""
    out = {"dev": collections.defaultdict(list), "test": collections.defaultdict(list)}
    for f in sorted((ROOT / "research/optimizer/scenarios/real3").glob("*.json")):
        j = json.loads(f.read_text(encoding="utf-8"))
        s, meta = j["steps"][0], j["meta"]
        if s["tier"] != 1:
            continue
        ups = sorted((u["piece_index"], u["upgrade_index"]) for u in s["upgrade_info"] if u["is_normal_honing"] and u["piece_index"] < 6)
        start = {}
        for p, ui in ups:
            start.setdefault(p, ui)
        owned = sum((m["bound"] + m["roster"] + m["tradable"]) * m["market_price"]
                    for k, m in s["materials"].items() if k not in ("Gold", "Silver"))
        if len(start) >= 2 and owned > 0:
            out[meta["split"]][meta["roster"], meta["char"]].append((start, ups, s["materials"]))
    return out


def scenario(rng, name, chars, pieces=(2, 3), ups=(3, 6)):
    roster, char = rng.choice(sorted(chars))
    start, listed, mats = rng.choice(chars[roster, char])
    while True:
        some = rng.sample(sorted(start), min(len(start), rng.choice(pieces)))
        n = {p: rng.randint(1, 3) for p in some}
        n = {p: min(k, MAX_LEVEL - start[p]) for p, k in n.items()}
        if ups[0] <= sum(n.values()) <= ups[1] and math.prod(k + 1 for k in n.values()) <= 72:
            break
    kept = [(p, start[p] + k) for p in some for k in range(n[p])]
    mine, every = total(kept), total(set(listed) | set(kept))
    out = {}
    for k, m in mats.items():
        share = mine[k] / every[k] if every[k] else 0.0
        stock = 0.0 if k == "Gold" else share * math.exp(rng.gauss(0, 0.3))
        price = math.exp(rng.gauss(0, 0.15)) if k not in ("Gold", "Silver") else 1.0
        # World overwrites gold the same way
        if k == "Gold":
            m = {**m, "taxed_price": 1.0, "market_price": 1.0}
        out[k] = {"bound": m["bound"] * stock, "roster": m["roster"] * stock, "tradable": m["tradable"] * stock,
                  "taxed_price": m["taxed_price"] * price, "market_price": m["market_price"] * price}
    average = round(sum(start.values()) / len(start))
    levels = [start.get(p, average) for p in range(6)]
    ms = [[poc.MS[p](i) for i in range(MAX_LEVEL + 1)] for p in poc.PIECES[:5]]
    return {
        "name": name, "char": f"{roster}_{char}", "g": math.exp(rng.uniform(*map(math.log, G_RANGE))),
        "top": [levels[p] + n.get(p, 0) for p in range(6)],
        "model": {"start": levels, "main_stat": ms, "weapon_power": [poc.WP(i) for i in range(MAX_LEVEL + 1)],
                  "main_stat_other": poc.MS_OTHER, "weapon_power_other": poc.WP_OTHER},
        "payload": {"material_labels": poc.LABELS, "materials": out, "plans": [["Worthless", "Worthless", "TaxedSell"]],
                    "optimizer_plan": 0, "upgrade_info": [], "special_budget": 0, "special_state": None, "tier": 1,
                    "express_event": False, "min_resolution": 1, "num_threads": 1, "adv_cache": None},
    }


if __name__ == "__main__":
    by_split = states()
    (HERE / "results").mkdir(exist_ok=True)
    for file, split, n, seed, shape in [("tune", "dev", 150, 1, {}), ("held", "test", 100, 2, {}),
                                        ("large", "dev", 40, 3, {"pieces": (3, 4, 5), "ups": (7, 9)}),
                                        ("pairs", "dev", 60, 4, {"pieces": (1, 2), "ups": (2, 2)})]:
        rng, chars = random.Random(seed), by_split[split]
        if file == "large":
            chars = {k: [s for s in v if len(s[0]) >= 5 and max(s[0].values()) <= 22] for k, v in chars.items()}
            chars = {k: v for k, v in chars.items() if v}
        rows = [scenario(rng, f"{file}{i}", chars, **shape) for i in range(n)]
        (HERE / f"results/{file}.json").write_text(json.dumps(rows), encoding="utf-8")
        ups = collections.Counter(sum(r["top"]) - sum(r["model"]["start"]) for r in rows)
        print(file, n, "scenarios from", len(chars), "characters,", len({r for r, _ in chars}), "rosters; used",
              len({r["char"] for r in rows}), "; upgrades", sorted(ups.items()))
