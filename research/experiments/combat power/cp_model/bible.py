"""
Our CP formula against lostark.bible's on saved character pages (../README.md "The CP model"): each loadout's raw gear
through `characters.unbuffed` and `characters.cp`, the factors bible lists, and the CP the game gave.

    python bible.py <saved page.html> ...
"""

import collections
import math
import re
import sys

import numpy as np
import pandas as pd

import characters as ch

CLASS = {"elemental_master": 205, "holyknight": 105, "battle_master_male": 312, "bard": 204, "warlord": 104, "infighter_male": 313, "devil_hunter_female": 512,
         "yinyangshi": 602, "holyknight_female": 113, "hawk_eye": 502}
SLOTS = {"weapon": 0, "head": 1, "upper_body": 2, "lower_body": 3, "hand": 4, "shoulder": 5, "bracer": 34}
UPPER = 134621  # item id // 1000 of the upper tier's pieces, which the page gives an advanced honing they don't have
# BattlePoint type -> our factor, of the attack part and of a support's HP part
ATTACK = {3: "level", 4: "quality", 5: "evolution", 6: "enlightenment", 7: "leap", 8: "karma", 9: "karma", 10: "engraving", 15: "accessory", 17: "accessory",
          19: "bracelet", 20: "bracelet", 22: "gems", 23: "esther", 26: "stats", 27: "cards", 29: "cores", 31: "nodes", 33: "orb"}
HP = {11: "engraving", 16: "accessory", 21: "bracelet", 30: "cores", 34: "orb"}


def block(s, i):
    """the bracketed value that opens at i"""
    depth = 0
    for k in range(i, len(s)):
        depth += {"{": 1, "[": 1, "}": -1, "]": -1}.get(s[k], 0)
        if depth == 0:
            return s[i:k + 1]


def parse(s):
    """the page's object literals"""
    s = re.sub(r'("(?:[^"\\]|\\.)*")|void 0|\b(true|false|null)\b|([{,])(\w+):|,(?=,)',
               lambda m: m[1] or (f'{m[3]}"{m[4]}":' if m[4] else {"true": "True", "false": "False"}.get(m[2], ",None" if m[0] == "," else "None")), s)
    return eval(s, {"__builtins__": {}, "True": True, "False": False, "None": None})


def loadouts(page):
    for m in re.finditer(r'\{classification:"', page):
        yield parse(block(page, m.start()))


