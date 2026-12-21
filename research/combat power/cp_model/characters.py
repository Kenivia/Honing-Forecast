"""
Real characters as the crate's CP model (../README.md "The CP model"): the profiles decoded by crates/market
(ignored/market/lobbies/merged.sqlite; player names, so nothing made from it is tracked), the factors of their CP, and the
`CpModel`, ark grid and skill gems the crate takes. Stats are shown with temporary buffs on, which CP leaves out, so `read`
takes them off first (`unbuffed`).

    python characters.py    reads the database again into results/profiles.pkl (after game_data.json changes too)
"""

import bisect
import collections
import json
import math
import pickle
import sqlite3
import sys
from functools import cache
from pathlib import Path

import numpy as np
import pandas as pd

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CACHE = HERE / "results/profiles.pkl"
GAME = json.loads((HERE.parent / "game_data.json").read_text(encoding="utf-8"))
GEAR = GAME["gear"]
SUPPORTS = [105, 113, 204, 602]  # paladin, valkyrie, bard, artist
MAIN = {"str": "7", "agi": "8", "int": "9"}  # main stat -> the stat that multiplies it
PIECE = {0: 5, 1: 0, 2: 2, 3: 3, 4: 4, 5: 1, 34: 6}  # worn slot -> piece of the crate
NAMES = ["helmet", "shoulders", "chest", "pants", "gloves"]
BASES = {"lower": 1590, "upper": 1675}
TOP = 25
VAMBRACE = (10500, 3500)  # its main stat and weapon power at +0
GEM_ATTACK = [0, 0, 0.05, 0.1, 0.2, 0.3, 0.45, 0.6, 0.8, 1.0, 1.2]  # base attack % of a skill gem by level
GEM_TIER = {int(k): v[0] for k, v in GAME["skill_gems"].items()}
CORE_STEPS = [10, 14, 17, 18, 19, 20]
GRADES = ["epic", "legendary", "relic", "ancient"]
# by role: the crate's core kinds by what the ancient core gives
KINDS = {
    "dps": {(150, 400, 850, 867, 883, 900): 0, (100, 250, 550, 567, 583, 600): 1, (50, 100, 350, 367, 383, 400): 2, (0, 50, 250, 267, 283, 300): 3},
    "support": {(120, 120, 900, 918, 930, 942): 4, (0, 60, 300, 310, 320, 330): 5, (60, 120, 540, 558, 576, 600): 6,
                (60, 60, 300, 300, 300, 300): 7, (0, 48, 252, 268, 284, 300): 8},
}
WEAPON_CORE = 9
VIGOR = 1.4e4  # HP is multiplied by 1 + vigor (armour quality) / this: from profiles where only vigor changed
ESTHER, ESTHER_STAGES = 113514, {8: "3100108", 10: "4100108"}  # item id // 1000 of Esther weapons; honing level -> BattlePoint's key, read off 120 of them
PETS = [0, *GAME["combat_power"]["dps"]["pet"].values()]  # additional damage of the pet, which no profile shows
STONE = {5: 1, 7: 2, 10: 3}  # nodes of a stone's negative engraving -> its level
BUFFS, BRACELET = GAME["buffs"], GAME["bracelet_weapon"]
# What characters have without any buff, read off the profiles: HP %, flat HP and vitality that come from no worn piece.
# They tell which buff is on where the stats alone could be several
HP_PCT = 1.21
ROSTER_HP, ROSTER_VITALITY = (8000, 13050), 30600
# main stat, HP and vitality of the foods most worn, the likeliest first
FOODS = [(6000, 12000, 0), (6000, 0, 4500), (6000, 0, 0), (3000, 0, 0), (1000, 0, 0)]


