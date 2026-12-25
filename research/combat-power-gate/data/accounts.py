"""The test accounts: python -X utf8 -E -P accounts.py -> accounts.json (read by crates/combat_power/src/accounts.rs)

Characters of characters.json that the model has exactly, spread evenly over ln CP, a third held out by whole rosters.
Each with owned stocks, a few made-up things its page does not show (tuning stones, gear copies, uncut astrogems) and
CP targets. Rust says which rows qualify and what their next honing levels use (examples/accounts_check.rs).
"""
import collections
import json
import math
import random
import subprocess
import sys
from pathlib import Path

DATA = Path(__file__).resolve().parent
ROOT = DATA.parents[2]
sys.path.insert(0, str(ROOT / "research/experiments/combat power/cp_model"))
import scenarios  # noqa: E402

WANTED = (("support", 20), ("dps", 40))
BANDS = 8
# as system.rs MATERIALS
MATERIALS = ["weapon stone", "armour stone", "fusion", "ember", "needle", "accessory core", "treasure core"]
# a saved state's label -> its name in tables.json `conversion`
WESTERN = {"Serca Red": "Crystallized Destiny Destruction Stone", "Serca Blue": "Crystallized Destiny Guardian Stone",
           "Serca Fusion": "Superior Abidos Fusion", "Lava's Breath": "Lava's Breath", "Glacier's Breath": "Glacier's Breath"}
# those that give growth coins 1, beside the shards
COINS = {"Serca Leaps": "Great Destiny Leapstone", "12-15 Weapon": "Thrilling Metallurgy 12-15", "16-19 Weapon": "Thrilling Metallurgy 16-19",
         "12-15 Armor": "Thrilling Tailoring 12-15", "16-19 Armor": "Thrilling Tailoring 16-19"}
NEW = {"Life Destruction Stone": "weapon stone", "Life Guardian Stone": "armour stone", "Lumenter Fusion": "fusion",
       "Great Ember": "ember", "Great Needle": "needle"}
# cores "needed": 30 infusions' worth of each kind
CORES = {"accessory core": 300, "treasure core": 300}
# as polishing.rs: the slots a copy can polish
SLOTS = ["weapon", "vambrace", "helmet", "chest", "pants", "gloves", "pauldrons", "belt", "relic", "seal",
         "necklace", "earring1", "earring2", "ring1", "ring2", "bracelet"]

tables = json.loads((DATA / "tables.json").read_text(encoding="utf-8"))
price = {m: p["price"] for m, p in json.loads((DATA / "prices.json").read_text(encoding="utf-8"))["materials"].items()}
characters = json.loads((DATA / "characters.json").read_text(encoding="utf-8"))


def qualifying():
    run = ["cargo", "run", "-q", "--release", "-p", "hf-cp", "--example", "accounts_check", "--", "rows"]
    return json.loads(subprocess.run(run, cwd=ROOT, stdout=subprocess.PIPE, encoding="utf-8", check=True).stdout)


def spread(rng, rows, n, used):
    """n of the rows, one from each band of equal width in ln CP in turn, of the rosters least used so far"""
    ln = lambda r: math.log(characters[r["row"]]["cp"])
    low, high = min(map(ln, rows)), max(map(ln, rows))
    bands = [[] for _ in range(BANDS)]
    for r in rows:
        bands[min(BANDS - 1, int((ln(r) - low) / (high - low) * BANDS))].append(r)
    picked = []
    while len(picked) < min(n, len(rows)):
        for band in bands:
            if band and len(picked) < n:
                group = lambda r: used[characters[r["row"]]["group"]]
                least = min(map(group, band))
                r = band.pop(rng.choice([i for i, r in enumerate(band) if group(r) == least]))
                used[characters[r["row"]]["group"]] += 1
                picked.append(r)
    return sorted(picked, key=ln)


def hold(rng, picked):
    """rosters to hold out: a third of each role, at every height of CP"""
    groups = {role: [characters[r["row"]]["group"] for r in rows] for role, rows in picked.items()}
    every = sorted({g for gs in groups.values() for g in gs})

    def off(held):
        total = 0.0
        for gs in groups.values():
            count = 0
            for i, g in enumerate(gs):
                count += g in held
                total += abs(count - (i + 1) / 3)
            total += 100 * abs(count - round(len(gs) / 3))
        return total

    return min(({g for g in every if rng.random() < 1 / 3} for _ in range(20000)), key=off)


def western(state):
    """a saved state's materials, bound and tradable alike, as Part 2 ones"""
    out = dict.fromkeys(MATERIALS, 0.0)
    for label, name in WESTERN.items():
        old, new, to = tables["conversion"]["kept_binding"][name]
        own = state[3][label]
        out[NEW[to]] += (own["bound"] + own["roster"] + own["tradable"]) * new / old
    return out


def coins(state):
    """a saved state's growth coins 1; its shards are loose, character bound ones, at the rate of a bound pouch of 1,000"""
    out = state[3]["Shards"]["bound"] / 1000 * tables["conversion"]["growth_coin_1"]["Shard pouch S"][1]
    for label, name in COINS.items():
        tradable, bound = tables["conversion"]["growth_coin_1"][name]
        own = state[3][label]
        out += tradable * own["tradable"] + bound * (own["bound"] + own["roster"])
    return out