def rows(l):
    """a loadout as `characters.read` has a profile"""
    parts = collections.defaultdict(list)
    for x in l["battlePoint"]["parts"]:
        parts[x["type"]].append(x)
    base, orb = parts[1][0], (parts[33] or parts[34] or [{}])[0]
    items = {x["slot"]: x["data"] for x in l["items"]}
    vambrace = items.get("bracer", {}).get("honing")
    karma, points, stat = l["karma"], l["apPoints"], {x["type"]: x["value"] for x in l["stats"]}
    accessories = [x for k, x in items.items() if k in ("neck", "ear1", "ear2", "finger1", "finger2")]
    p = {"class": CLASS[l["classId"]], "level": parts[3][0]["level"], "cp": l["combatPower"]["score"], "ilvl": l["itemLevel"], "main": base["mainStat"],
         "weapon_power": base["weaponPower"], "attack_bp": base["attackPowerMultiplier"] * 100, "hp": stat[27],
         "flat": ch.GEAR["vambrace"]["flat"][vambrace] if vambrace is not None else 0, "evo_spent": points["evolution"], "enl_spent": parts[6][0]["pointsSpent"],
         "leap_spent": points["leap"], "evo_rank": min(6, math.ceil(karma["evolution"] / 4)), "leap_karma": karma["leap"], "crit": 0, "spec": parts[26][0]["total"],
         "swift": 0, "orb": orb.get("id"), "paradise": orb.get("paradisePoints", 0),
         "main_pct": max(stat[7], stat[8], stat[9]) / 1e4, "wp_pct": stat[152] / 1e4, "hp_pct": stat[29] / 1e4, "vit": stat[6], "vigor": stat[137],
         "all_main": stat[11], "healing": stat[41], "accessory_vitality": sum(s["value"] for x in accessories for s in x["stats"] if s["base"] and (s["type"], s["index"]) == (2, 6))}
    pieces = [(SLOTS[x["slot"]], x["id"], x["data"]["honing"], 0 if x["id"] // 1000 == UPPER else x["data"]["advancedHoning"]) for x in l["items"] if x["slot"] in SLOTS]
    carved = items.get("ability_stone", {}).get("engravings", [])
    stone = {e["id"]: {6: 1, 7: 2, 8: 2, 9: 3, 10: 4}.get(e["nodes"], 0) for e in carved}
    lines = [(26 if slot == "bracelet" else 6, s["type"], s["index"], s["value"]) for slot, x in items.items() if slot in ("neck", "ear1", "ear2", "finger1", "finger2", "bracelet")
             for s in x["stats"] if not s.get("base")]
    cores = l.get("arkGridCores") or []
    frame = lambda cols, data: pd.DataFrame([(0, *r) for r in data], columns=["pid", *cols])
    out = {
        "p": pd.DataFrame([p]).rename_axis("pid"),
        "piece": frame(["slot", "item", "honing", "adv"], pieces).assign(quality=parts[4][0]["quality"] if parts[4] else np.nan),
        "engraving": frame(["engraving", "level"], [(e["id"], 1 + 4 * (int(e["grade"][-1]) - 3) + e["progress"] // 5 + 20 * next((n for i, n in stone.items() if i in (e["id"], e["id"] - 1000)), 0))
                                                    for e in l["engravings"]] + [(1000 + e["id"] % 1000, ch.STONE[max(k for k in ch.STONE if k <= e["nodes"])] - 4) for e in carved if e["id"] // 10 == 80 and e["nodes"] >= min(ch.STONE)]),
        "line": frame(["slot", "kind", "stat", "value"], lines),
        "gem": frame(["item", "level"], [(g["id"], ch.GAME["skill_gems"][str(g["id"])][1]) for g in l["gems"]]),
        "card": frame(["card", "level"], [(c["id"], c["level"]) for c in l["cards"]]),
        "core": frame(["item", "points"], [(c["id"], sum(g["corePoints"] for g in c["gems"])) for c in cores]),
        "astrogem": frame(["active", "e1", "l1", "e2", "l2"], [(1, *(v for o in g["opts"] for v in (o["id"], o["level"]))) for c in cores for g in c["gems"]]),
        "node": frame(["node"], [(n["id"],) for tree in l["arkPassive"].values() for n in tree]),
    }
    out["p"] = ch.unbuffed(out)
    return out, parts


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    for n, f in enumerate(sys.argv[1:]):
        for l in loadouts(open(f, encoding="utf-8").read()):
            data, parts = rows(l)
            p = data["p"].loc[0]
            role = "support" if l["battlePoint"]["isSupport"] else "dps"
            score, _ = ch.cp(data)
            attack, hp = ch.factors(data, role)
            ours = {("attack", k): v for k, v in attack.loc[0].items()} | {("hp", k): v for k, v in hp.loc[0].items()}
            theirs = collections.Counter()
            for side, names in (("attack", ATTACK), ("hp", HP)):
                for t, name in names.items():
                    for x in parts[t]:
                        theirs[side, name] += math.log1p(x.get("value", 0) / 1e4)
            base = ch.GAME["combat_power"][role]["base"] / 1e6 * parts[1][0]["baseAttackPower"]
            total = lambda side: math.exp(sum(v for k, v in theirs.items() if k[0] == side))
            low = base * total("attack") + (parts[2][0]["value"] / 1e4 * total("hp") if role == "support" else 0)
            off = {k: round(1e4 * (ours.get(k, 0) - theirs[k]), 2) for k in {*ours, *theirs} if abs(ours.get(k, 0) - theirs[k]) > 5e-6}
            print(f"page {n} {l['classification']:26}{role:8} game {p.cp:8.2f} | bible {low:8.2f}{f' to {low * (1 + ch.PETS[-1] / 1e4):8.2f}' if role == 'dps' else ''} | ours {score[role][0]:8.2f}"
                  f"{f' to {score.dps[0] * (1 + ch.PETS[-1] / 1e4):8.2f}' if role == 'dps' else ''} | off {score.off[0]:+.4%}{f' with pet {score.pet[0]}' if role == 'dps' else ''}"
                  f" | taken off (food, feast, bracelet, snack, HP) {p.buffs} | factors that differ, bp: {off or 'none'}")


if __name__ == "__main__":
    main()
