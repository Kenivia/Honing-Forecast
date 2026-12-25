"""
Writes the game data a combat power model needs, from the game's tables: the combat power coefficients (BattlePoint) of
DPS and supports, the cores, the astrogems and their processing and fusion, gear stats by item level, the card sets, each
class's HP per vitality, and the buffs a character's stats can hold that combat power leaves out. Run after
scanner_setup/game_files/extract.py.

    python scripts/game_files/combat_power.py
"""

import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scanner_setup/game_files"))
from game import ROOT, table, text

OUT = ROOT / "research/experiments/combat power/game_data.json"
AXES = {1: "dps", 2: "support"}  # BattlePoint.PrimaryKey
# BattlePoint.Type, by how its row holds the value. Basis points of combat power, but for the bases; those of a stat line are
# per 1% of the stat, the points' and combat stats' per point, an orb's [B, C] is B + C/100 per million Paradise points.
# A support's "hp" ones multiply its HP part, the rest its attack part (research/experiments/combat power/README.md, "The CP model").
# Left out: 12, 13, 14, 25 (systems removed from the game), 24 (no values); 29-31 are in cores and gem_nodes
SCALARS = {
    1: "base", 2: "base_hp", 5: "evolution_point", 6: "enlightenment_point", 7: "leap_point", 8: "karma_evolution_rank",
    9: "karma_leap_level",
}
BY_KEY = {3: "level", 4: "weapon_quality", 26: "combat_stat", 28: "pet", 34: "orb_hp"}
BY_TWO_KEYS = {
    10: "engraving", 11: "engraving_hp", 15: "accessory_stat", 16: "accessory_stat_hp", 17: "accessory_option",
    19: "bracelet_stat", 20: "bracelet_option", 21: "bracelet_option_hp", 22: "skill_gem", 23: "esther", 27: "card_set",
}
CORE_GRADES = ["epic", "legendary", "relic", "ancient"]
GEM_GRADES = {1: "uncommon", 2: "rare", 3: "epic", 4: "legendary", 5: "relic", 6: "ancient"}
# ArkGridGemPotential.Type; ValueA picks the effect (0 first, 1 second), ValueB is the change
OUTCOMES = {0: "nothing", 2: "willpower", 3: "order", 4: "effect", 5: "change_effect", 6: "cost", 7: "reroll"}
MONEY = {1: "silver", 2: "gold"}
GEAR_SETS = {"lower": 11159000, "upper": 12159000}  # weapon LevelOptionId; armour is +11..15 (str), +21..25 (dex), +31..35 (int)
# SkillBuff.UniqueGroup: one of each can be on
FEAST, FOOD, SNACK = 80002, 80000, 80001
BUFF_STATS = {151: "weapon_power", 11: "main_stat", 6: "vitality", 27: "hp", 29: "hp_pct", 41: "healing"}
VAMBRACE = 11675026  # QualityOptionId of every Serca vambrace
ARMOUR = {1: "helmet", 2: "chest", 3: "pants", 4: "gloves", 5: "shoulders"}


def rows(name, sql=""):
    return table(name).execute(f"select * from {name} {sql}").fetchall()


def battle_point(kind):
    out = {}
    for r in rows("BattlePoint", f"where Type = {kind}"):
        out.setdefault((AXES[r["PrimaryKey"]], r["ValueA"]), {})[r["ValueB"]] = r["ValueC"]
    return out


def factors():
    out = {axis: {} for axis in AXES.values()}
    for r in rows("BattlePoint", "order by PrimaryKey, SecondaryKey"):
        mine, kind, a, b = out[AXES[r["PrimaryKey"]]], r["Type"], r["ValueA"], r["ValueB"]
        if kind in SCALARS:
            mine[SCALARS[kind]] = a
        elif kind in BY_KEY:
            mine.setdefault(BY_KEY[kind], {})[a] = b
        elif kind in BY_TWO_KEYS:
            mine.setdefault(BY_TWO_KEYS[kind], {}).setdefault(a, {})[b] = r["ValueC"]
        elif kind == 33:
            mine.setdefault("orb", {})[a] = [b, r["ValueC"]]
    return out


