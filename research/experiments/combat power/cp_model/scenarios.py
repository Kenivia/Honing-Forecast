"""
Scenarios with real characters under the CP model (../README.md "The CP model"), for either framing: examples/budget_gems.rs,
budget.rs (hard budget) and ahead.rs (`g`) all read them.

    python scenarios.py prices    results/prices.json: current market prices (the site's own API)
    python scenarios.py           results/dps.json (60), support.json (30) and held.json (60 DPS and 30 supports, other
                                  players: for a final check only)

A character's gear, vambrace, skill gems and ark grid are its own, spread evenly over the item level bands: all Serca, with
2-3 of its seven pieces and 3-6 of their next upgrades kept. Its stock is that of a real saved state (analytics, real3) of
about its honing level, cut to those upgrades, as ../policy_tuning/gen.py does, with bound gold for a third of them or
less. Uncut gems are made up, as a week gives them. Accessories and bracelets only count as what the character wears.
"""

import collections
import json
import math
import random
import sys
import zlib

import characters as ch

sys.path[:0] = [str(ch.HERE.parent / "gem_tuning"), str(ch.HERE.parent / "honing_poc")]
import accounts  # noqa: E402
import poc  # noqa: E402

OUT = ch.HERE / "results"
COSTS = json.loads((ch.ROOT / "crates/core/src/constants/Serca Oct 2026.json").read_text(encoding="utf-8"))
BANDS = [1700, 1740, 1760, 1780, 9999]
G_RANGE = (2e5, 1e6)
RARITIES = (12, 26, 62)  # epic, rare, uncommon


def demand(piece, level):
    """rough use of each base material, and which breaths"""
    t, name = {5: (1, "WEAPON"), 6: (2, "VAMBRACE")}.get(piece, (0, "ARMOR"))
    chance = COSTS["NORMAL_CHANCES"][t][level] / 1e4
    out = {m: COSTS[f"NORMAL_{name}_COST"][i][level] / chance for i, m in enumerate(poc.LABELS[:7])}
    for breath, pieces in (("Glacier's Breath", (0, 1, 2, 3, 4, 6)), ("Lava's Breath", (5, 6))):
        if piece in pieces:
            out[breath] = 1 / chance
    return out


def total(ups):
    out = collections.Counter()
    for u in ups:
        out.update(demand(*u))
    return out


def stocks():
    """roster split -> [(mean honing level, its listed upgrades, labels, materials)], a character's first Serca state"""
    out, seen = {"dev": [], "test": []}, set()
    for f in sorted((ch.ROOT / "research/optimizer/scenarios/real3").glob("*.json")):
        j = json.loads(f.read_text(encoding="utf-8"))
        s, who = j["steps"][0], (j["meta"]["roster"], j["meta"]["char"])
        ups = [(u["piece_index"], u["upgrade_index"]) for u in s["upgrade_info"] if u["is_normal_honing"]]
        start = {p: min(i for q, i in ups if q == p) for p, _ in ups if p < 6}
        if s["tier"] == 1 and start and who not in seen and any(m["bound"] + m["roster"] for k, m in s["materials"].items() if k not in ("Gold", "Silver")):
            seen.add(who)
            out[j["meta"]["split"]].append((sum(start.values()) / len(start), ups, s["material_labels"], s["materials"]))
    return out


def payload(rng, kept, level, stock, price):
    """the stock of a saved state near this honing level, cut to the share of it the kept upgrades use"""
    near = sorted(stock, key=lambda s: abs(s[0] - level))
    _, listed, labels, own = rng.choice([s for i, s in enumerate(near) if i < 8 or abs(s[0] - level) <= 1])
    mine, every = total(kept), total({*listed, *kept})
    materials = {}
    for k in labels:
        share = mine[k] / every[k] * math.exp(rng.gauss(0, 0.3)) if every[k] and k != "Gold" else 0.0
        each = 1.0 if k == "Gold" else price.get(k, 0.0)
        tax = 1.0 if k == "Gold" else 0.95
        materials[k] = {"bound": own[k]["bound"] * share, "roster": own[k]["roster"] * share, "tradable": own[k]["tradable"] * share, "taxed_price": tax * each, "market_price": each}
    materials["Gold"]["bound"] = mine["Gold"] * max(0.0, rng.uniform(-0.5, 1.0))
    return {"material_labels": labels, "materials": materials, "plans": [["Worthless", "Worthless", "TaxedSell"]], "optimizer_plan": 0, "upgrade_info": [],
            "special_budget": 0, "special_state": None, "tier": 1, "express_event": False, "min_resolution": 1, "num_threads": 1, "adv_cache": None}


