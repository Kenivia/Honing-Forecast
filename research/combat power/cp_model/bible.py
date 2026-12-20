"""
Our CP formula against lostark.bible's on saved character pages (../README.md "The CP model"): each loadout's raw gear
through `characters.cp`, the factors bible lists, and the CP the game gave.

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
         "yinyangshi": 602, "holyknight_female": 113}
# BattlePoint type -> our factor, of the attack part and of a support's HP part
ATTACK = {3: "level", 4: "quality", 5: "evolution", 6: "enlightenment", 7: "leap", 8: "karma", 9: "karma", 10: "engraving", 15: "accessory", 17: "accessory",
          19: "bracelet", 20: "bracelet", 22: "gems", 26: "stats", 27: "cards", 29: "cores", 31: "nodes", 33: "orb"}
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
    items = {x["slot"]: x for x in l["items"]}
    vambrace = items.get("bracer", {}).get("data", {}).get("honing")
    karma, points = l["karma"], l["apPoints"]
    p = {"class": CLASS[l["classId"]], "level": parts[3][0]["level"], "cp": l["combatPower"]["score"], "ilvl": l["itemLevel"], "main": base["mainStat"],
         "weapon_power": base["weaponPower"], "attack_bp": base["attackPowerMultiplier"] * 100, "hp": parts[2][0]["maxHp"],
         "flat": ch.GEAR["vambrace"]["flat"][vambrace] if vambrace is not None else 0, "evo_spent": points["evolution"], "enl_spent": parts[6][0]["pointsSpent"],
         "leap_spent": points["leap"], "evo_rank": min(6, math.ceil(karma["evolution"] / 4)), "leap_karma": karma["leap"], "crit": 0, "spec": parts[26][0]["total"],
         "swift": 0, "orb": orb.get("id"), "paradise": orb.get("paradisePoints", 0)}
    stone = {e["id"]: {6: 1, 7: 2, 8: 2, 9: 3, 10: 4}.get(e["nodes"], 0) for e in items.get("ability_stone", {}).get("data", {}).get("engravings", [])}
    lines = [(26 if slot == "bracelet" else 6, s["type"], s["index"], s["value"]) for slot, x in items.items() if slot in ("neck", "ear1", "ear2", "finger1", "finger2", "bracelet")
             for s in x["data"]["stats"] if not s.get("base")]
    cores = l.get("arkGridCores") or []
    frame = lambda cols, data: pd.DataFrame([(0, *r) for r in data], columns=["pid", *cols])
    return {
        "p": pd.DataFrame([p]).rename_axis("pid"),
        "piece": frame(["slot", "quality"], [(0, parts[4][0]["quality"])] if parts[4] else []),
        "engraving": frame(["engraving", "level"], [(e["id"], 1 + 4 * (int(e["grade"][-1]) - 3) + e["progress"] // 5 + 20 * next((n for i, n in stone.items() if i in (e["id"], e["id"] - 1000)), 0))
                                                    for e in l["engravings"]]),
        "line": frame(["slot", "kind", "stat", "value"], lines),
        "gem": frame(["item", "level"], [(g["id"], ch.GAME["skill_gems"][str(g["id"])][1]) for g in l["gems"]]),
        "card": frame(["card", "level"], [(c["id"], c["level"]) for c in l["cards"]]),
        "core": frame(["item", "points"], [(c["id"], sum(g["corePoints"] for g in c["gems"])) for c in cores]),
        "astrogem": frame(["active", "e1", "l1", "e2", "l2"], [(1, *(v for o in g["opts"] for v in (o["id"], o["level"]))) for c in cores for g in c["gems"]]),
    }, parts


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
            flat = ch.base_attack(p) / parts[1][0]["baseAttackPower"]
            off = {k: round(1e4 * (ours.get(k, 0) - theirs[k]), 2) for k in {*ours, *theirs} if abs(ours.get(k, 0) - theirs[k]) > 5e-6}
            # shown stats can hold a temporary buff, which the game's CP leaves out: the round one that makes it exact
            buffs = []
            if role == "dps":
                for stat, sizes in (("main", (3000, 6000, 12000)), ("weapon_power", (1600, 1800, 2400))):
                    for size in sizes:
                        q = p.copy()
                        q[stat] -= size * (1.09 if stat == "main" else 1.07)
                        low_ours = score.dps[0] * ch.base_attack(q) / ch.base_attack(p)
                        buffs += [(abs(math.log(p.cp / low_ours / (1 + pet / 1e4))), f"pet {pet}, {stat} buff {size}") for pet in (0, 31, 54, 77)]
                buffs += [(abs(math.log(p.cp / score.dps[0] / (1 + pet / 1e4))), f"pet {pet}") for pet in (0, 31, 54, 77)]
            else:
                buffs = [(abs(math.log(p.cp / score.support[0])), "nothing")]
            exact = min(x for x in buffs if x[0] == min(buffs)[0])
            print(f"page {n} {l['classification']:26}{role:8} game {p.cp:8.2f} | bible low {low:8.2f}{f' high {low * 1.0077:8.2f}' if role == 'dps' else ''} | ours {score[role][0]:8.2f}"
                  f" | vambrace flat attack x{flat:.4f} | factors that differ, bp: {off or 'none'} | game = ours with {exact[1]}: off {exact[0]:.4%}")


if __name__ == "__main__":
    main()