def cores():
    bp, hp = battle_point(29), battle_point(30)
    options = {r["PrimaryKey"]: r for r in rows("ArkGridCoreOption")}
    groups = {}
    for r in rows("ArkGridCore", "order by GroupId, Grade"):
        points = [r[f"ReqOptionPoint{i}"] for i in range(1, 7) if r[f"Option{i}"]]
        grade = {"willpower": r["GemSlotPoint"], "points": points}
        # the ark passive node each option needs, or it does nothing (0: none)
        grade["nodes"] = [options[r[f"Option{i}"]]["IncludeEffectNodeId"] for i in range(1, len(points) + 1)]
        for axis in AXES.values():
            values = bp.get((axis, r["PrimaryKey"]))
            if values:
                grade[axis] = [values[i + 1] for i in range(len(points))]
        if values := hp.get(("support", r["PrimaryKey"])):
            grade["support_hp"] = [values[i + 1] for i in range(len(points))]
        # weapon power and its 0.01%, which move base attack instead
        adds = [[sum(options[r[f"Option{i}"]][f"AddonOptionValue{k}"] for k in (0, 1) if options[r[f"Option{i}"]][f"AddonOptionStat{k}"] == stat)
                 for stat in (151, 152)] for i in range(1, len(points) + 1)]
        if any(map(any, adds)):
            grade["weapon_power"] = [[sum(x) for x in zip(*adds[:i + 1])] for i in range(len(points))]
        group = groups.setdefault(r["GroupId"], {
            "id": r["GroupId"],
            "name": text(r["CoreBookString"]),
            "slot": r["CoreBookCategoryString"].removeprefix("sys.arkgrid.core_"),
            "class": r["PCClass"],
            "grades": {},
        })
        group["grades"][CORE_GRADES[r["Grade"]]] = grade
    return list(groups.values())


def gem_nodes():
    bp = battle_point(31)
    nodes = {}
    for r in rows("ArkGridGemOption", "order by PrimaryKey, SecondaryKey"):
        node = nodes.setdefault(r["PrimaryKey"], {"name": text(r["Desc"]), "value": []})
        node["value"].append(r["AddonValue"] or r["AddonValueOverWrite"])  # 0.01% per level
    for (axis, option), values in bp.items():
        nodes[option][axis] = [values[level] for level in sorted(values)]  # basis points of combat power at levels 1..120
    return nodes


def gems():
    groups = {}
    for r in rows("ArkGridGemOptionGroup"):
        groups.setdefault(r["PrimaryKey"], []).append({"option": r["OptionId"], "first": r["FirstPickUpRatio"], "weight": r["PickupRatio"]})
    out = []
    for r in rows("ArkGridGem"):
        out.append({
            "id": r["PrimaryKey"],
            "side": ["order", "chaos"][r["Attr"]],
            "cost": r["BaseGemPoint"],
            "options": groups[r["OptionGroupId"]],
            "event": r["ClassifyType"] != 0,
        })
    return out


def processing():
    potentials = {r["PrimaryKey"]: r for r in rows("ArkGridGemPotential")}
    outcomes = {}
    for r in rows("ArkGridGemPotentialGroup", "order by PrimaryKey, SecondaryKey"):
        p = potentials[r["PotentialId"]]
        outcomes.setdefault(r["PrimaryKey"], []).append(
            {"kind": OUTCOMES[p["Type"]], "which": p["ValueA"], "change": p["ValueB"], "weight": r["PickupRatio"]}
        )
    items = []
    for r in rows("ArkGridGemProcess", "order by PrimaryKey"):
        items.append({
            "item": r["PrimaryKey"],
            "name": text(table("Item").execute("select Name from Item where PrimaryKey = ?", (r["PrimaryKey"],)).fetchone()[0]),
            "turns": r["ProcessCount"],
            "rerolls": r["PotentialRerollCount"],
            "extra_rerolls": r["PotentialExtraRerollCount"],
            "resets": r["ResetCount"],
            "cost": {MONEY[r["ProcessCostType"]]: r["ProcessCostAmount"]},
            "cost_ratio": [r["MinProcessCostAddendRatio"] / 1e4, r["MaxProcessCostAddendRatio"] / 1e4],
            "outcomes": r["PotentialGroupId"],
        })
    return {"items": items, "outcomes": outcomes}


def fusion():
    def table_of(name, counts, grades):
        out = {}
        for r in rows(name):
            key = "".join(g[0].upper() * r[c] for c, g in zip(counts, grades))
            out.setdefault(key, {})[GEM_GRADES[r["ResultGrade"]]] = r["PickupRatio"] / 1e4
        return out

    points = {}
    for r in rows("ArkGridGemFusionLevelPointTable"):
        points.setdefault(GEM_GRADES[r["PrimaryKey"]], {})[r["OptionLevelPoint"]] = r["PickupRatio"] / 1e4
    return {
        "processed": table_of("ArkGridGemFusionTable", ["LegendCount", "RelicCount", "AncientCount"], ["legendary", "relic", "ancient"]),
        "unprocessed": table_of("ArkGridGemMaterialFusionTable", ["UncommonCount", "RareCount", "EpicCount"], ["uncommon", "rare", "epic"]),
        "points": points,
    }