def read():
    """every profile and its rows, by `pid`"""
    db = sqlite3.connect(f"file:{(ROOT / 'ignored/market/lobbies/merged.sqlite').as_posix()}?mode=ro", uri=True)
    key = ["region", "machine", "ms", "name"]
    p = pd.read_sql(f"select * from build join (select {','.join(key)}, ilvl, cp from profile where ilvl >= 1700 and cp > 0) using ({','.join(key)})", db)
    p = p.drop_duplicates(key).reset_index(drop=True)
    p.index.name = "pid"
    stats = p["stats"].map(json.loads)
    main = p[list(MAIN)].idxmax(axis=1)
    p["main"] = p[list(MAIN)].max(axis=1)
    p["main_pct"] = [s.get(MAIN[m], 10000) / 1e4 for s, m in zip(stats, main)]
    for name, stat, base in [("wp_pct", "152", 1e4), ("hp_pct", "29", 1e4), ("flat", "114", 0), ("attack_bp", "150", 0), ("vigor", "137", 0),
                             ("all_main", "11", 0), ("healing", "41", 0)]:
        p[name] = [s.get(stat, base) / (base or 1) for s in stats]
    ids = p.reset_index()[["pid", *key]]
    out = {"p": p.drop(columns=["stats", "others"])}
    for t in ("engraving", "line", "card", "core", "astrogem", "gem", "piece"):
        out[t] = pd.read_sql(f"select * from {t}", db).merge(ids, on=key).drop(columns=key)
    needed = {n for c in GAME["cores"] for g in c["grades"].values() for n in g["nodes"] if n}
    out["node"] = pd.read_sql(f"select {','.join(key)}, node from node where node in ({','.join(map(str, needed))})", db).merge(ids, on=key).drop(columns=key)
    accessory = pd.read_sql("select * from accessory", db).merge(ids, on=key).groupby("pid").vit.sum()
    out["p"]["accessory_vitality"] = accessory.reindex(p.index).fillna(0)
    stone = pd.read_sql("select * from stone", db).merge(ids, on=key)
    out["engraving"] = pd.concat([out["engraving"], negative(stone.pid, stone.e3, stone.n3)], ignore_index=True)
    out["p"] = unbuffed(out)
    return out


def negative(pid, engraving, nodes):
    """the rows of `engraving` for the negative engravings of stones; the table keys them by level, so 4 less (see `factors`)"""
    at = [(i, 1000 + e % 1000, STONE[max(k for k in STONE if k <= n)] - 4) for i, e, n in zip(pid, engraving, nodes) if n >= min(STONE)]
    return pd.DataFrame(at, columns=["pid", "engraving", "level"])


@cache
def stat_at(piece, what, tier, adv, level):
    if piece == 6:
        return GEAR["vambrace"][what][level] + (VAMBRACE[1] if what == "weapon_power" else 0)
    return by_level(piece, what, tier, adv)[level]


def worn(data):
    """weapon power and vitality of the worn pieces, by character; none for gear not all on the two T4 tables"""
    r = data["piece"][data["piece"].slot.isin(list(PIECE))]
    r = r.assign(piece=r.slot.map(PIECE)).drop_duplicates(["pid", "piece"])
    level, adv = (r.pivot(index="pid", columns="piece", values=v).reindex(columns=range(7)) for v in ("honing", "adv"))
    out = {}
    for (pid, *n), (_, *a) in zip(level.itertuples(), adv.fillna(0).astype(int).itertuples()):
        if not max(n[:6]) <= TOP or (tier := tiers(data["p"].loc[pid], n[:6], a[:6])) is None:
            continue
        on = range(7 if n[6] == n[6] else 6)
        out[pid] = [sum(stat_at(i, what, [*tier, None][i], a[i], int(n[i])) for i in on if (i >= 5 if what == "weapon_power" else i != 5)) for what in ("weapon_power", "vitality")]
    return pd.DataFrame.from_dict(out, orient="index", columns=["weapon_power", "vitality"])


@cache
def weapon_buffs(over, options):
    """(feast, bracelet buff, snack) whose weapon power adds up to this; None if none do"""
    feasts = [0, *sorted({f["weapon_power"] for f in BUFFS["feasts"] if "weapon_power" in f})]
    snacks = [0, *(x["weapon_power"] for x in BUFFS["snacks"] if x.get("weapon_power", 0) > 100)]
    running = [0, *(one * n for one, most in options for n in range(1, most + 1))]
    found = [(bool(b) + bool(s), f, b, s) for f in feasts for b in running for s in snacks if abs(f + b + s - over) <= 3]
    return min(found)[1:] if found else None


def hp_buffs(flat, vitality, food, feast_on, hot):
    """(flat HP, vitality) of the food and the HP feast that leave a character with the roster HP and vitality people have"""
    foods = [(f.get("hp", 0), f.get("vitality", 0)) for f in BUFFS["foods"] if f["main_stat"] == food] or [(0, 0)]
    rank = {x: i for i, x in enumerate((h, v) for m, h, v in FOODS if m == food)}
    foods.sort(key=lambda x: (rank.get(x, 99), -x[1]))
    # the weaker HP feasts are not eaten any more
    most_hp = max(f.get("hp", 0) for f in BUFFS["feasts"])
    feasts = [0] if feast_on else [most_hp] if hot else [0, most_hp]
    for low, most in ((ROSTER_HP[0], ROSTER_VITALITY), (-50, math.inf)):
        for hp, vit in foods:
            for feast in feasts:
                if low <= flat - hp - feast <= ROSTER_HP[1] and vitality - vit <= most:
                    return hp + feast, vit
    return foods[0][0] + feasts[-1], foods[0][1]