def worth(own):
    return sum(own[m] * price[m] for m in MATERIALS)


def believable(saved):
    """without the few saved states with made-up looking amounts (200,000 fusion, 3 million stones)"""
    return [s for s in saved if worth(western(s)) < 15e6]


def stocks(rng, row, need, saved, taken):
    """western: any of the 8 nearest in honing; rich: the most valuable, each for about three accounts at most"""
    level = sum(row["slots"][s][1] for s in SLOTS[:1] + ["helmet", "chest", "pants", "gloves", "pauldrons"]) / 6
    near = sorted(saved, key=lambda s: abs(s[0] - level))[:8]
    own = [western(s) for s in near]
    rich = max(range(8), key=lambda i: (-(taken[id(near[i])] // 3), worth(own[i])))
    taken[id(near[rich])] += 1
    some = rng.choice([i for i in range(8) if i != rich])
    some, rich = sorted((some, rich), key=lambda i: worth(own[i]))
    need = {**dict(zip(MATERIALS, need)), **CORES}
    times = lambda f: {m: need[m] * f() for m in MATERIALS}
    made = {"half": times(lambda: 0.5), "enough": times(lambda: 1), "double": times(lambda: 2),
            "lopsided": times(lambda: 10 ** rng.uniform(-1, 1)), "nothing": times(lambda: 0)}
    all_ = {"western": own[some], "western rich": own[rich], **made}
    real = {"western": near[some], "western rich": near[rich]}
    return [{"name": k, "amounts": {m: round(v[m]) for m in MATERIALS}, "coins": round(coins(real[k])) if k in real else 0} for k, v in all_.items()], abs(near[some][0] - level), abs(near[rich][0] - level)


def extras(rng, row):
    """made up: what a page does not show"""
    open_steps = {}
    for s in SLOTS:
        ilvl = row["slots"][s][0]
        if 1675 <= ilvl < 1825:
            done = (ilvl - 1800) // 5 if ilvl >= 1800 else (ilvl - 1675) % 25 // 5
            open_steps[s] = 5 - done
    slots = rng.sample(sorted(open_steps), min(len(open_steps), rng.randint(2, 5)))
    return {
        "stones": [rng.randint(1, 8) for _ in range(4)],
        "copies": {s: rng.randint(1, min(2, open_steps[s])) for s in slots},
        "uncut": [{"side": rng.randrange(2), "base": rng.randrange(3), "rarity": rng.choices((0, 1, 2), scenarios.RARITIES)[0],
                   "effects": rng.sample(range(4), 2)} for _ in range(rng.randint(6, 30))],
    }


def targets(cp, dropped):
    above = lambda values: [min(v for v in values if v > cp)] if max(values) > cp else []
    all_ = [(f"+{p}%", cp * (1 + p / 100)) for p in (1, 2, 4, 8)]
    all_ += [("raid", v) for v in above([r[4] for r in tables["raids"]["rows"]])]
    all_ += [("reward", v) for v in above(tables["reward_combat_power_tiers"])]
    out = {}
    for name, v in all_:
        if v > 1.6 * cp:
            dropped[f"{name} over 60% above"] += 1
        elif round(v, 2) in out:
            dropped[f"{name} same as another"] += 1
        else:
            out[round(v, 2)] = name
    return [{"name": name, "cp": v} for v, name in sorted(out.items())]


def main():
    rng = random.Random(20261223)
    rows, all_saved = qualifying(), scenarios.stocks()
    saved = {k: believable(v) for k, v in all_saved.items()}
    print("saved states used", {k: f"{len(v)} of {len(all_saved[k])}" for k, v in saved.items()})
    used, picked = collections.Counter(), {}
    taken = collections.Counter()
    for role, n in WANTED:
        some = [r for r in rows if r["support"] == (role == "support")]
        picked[role] = spread(rng, some, n, used)
        print(f"{role}: {len(some)} qualify, {len(picked[role])} of {n} taken")
    held = hold(rng, picked)
    out, dropped, far = [], collections.Counter(), []
    for role in ("dps", "support"):
        for r in picked[role]:
            row = characters[r["row"]]
            own, *gaps = stocks(rng, row, r["need"], saved["test" if row["group"] in held else "dev"], taken)
            far += gaps
            out.append({"held": row["group"] in held, "character": row, "stocks": own, **extras(rng, row),
                        "targets": targets(row["cp"], dropped)})
        mine = [a for a in out[-len(picked[role]):]]
        for held_out in (False, True):
            cp = [a["character"]["cp"] for a in mine if a["held"] == held_out]
            print(f"  {'held' if held_out else 'open'}: {len(cp)}, CP {min(cp)} to {max(cp)}, {len({a['character']['group'] for a in mine if a['held'] == held_out})} rosters")
    lines = [json.dumps(a, ensure_ascii=False, separators=(",", ":")) for a in out]
    (DATA / "accounts.json").write_text("[\n" + ",\n".join(lines) + "\n]\n", encoding="utf-8", newline="\n")
    print(len(out), "accounts;", sum(len(a["targets"]) for a in out), "targets, dropped", dict(dropped))
    print(f"honing level of the Western states taken: {sum(far) / len(far):.1f} off on average, {max(far):.1f} at most, {sum(f > 2 for f in far)} of {len(far)} over 2")


if __name__ == "__main__":
    main()
