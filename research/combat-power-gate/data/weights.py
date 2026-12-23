"""The exact CP weights, out of a Part 2 client: python weights.py [snapshot] -> weights.json, which crates/combat_power reads

BattlePoint holds everything: PrimaryKey 1 is DPS, 2 support, all factors in bp. What the types are: "CP in the client" in ../README.md.
"""
import json
import re
import sqlite3
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SNAPSHOT = sys.argv[1] if len(sys.argv) > 1 else "kr-2026-12-23"
FILES = {p.stem[8:]: p for p in (ROOT / "scanner_setup/game_files/snapshots" / SNAPSHOT / "decrypted").glob("data2*/EFGame_Extra/ClientData/TableData/*.db")}
ROLES = {1: "dps", 2: "support"}


def rows(table, where=""):
    db = sqlite3.connect(f"file:{FILES[table].as_posix()}?mode=ro", uri=True)
    db.row_factory = sqlite3.Row
    return db.execute(f"SELECT * FROM {table} {where}").fetchall()


db = sqlite3.connect(f"file:{FILES['GameMsg'].as_posix()}?mode=ro", uri=True)
MSG = dict(db.execute("SELECT KEY, MSG FROM " + db.execute("SELECT name FROM sqlite_master WHERE name LIKE 'GameMsg%'").fetchone()[0]))
name = lambda key: re.sub("<[^>]+>", "", str(MSG[key.lower() if key.lower() in MSG else key])).strip()

bp = {}  # role, type -> the rows' values
for r in rows("BattlePoint"):
    bp.setdefault((ROLES[r["PrimaryKey"]], r["Type"]), []).append([r[f"Value{c}"] for c in "ABCD"])
out = {"_about": f"CP weights of the client {SNAPSHOT}, in bp unless said; written by weights.py", "base": bp["dps", 1][0][0],
       "level": {a: b for a, b, *_ in bp["dps", 2]}, "stat_point": bp["dps", 5][0][1], "special_point": bp["dps", 3][-1][2] // bp["dps", 3][-1][1]}

# roster-wide card effects, by rank; named by the card set of the first rank
sets = {(r["DominatCardEffectGroupId"], r["DominantCardEffectOrder"]): name(r["Name"]) for r in rows("SeasonCardBook")}
out["cards"] = {role: {} for role in ROLES.values()}
for role in ROLES.values():
    for group, rank, x, _ in bp[role, 6]:
        out["cards"][role].setdefault(sets[group, 1], []).append(x)

# by slot level 0-7, then relic step 0-4: a level is 20 rows, whose first 4 are below relic
ability = {r["PrimaryKey"]: name(r["Name"]) for r in rows("Ability", "WHERE SecondaryKey = 5") if r["Name"].lower() in MSG}
table = {}
out["engraving"], out["engraving_bp"] = {role: {} for role in ROLES.values()}, {}
for role in ROLES.values():
    for i, step, x, _ in bp[role, 3]:
        table.setdefault((role, i), {})[step] = x
    for (r, i), t in table.items():
        if r == role and i < 3000:  # 3000 and up are the special polishing lines, one row a point
            grid = [[t[20 * level + 5 + step] for step in range(5)] for level in range(8)]
            kind = {1500: "full", 750: "half", 250: "small"}[grid[0][0]]
            assert out["engraving_bp"].setdefault(kind, grid) == grid
            out["engraving"][role][ability[i]] = kind

out["gems"] = [x for tier, _, x, _ in sorted(bp["dps", 4]) if tier == 4][:12]

# ark grid: nodes by level 0-120; cores by grade (epic to ancient), then at 10, 14, 17, 18, 19, 20 points
option = {(r["PrimaryKey"], r["SecondaryKey"]): r["AddonValue"] for r in rows("ArkGridGemOption")}
stat = lambda i: [0] + [option[i, level] for level in range(1, 121)]
factor = lambda role, i: [0] + [x for a, _, x, _ in sorted(bp[role, 9]) if a == i]
out["nodes"] = {"attack": stat(2001), "additional": stat(2002), "boss": factor("dps", 2003), "ally_damage": factor("support", 2011),
                "brand": factor("support", 2012), "ally_attack": factor("support", 2013)}
STATS = {49: "attack", 50: "additional", 124: "flat_attack", 151: "weapon_power", 152: "weapon_pct"}
options, cores = {r["PrimaryKey"]: r for r in rows("ArkGridCoreOption")}, {r["PrimaryKey"]: r for r in rows("ArkGridCore")}
items = {r["PrimaryKey"]: name(r["Name"]) for r in rows("Item", "WHERE PrimaryKey BETWEEN 673000000 AND 673200000")}
out["cores"], out["core_stats"] = {role: {} for role in ROLES.values()}, {}
PLACE = ["해", "달", "별"]
for role in ROLES.values():
    values = {}
    for i, at, x, _ in bp[role, 8]:
        if i in cores:
            values.setdefault(i, [0] * 6)[at - 1] = x
    for i, v in sorted(values.items()):
        c = cores[i]
        key = f"질서 {PLACE[c['CoreType']]}" if c["Attr"] == 0 else items[i].split(" : ")[1]  # every Order core of a place is worth the same
        by_grade = out["cores"][role].setdefault(key, [None] * 4)
        assert by_grade[c["Grade"]] in (None, v)
        by_grade[c["Grade"]] = v
for i, c in cores.items():  # cores that give stats instead: bp for percentages; each step adds to the ones before
    if c["Attr"] == 0:
        continue
    total = {}
    for at in range(6):
        o = options.get(c[f"Option{at + 1}"])
        for k in range(4) if o else ():
            if o[f"AddonOption{k}"] == 2 and o[f"AddonOptionStat{k}"] in STATS:
                s = total.setdefault(STATS[o[f"AddonOptionStat{k}"]], [0] * 6)
                for later in range(at, 6):
                    s[later] += o[f"AddonOptionValue{k}"]
    for s, v in total.items():
        out["core_stats"].setdefault(items[i].split(" : ")[1], {}).setdefault(s, [None] * 4)[c["Grade"]] = v

# infusion lines by grade, then phase
LINES = {"treasure": {"skill_power": 11007, "skill_damage": 11006}, "accessory": {"skill_power": 11017, "skill_damage": 11016}}
at = {(a, b, c): d for a, b, c, d in bp["dps", 16]}
out["infusion"] = {s: {k: [[at[i, g, p] for p in range(1, 12)] for g in range(1, 6)] for k, i in ids.items()} for s, ids in LINES.items()}

# a plain sum: [CP, CP per million of Paradise power]; the names are the orbs' effects, matched on characters
wave, sun = ([[x / 1e4, y / 1e6] for i, x, y, _ in bp["dps", 14] if i // 10000 == k][0] for k in (65782, 65783))
out["orbs"] = {"너른너울": wave, "등걸들녘": wave, "천둥채움": sun, "햇빛향기": sun}

text = json.dumps(out, indent=1, ensure_ascii=False)
text = re.sub(r"\[[^\[\]{}]*\]", lambda m: re.sub(r"\s+", " ", m[0]).replace("[ ", "[").replace(" ]", "]"), text)
Path(__file__).with_name("weights.json").write_text(text + "\n", encoding="utf8", newline="\n")
print(len(text), "bytes")