def unbuffed(data):
    """`p` with main stat, weapon power, vitality and HP as they are without food, feasts and what a bracelet gives in combat
    (column `buffs`: what was on, as main stat of the food, weapon power of the feast, the bracelet and the snack, flat HP; None
    if `weapon_over`, the weapon power over what is worn, is nothing known)"""
    p, gear, l = data["p"].copy(), worn(data), data["line"]
    lines = l[l.kind == 2].pivot_table(index="pid", columns="stat", values="value", aggfunc="sum").reindex(p.index)
    lines = {s: (lines[s] if s in lines else pd.Series(0.0, p.index)).fillna(0) for s in (6, 11, 27, 41, 151)}
    cores = {c["id"] // 10 for c in GAME["cores"] if any("weapon_power" in g for g in c["grades"].values())}
    core = {pid: weapon_core(g)[0] for pid, g in data["core"][data["core"]["item"].floordiv(10).isin(cores)].groupby("pid")}
    flat, running = collections.Counter(), collections.defaultdict(tuple)
    for r in l[(l.slot == 26) & l.kind.isin((3, 4))].itertuples():
        if option := BRACELET[str(r.kind)].get(str(r.stat)):
            flat[r.pid] += option["weapon_power"]
            running[r.pid] += (tuple(option["running"]),) if option["running"] else ()
    food = (p.all_main - lines[11]).clip(lower=0)
    per = p["class"].map({int(k): v for k, v in GAME["hp_per_vitality"].items()})
    out = []
    for r in p.assign(food=food, per=per, line_hp=lines[27], line_wp=lines[151], line_heal=lines[41], line_vit=lines[6], **gear.reindex(p.index).add_prefix("gear_")).itertuples():
        on, over = (0, 0, 0), 0
        if r.gear_weapon_power == r.gear_weapon_power:
            over = round(r.weapon_power / r.wp_pct - r.gear_weapon_power - r.line_wp - flat[r.Index] - core.get(r.Index, 0))
            on = weapon_buffs(over, running[r.Index])
        feast, _, snack = on or (0, 0, 0)
        hp, vitality, pct, off = r.hp, r.vit, r.hp_pct, 0
        if r[p.columns.get_loc("class") + 1] in SUPPORTS:
            healing = r.healing - r.line_heal - 1000 * bool(snack)
            gives = max((f["vitality"] for f in BUFFS["feasts"] if feast and f.get("weapon_power") == feast and "vitality" in f and healing >= f["healing"]), default=0)
            hot, times = pct > HP_PCT, 1 + r.vigor / VIGOR
            own = r.hp / (times * pct) - r.vit * r.per
            own_vitality = r.vit - r.line_vit - r.accessory_vitality - (r.gear_vitality if r.gear_vitality == r.gear_vitality else 0)
            off, more = hp_buffs(own - r.line_hp, own_vitality - gives, r.food, bool(feast), hot)
            vitality, pct = r.vit - gives - more, pct - 0.1 * hot
            hp = (vitality * r.per + own - off) * times * pct
        out.append((r.main - r.food * r.main_pct, r.weapon_power - sum(on or ()) * r.wp_pct, vitality, hp, pct, on and (int(r.food), *on, off), over))
    p[["main", "weapon_power", "vit", "hp", "hp_pct"]] = np.array([x[:5] for x in out], float)
    p["buffs"] = [x[5] for x in out]
    p["weapon_over"] = [x[6] for x in out]
    return p


def load():
    if not CACHE.exists():
        CACHE.write_bytes(pickle.dumps(read()))
    return pickle.loads(CACHE.read_bytes())


def subset(data, pids):
    return {t: d.loc[d.index.isin(pids)] if t == "p" else d[d.pid.isin(pids)] for t, d in data.items()}


def factors(data, role):
    """ln of each CP factor, by character: of the attack part (all of a DPS's CP) and of a support's HP part"""
    g, p = GAME["combat_power"][role], data["p"]
    attack, hp = {}, {}

    def two(name, a, b):
        return g.get(name, {}).get(str(a), {}).get(str(b), 0)

    def total(d, bp):
        return pd.Series(np.log1p(np.asarray(bp, float) / 1e4), d.pid.values).groupby(level=0).sum().reindex(p.index).fillna(0)

    def ln(bp):
        return np.log1p(bp.fillna(0) / 1e4)

    attack["level"] = ln(p.level.astype(str).map(g["level"]))
    weapon = data["piece"][data["piece"].slot == 0].drop_duplicates("pid").set_index("pid")
    esther = weapon[weapon["item"] // 1000 == ESTHER].honing.map(lambda n: two("esther", 8, next((v for k, v in reversed(ESTHER_STAGES.items()) if n >= k), 0)))
    attack["esther"] = ln(esther.reindex(p.index).astype(float))
    if "weapon_quality" in g:
        attack["quality"] = ln(weapon.quality.reindex(p.index).map(lambda q: g["weapon_quality"].get(str(int(q)), 0) if q == q else 0))
    # 40 of the evolution points come with the system and don't count
    attack["evolution"] = ln(g["evolution_point"] * (p.evo_spent - 40).clip(lower=0))
    attack["enlightenment"] = ln(g["enlightenment_point"] * p.enl_spent.clip(upper=100))
    attack["leap"] = ln(g["leap_point"] * p.leap_spent)
    attack["karma"] = ln(g["karma_evolution_rank"] * p.evo_rank) + ln(g.get("karma_leap_level", 0) * p.leap_karma)
    e = data["engraving"].drop_duplicates(["pid", "engraving"])
    for out, name in ((attack, "engraving"), (hp, "engraving_hp")):
        out["engraving"] = total(e, [two(name, a, b + 4) for a, b in zip(e.engraving, e.level)])

    # an accessory or bracelet line: a stat (table row and key by line kind) per 1%, or an option
    def line(where, kind, stat, value):
        row = {2: (1, stat), 54: (2, 0), 59: (3, 0)}.get(kind)
        return (two(f"{where}_stat", *row) * value / 1e4 if row else 0) or two(f"{where}_option", kind, stat)

    def line_hp(where, kind, stat, value):
        if where == "bracelet":
            return two("bracelet_option_hp", kind, stat)
        return two("accessory_stat_hp", kind - 48, 0) * value / 1e4 if kind in (50, 51) else 0

    for where, l in (("bracelet", data["line"][data["line"].slot == 26]), ("accessory", data["line"][data["line"].slot != 26])):
        rows = list(zip(l.kind, l.stat, l.value))
        attack[where] = total(l, [line(where, *r) for r in rows])
        hp[where] = total(l, [line_hp(where, *r) for r in rows])
    z = data["gem"]
    attack["gems"] = total(z, [two("skill_gem", GEM_TIER.get(i, 4), min(l, 10)) for i, l in zip(z["item"], z.level)])
    attack["stats"] = ln(next(iter(g["combat_stat"].values())) * (p.spec + p.swift + (p.crit if role == "dps" else 0)))
    cores = {c["id"] // 10: c["grades"] for c in GAME["cores"]}
    c, node = data["core"], set(zip(data["node"].pid, data["node"].node))
    grades = [cores.get(i // 10, {}).get(GRADES[i % 10 - 3], {}) for i in c["item"]]

    # the last option reached whose ark passive node the character has
    def core(pid, grade, points, name):
        return next((grade[name][i] for i in reversed(range(len(grade.get(name, [])))) if points >= grade["points"][i] and (not grade["nodes"][i] or (pid, grade["nodes"][i]) in node)), 0)

    for out, name in ((attack, role), (hp, "support_hp")):
        out["cores"] = total(c, [core(*x, name) for x in zip(c.pid, grades, c.points)])
    a = data["astrogem"][data["astrogem"].active == 1]
    n = pd.concat([a[["pid", "e1", "l1"]].set_axis(["pid", "e", "l"], axis=1), a[["pid", "e2", "l2"]].set_axis(["pid", "e", "l"], axis=1)])
    n = n.groupby(["pid", "e"]).l.sum().reset_index()
    nodes = {int(k): v[role] for k, v in GAME["gem_nodes"].items() if role in v}
    attack["nodes"] = total(n, [nodes[e][min(int(l), 120) - 1] if e in nodes and l else 0 for e, l in zip(n.e, n.l)])
    if role == "dps":
        orb = {int(k): v for k, v in g["orb"].items()}
        attack["orb"] = ln(pd.Series([orb[i][0] + orb[i][1] / 100 * x / 1e6 if i in orb else 0 for i, x in zip(p.orb, p.paradise.fillna(0))], p.index))
    else:
        hp["orb"] = ln(p.orb.map({int(k): v for k, v in g["orb_hp"].items()}))
    attack["cards"] = cards(data["card"], g["card_set"]).reindex(p.index).fillna(0)
    return pd.DataFrame(attack), pd.DataFrame(hp, index=p.index).fillna(0)


def cards(rows, worth):
    sets = [(s["cards"], s["ranks"], worth[i]) for i, s in GAME["card_sets"].items() if i in worth]
    seen = {}

    def one(mine):
        if mine not in seen:
            out = 0.0
            for members, ranks, bp in sets:
                levels = [level for card, level in mine if card in members]
                have = [bp.get(r, 0) for r, (count, awakening) in ranks.items() if len(levels) >= count and sum(levels) >= awakening]
                out += np.log1p(max(have, default=0) / 1e4)
            seen[mine] = out
        return seen[mine]

    return rows.groupby("pid")[["card", "level"]].apply(lambda d: one(tuple(sorted(zip(d.card, d.level)))))


def base_attack(p):
    return (np.sqrt(p.main * p.weapon_power / 6) + p.flat) * (1 + p.attack_bp / 1e4)


def cp(data):
    """Every character's CP by the two formulas, its role by the one that fits (empty: neither), how far off that is, and the
    pet's bonus that makes a DPS's closest (its `dps` is without)"""
    p = data["p"]
    dps, support = GAME["combat_power"]["dps"], GAME["combat_power"]["support"]
    a, _ = factors(data, "dps")
    b, h = factors(data, "support")
    out = pd.DataFrame(index=p.index)
    out["dps"] = dps["base"] * base_attack(p) / 1e6 * np.exp(a.sum(axis=1))
    out["attack"] = support["base"] * base_attack(p) / 1e6 * np.exp(b.sum(axis=1))
    out["support"] = out.attack + support["base_hp"] / 1e4 * np.exp(h.sum(axis=1)) * p.hp
    pets = pd.DataFrame({pet: out.dps * (1 + pet / 1e4) / p.cp - 1 for pet in PETS})
    out["pet"] = pets.abs().idxmin(axis=1)
    off = pets.abs().min(axis=1)
    is_support = p["class"].isin(SUPPORTS) & ((out.support / p.cp - 1).abs() < off)
    out["off"] = np.where(is_support, out.support / p.cp - 1, out.dps * (1 + out.pet / 1e4) / p.cp - 1)
    out["role"] = np.where(out.off.abs() > 0.02, "", np.where(is_support, "support", "dps"))
    return out, {"dps": a, "support": b}


def by_level(piece, what, tier, adv):
    """a worn piece's stat by normal honing level: its item level's, and 2% more of it from advanced honing 30, 5% from 40"""
    table = GEAR[tier][what] if piece == 5 else GEAR[tier][what][NAMES[piece]]
    more = 1.05 if adv >= 40 else 1.02 if adv >= 30 else 1
    return np.array([table[str(BASES[tier] + 5 * n + adv)] for n in range(TOP + 1)], float) * more


def tiers(p, honing, adv):
    """the tier of each piece, None if they don't make the item level"""
    # only the lower tier has advanced honing; without any, the item level tells
    for guess in ("upper", "lower"):
        out = ["lower" if a else guess for a in adv]
        if abs(sum(BASES[t] + 5 * n + a for t, n, a in zip(out, honing, adv)) / 6 - p.ilvl) < 0.02:
            return out


def per_vitality(p):
    """HP of a point of vitality"""
    return GAME["hp_per_vitality"][str(p["class"])] * (1 + p.vigor / VIGOR) * p.hp_pct


def advanced(p, piece, honing, adv, to):
    """(piece, main stat or weapon power, HP) that advanced honing of a piece adds, for `CpModel::advanced`"""
    more = lambda what: by_level(piece, what, "lower", to)[honing] - by_level(piece, what, "lower", adv)[honing]
    if piece == 5:
        return piece, p.wp_pct * more("weapon_power"), 0.0
    return piece, p.main_pct * more("main_stat"), per_vitality(p) * more("vitality")


def weapon_core(cores):
    """the weapon power and percentage the Chaos Star core "Weapon" gives"""
    families = {c["id"] // 10: c["grades"] for c in GAME["cores"]}
    for r in cores.itertuples():
        values = families.get(r.item // 10, {}).get(GRADES[r.item % 10 - 3], {}).get("weapon_power")
        if values and r.points >= 10:
            flat, bp = values[min(bisect.bisect(CORE_STEPS, r.points), len(values)) - 1]
            return flat, bp / 1e4
    return 0, 0


def model(p, pieces, cores, score):
    """The crate's CpModel of a character (its rows of `p`, `piece`, `core` and `cp`). None: gear that is not all honed on the two
    T4 tables."""
    worn = {PIECE[r.slot]: r for r in pieces.itertuples() if r.slot in PIECE}
    six = [worn.get(i) for i in range(6)]
    if None in six:
        return None
    advs = [int(r.adv) if r.adv == r.adv else 0 for r in six]
    start = [int(r.honing) for r in six] + [int(worn[6].honing) if 6 in worn else 0]
    tier = tiers(p, start, advs)
    if tier is None or max(start) > TOP:
        return None
    v = {k: np.array(x, float) for k, x in GEAR["vambrace"].items()}
    ms = [p.main_pct * by_level(i, "main_stat", tier[i], advs[i]) for i in range(5)]
    wp = p.wp_pct * by_level(5, "weapon_power", tier[5], advs[5])
    v_ms, v_wp = p.main_pct * (VAMBRACE[0] + v["main_stat"]), p.wp_pct * (VAMBRACE[1] + v["weapon_power"])
    on, l = 6 in worn, start[6]
    core_flat, core_pct = weapon_core(cores)
    breaks = min(3, max(0, l // 5 - 1)) if on else 0
    out = {
        "start": start, "main_stat": [list(x) for x in ms], "weapon_power": list(wp),
        "main_stat_other": p.main - sum(x[n] for x, n in zip(ms, start)) - on * v_ms[l],
        "weapon_power_other": p.weapon_power - wp[start[5]] - on * v_wp[l],
        "weapon": [p.weapon_power / p.wp_pct - core_flat, p.wp_pct - core_pct],
        "attack_other": 0.0 if on else p.attack_bp / 100,
        "vambrace": on and {"main_stat": list(v_ms), "weapon_power": list(v_wp), "flat": list(v["flat"]), "attack_other": p.attack_bp / 100 - breaks} or None,
    }
    if score.role == "support":
        per = per_vitality(p)
        hp = [per * by_level(i, "vitality", tier[i], advs[i]) for i in range(5)]
        hp_v = per * v["vitality"] * on
        out["support"] = {
            "share": score.attack / score.support, "hp": [list(x) for x in hp], "hp_vambrace": list(hp_v),
            "hp_other": p.hp - sum(x[n] for x, n in zip(hp, start)) - hp_v[l],
        }
    return out


def grid(cores, astrogems, role):
    """((grade, kind) of the six cores, order then chaos; the gems on each side). None: a core the crate doesn't know."""
    families = {c["id"] // 10: c["grades"]["ancient"] for c in GAME["cores"]}
    kinds = [[], []]
    for r in cores.sort_values("slot").itertuples():
        mine = families.get(r.item // 10, {})
        kind = WEAPON_CORE if "weapon_power" in mine else KINDS[role].get(tuple(mine.get(role, ())))
        if kind is None:
            return None
        kinds[r.chaos].append([r.item % 10 - 3, kind])
    if [len(k) for k in kinds] != [3, 3]:
        return None
    first = 2001 if role == "dps" else 2011
    side, gems = cores.set_index("slot").chaos, [[], []]
    for r in astrogems[astrogems.active == 1].itertuples():
        st = [0, 0, 0]
        for e, l in ((r.e1, r.l1), (r.e2, r.l2)):
            if first <= e < first + 3:
                st[int(e) - first] += int(l)
        gems[side[r.core]].append({"req": int(r.cost - r.efficiency), "pt": int(r.points), "st": st})
    return kinds[0] + kinds[1], gems


def skill_gems(rows):
    """the tier 4 ones"""
    return [{"level": int(min(r.level, 10)), "damage": bool(r.damage), "bound": bool(r.bound)} for r in rows.itertuples() if GEM_TIER.get(r.item, 4) == 4]


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    CACHE.parent.mkdir(exist_ok=True)
    CACHE.unlink(missing_ok=True)
    print({t: len(d) for t, d in load().items()})