def gear():
    def by_level(option, column):
        return {r["SecondaryKey"]: r[column] for r in rows("ItemLevelOption", f"where PrimaryKey = {option} order by SecondaryKey")}

    out = {}
    for name, weapon in GEAR_SETS.items():
        out[name] = {"weapon_power": by_level(weapon, "MaxDam")}
        out[name]["main_stat"] = {piece: by_level(weapon + 10 + i, "Str") for i, piece in ARMOUR.items()}
        out[name]["vitality"] = {piece: by_level(weapon + 10 + i, "Con") for i, piece in ARMOUR.items()}
    levels = rows("ItemQualityOption", f"where PrimaryKey = {VAMBRACE} order by SecondaryKey")
    # main stat and weapon power on top of the piece's own 10,500 and 3,500, and flat base attack, by honing level
    out["vambrace"] = {k: [r[c] for r in levels] for k, c in (("main_stat", "Agi"), ("weapon_power", "MaxDam"), ("flat", "BaseDamageAddend"), ("vitality", "Con"))}
    return out


def card_sets():
    """card set -> its cards and, by rank, how many of them and how much awakening it takes"""
    worth = {key for _, key in battle_point(27)}
    out = {}
    for r in map(dict, rows("SeasonCardBook", "where BookType = 2 order by PrimaryKey, SecondaryKey")):
        if r["PrimaryKey"] in worth:
            cards = [v for k, v in r.items() if k.startswith("MemberCardId") and v]
            mine = out.setdefault(r["PrimaryKey"], {"cards": cards, "ranks": {}})
            mine["ranks"][r["SecondaryKey"]] = [r["CardCount"], r["AwakeningLevelSum"] or 0]
    return out


def skill_gems():
    """gem item -> its tier and level"""
    out = {}
    for r in rows("Item", "where PrimaryKey between 65010000 and 65099999"):
        if level := re.search(r"(?:Lv\.|Level) (\d+)", text(r["Name"])):
            out[r["PrimaryKey"]] = [r["Tier"], int(level[1])]
    return out


def buff_stats(r):
    stats = [(r[f"PassiveOptionKeyStat{i}"], r[f"PassiveOptionValue{i}"]) for i in range(4) if r[f"PassiveOptionType{i}"] == 2]
    return {BUFF_STATS[k]: v for k, v in stats if k in BUFF_STATS}


def buffs():
    """the different feasts, foods and snacks, by what they give of the stats combat power reads"""
    out = {}
    for name, group in (("feasts", FEAST), ("foods", FOOD), ("snacks", SNACK)):
        found = [buff_stats(r) for r in rows("SkillBuff", f"where UniqueGroup = {group} order by PrimaryKey")]
        # the foods of old tiers give one main stat a few hundred
        found = [x for x in found if ("main_stat" in x if group == FOOD else x.keys() - {"healing"})]
        out[name] = [dict(x) for x in dict.fromkeys(tuple(x.items()) for x in found)]
    return out


def bracelet_weapon():
    """bracelet option, by line kind -> its weapon power, and that of its buff in combat: a stack's and the most stacks"""
    running = {r["PrimaryKey"]: [x["weapon_power"], max(1, r["Overlap"])] for r in rows("SkillBuff") if "weapon_power" in (x := buff_stats(r))}
    out = {"3": {}, "4": {}}
    worn = {(a, b) for (_, a), more in battle_point(20).items() for b in more}
    for r in rows("Ability"):
        if (3, r["PrimaryKey"]) in worn:
            options = [(r[f"OptionType0{i}"], r[f"OptionKeyStat0{i}"], r[f"OptionKeyIndex0{i}"], r[f"OptionValue0{i}"]) for i in range(3)]
            flat = sum(v for t, stat, _, v in options if (t, stat) == (2, 151))
            buff = next((running[i] for t, _, i, _ in options if t == 4 and i in running), None)
            if flat or buff:
                out["3"][r["PrimaryKey"]] = {"weapon_power": flat, "running": buff}
    out["4"] = {b: {"weapon_power": 0, "running": running[b]} for a, b in sorted(worn) if a == 4 and b in running}
    return out


def main():
    base = {AXES[r["PrimaryKey"]]: r["ValueA"] for r in rows("BattlePoint", "where Type = 1")}
    data = {
        "combat_power_base": base,
        "combat_power": factors(),
        "cores": cores(),
        "gem_nodes": gem_nodes(),
        "gems": gems(),
        "processing": processing(),
        "fusion": fusion(),
        "gear": gear(),
        "card_sets": card_sets(),
        "skill_gems": skill_gems(),
        "buffs": buffs(),
        "bracelet_weapon": bracelet_weapon(),
        "hp_per_vitality": {r["PrimaryKey"]: r["MaxHpCon"] for r in rows("PC", "where Released = 1")},
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(data, indent=1, ensure_ascii=False), encoding="utf-8", newline="\n")
    print(f"wrote {OUT}: {len(data['cores'])} cores, {len(data['gems'])} gems, {len(data['processing']['items'])} processed items")


if __name__ == "__main__":
    main()
