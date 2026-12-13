"""
Writes the game data a combat power model needs, from the game's tables: the combat power coefficients of the ark grid
(BattlePoint), the cores, the astrogems and their processing and fusion, and gear stats by item level. Run after
scanner_setup/game_files/extract.py.

    python scripts/game_files/combat_power.py
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scanner_setup/game_files"))
from game import ROOT, table, text

OUT = ROOT / "research/combat power/game_data.json"
AXES = {1: "dps", 2: "support"}  # BattlePoint.PrimaryKey
CORE_GRADES = ["epic", "legendary", "relic", "ancient"]
GEM_GRADES = {1: "uncommon", 2: "rare", 3: "epic", 4: "legendary", 5: "relic", 6: "ancient"}
# ArkGridGemPotential.Type; ValueA picks the effect (0 first, 1 second), ValueB is the change
OUTCOMES = {0: "nothing", 2: "willpower", 3: "order", 4: "effect", 5: "change_effect", 6: "cost", 7: "reroll"}
MONEY = {1: "silver", 2: "gold"}
GEAR_SETS = {"lower": 11159000, "upper": 12159000}  # weapon LevelOptionId; armour is +11..15 (str), +21..25 (dex), +31..35 (int)
VAMBRACE = 11675026  # QualityOptionId of every Serca vambrace
ARMOUR = {1: "helmet", 2: "chest", 3: "pants", 4: "gloves", 5: "shoulders"}


def rows(name, sql=""):
    return table(name).execute(f"select * from {name} {sql}").fetchall()


def battle_point(kind):
    out = {}
    for r in rows("BattlePoint", f"where Type = {kind}"):
        out.setdefault((AXES[r["PrimaryKey"]], r["ValueA"]), {})[r["ValueB"]] = r["ValueC"]
    return out


def cores():
    bp = battle_point(29) | battle_point(30)
    groups = {}
    for r in rows("ArkGridCore", "order by GroupId, Grade"):
        points = [r[f"ReqOptionPoint{i}"] for i in range(1, 7) if r[f"Option{i}"]]
        grade = {"willpower": r["GemSlotPoint"], "points": points}
        for axis in AXES.values():
            values = bp.get((axis, r["PrimaryKey"]))
            if values:
                grade[axis] = [values[i + 1] for i in range(len(points))]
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
    levels = rows("ItemQualityOption", f"where PrimaryKey = {VAMBRACE} order by SecondaryKey")
    # main stat and weapon power on top of the piece's own 10,500 and 3,500, and flat base attack, by honing level
    out["vambrace"] = {k: [r[c] for r in levels] for k, c in (("main_stat", "Agi"), ("weapon_power", "MaxDam"), ("flat", "BaseDamageAddend"))}
    return out


def main():
    base = {AXES[r["PrimaryKey"]]: r["ValueA"] for r in rows("BattlePoint", "where Type = 1")}
    data = {
        "combat_power_base": base,
        "cores": cores(),
        "gem_nodes": gem_nodes(),
        "gems": gems(),
        "processing": processing(),
        "fusion": fusion(),
        "gear": gear(),
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(data, indent=1, ensure_ascii=False), encoding="utf-8", newline="\n")
    print(f"wrote {OUT}: {len(data['cores'])} cores, {len(data['gems'])} gems, {len(data['processing']['items'])} processed items")


if __name__ == "__main__":
    main()