def goods(gems, price, attack, role, share, steps=3):
    """Each skill gem's next levels, each after the one before: bought (the old one sold, 5% tax, unless bound) or fused
    (two more of its level, three if bound, and what comes out stays bound)."""
    bp = ch.GAME["combat_power"][role]["skill_gem"]["4"]
    cp = lambda l: math.log1p(bp[str(l)] / 1e4)
    out = []
    for n, g in enumerate(gems):
        p, bound, after = price[g["damage"]], g["bound"], None
        for l in range(g["level"], min(10, g["level"] + steps)):
            if p[l] is None or p[l + 1] is None:
                break
            buy, fuse = p[l + 1] - (0 if bound else 0.95 * p[l]), (3 if bound else 2) * p[l]
            more = ch.GEM_ATTACK[l + 1] - ch.GEM_ATTACK[l]
            pct = 100 * share * (cp(l + 1) - cp(l) + math.log1p(more / (100 + attack)))
            out.append({"name": f"gem {n} to {l + 1}", "gold": min(buy, fuse), "pct": pct, "attack": more, "after": after})
            bound, after = bound and fuse <= buy, len(out) - 1
    return out


def scenario(rng, pid, role, rows, score, stock, prices):
    """None: a character the model or the crate can't take, or too few upgrades left"""
    p = rows["p"].loc[pid]
    gear = rows["piece"].get_group(pid)
    if any(gear.adv > 0) or not all(pid in rows[t].groups for t in ("core", "astrogem", "gem")):
        return None
    model = ch.model(p, gear, rows["core"].get_group(pid), score.loc[pid])
    if model is None:
        return None
    grid = ch.grid(rows["core"].get_group(pid), rows["astrogem"].get_group(pid), role)
    if grid is None:
        return None
    start = model["start"]
    left = [i for i in range(7 if model["vambrace"] else 6) if start[i] < ch.TOP]
    for _ in range(100):
        some = rng.sample(left, min(len(left), rng.choice((2, 3))))
        n = {i: min(rng.randint(1, 3), ch.TOP - start[i]) for i in some}
        if 3 <= sum(n.values()) <= 6:
            break
    else:
        return None
    kept = [(i, start[i] + k) for i in some for k in range(n[i])]
    price, gems = prices[p.region], ch.skill_gems(rows["gem"].get_group(pid))
    share = model["support"]["share"] if role == "support" else 1.0
    uncut = [{"name": "", "base": rng.randrange(3), "side": rng.randrange(2), "rarity": rng.choices((0, 1, 2), RARITIES)[0], "sl": rng.sample(range(4), 2)}
             for _ in range(rng.randint(6, 30))]
    return {
        "role": role, "band": max(b for b in BANDS[:-1] if b <= p.ilvl), "g": math.exp(rng.uniform(*map(math.log, G_RANGE))),
        "top": [start[i] + n.get(i, 0) for i in range(7)], "model": model, "cores": grid[0], "grid": grid[1], "uncut": uncut,
        "payload": payload(rng, kept, sum(start[:6]) / 6, stock, price["materials"]), "gems": gems,
        "goods": goods(gems, price["gems"], p.attack_bp / 100, role, share),
    }


def main():
    data, stock, prices = ch.load(), stocks(), json.loads((OUT / "prices.json").read_text())
    p = data["p"].sort_values("ms").drop_duplicates(["region", "name"], keep="last")
    p = p[p.region.isin(list(prices))]
    half = p.name.map(lambda n: ("dev", "test")[zlib.crc32(n.encode()) % 2])
    band = p.ilvl.map(lambda x: max(b for b in BANDS[:-1] if b <= x))
    rng = random.Random(20261220)
    # some of each kind, to find enough that fit
    pools = {}
    for key, g in p.groupby([p["class"].isin(ch.SUPPORTS), half, band]):
        pools[key] = rng.sample(sorted(g.index), min(len(g), 120))
    data = ch.subset(data, {x for v in pools.values() for x in v})
    score, _ = ch.cp(data)
    rows = {"p": data["p"], **{t: data[t].groupby("pid") for t in ("piece", "core", "astrogem", "gem")}}
    for file, split, wanted in (("dps", "dev", {"dps": 60}), ("support", "dev", {"support": 30}), ("held", "test", {"dps": 60, "support": 30})):
        out = []
        for role, n in wanted.items():
            mine = {b: iter(x for x in pools[role == "support", split, b] if score.role[x] == role) for b in BANDS[:-1]}
            found = []
            while len(found) < n:
                b = BANDS[len(found) % 4]
                if s := scenario(rng, next(mine[b]), role, rows, score, stock[split], prices):
                    found.append({"name": f"{file} {role} {len(found)}", **s})
            out += found
        (OUT / f"{file}.json").write_text(json.dumps(out), encoding="utf-8", newline="\n")
        print(file, len(out), "with a vambrace", sum(s["model"]["vambrace"] is not None for s in out), "vambrace honed", sum(s["top"][6] > s["model"]["start"][6] for s in out),
              "goods", sorted(len(s["goods"]) for s in out)[len(out) // 2])


if __name__ == "__main__":
    if sys.argv[1:] == ["prices"]:
        accounts.OUT = OUT
        accounts.prices()
    else:
        main()
