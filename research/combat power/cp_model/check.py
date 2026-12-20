"""
The crate's CP model against what really happened to characters (../README.md "The CP model"): pairs of profiles of one
character that differ in one system only. Nothing is fitted on them.

    python check.py     (after characters.py; builds examples/cp_check.rs)
"""

import json
import subprocess

import numpy as np
import pandas as pd

import characters as ch

ROWS = {  # what must stay the same, or be the one thing that changes
    "honing": ("piece", ["slot", "honing"]), "pieces": ("piece", ["slot", "item", "adv", "quality"]),
    "gem": ("gem", ["slot", "level", "damage"]), "cores": ("core", ["slot", "item", "points"]),
    "astrogems": ("astrogem", ["core", "place", "item", "efficiency", "points", "e1", "l1", "e2", "l2", "active"]),
    "lines": ("line", ["slot", "place", "kind", "stat", "value"]), "engravings": ("engraving", ["engraving", "level"]),
    "cards": ("card", ["card", "level"]),
}
SAME = ["level", "orb", "paradise", "evo_spent", "evo_rank", "enl_spent", "leap_spent", "leap_karma", "main_pct"]
SYSTEMS = ["weapon", "armour", "vambrace", "advanced honing", "skill gem", "ark grid"]


def pairs(data):
    """(before, after) of each character's neighbouring profiles with different CP"""
    p = data["p"].sort_values(["region", "name", "ms"])
    same = (p.region == p.region.shift(-1)) & (p.name == p.name.shift(-1)) & (p.cp != p.cp.shift(-1)) & (p["class"] == p["class"].shift(-1))
    at = np.flatnonzero(same)
    return list(zip(p.index[at], p.index[at + 1]))


def case(i, j, data, by, score):
    """(system, case for the crate), or None"""
    changed = {k for k in ROWS if by[k].get(i) != by[k].get(j)}
    role, p = score.role[i], data["p"].loc[i]
    if not role or not changed or any(p[SAME] != data["p"].loc[j, SAME]) or any(x not in by[k] for x in (i, j) for k in ("gem", "pieces", "cores", "astrogems")):
        return None
    if changed == {"honing"}:
        a, b = dict(by["honing"][i]), dict(by["honing"][j])
        up = [s for s in a if a[s] != b.get(s)]
        if len(up) != 1 or up[0] not in ch.PIECE or b[up[0]] < a[up[0]] or len(a) != len(b):
            return None
        piece = ch.PIECE[up[0]]
        system, change = {5: "weapon", 6: "vambrace"}.get(piece, "armour"), {"piece": piece, "to": int(b[up[0]])}
    elif changed == {"pieces"}:
        a, b = by["pieces"][i], by["pieces"][j]
        up = [(x[0], int(x[2]), int(y[2])) for x, y in zip(a, b) if x != y]
        # advanced honing of one piece, its item and quality kept
        if len(a) != len(b) or len(up) != 1 or up[0][2] <= up[0][1] or any((x[0], x[1], x[3]) != (y[0], y[1], y[3]) for x, y in zip(a, b)):
            return None
        slot, adv, to = up[0]
        system, change = "advanced honing", {"advanced": ch.advanced(p, ch.PIECE[slot], int(dict(by["honing"][i])[slot]), adv, to)}
    elif changed == {"gem"}:
        a, b = (ch.skill_gems(rows["gem"].get_group(x).sort_values(["slot", "damage"])) for x in (i, j))
        up = [n for n, (x, y) in enumerate(zip(a, b)) if x["level"] != y["level"]]
        if len(a) != len(b) or any(x["damage"] != y["damage"] for x, y in zip(a, b)) or len(up) != 1 or b[up[0]]["level"] < a[up[0]]["level"]:
            return None
        system, change = "skill gem", {"gem": (a, up[0], b[up[0]]["level"], p.attack_bp / 100 - sum(ch.GEM_ATTACK[g["level"]] for g in a))}
    elif changed <= {"cores", "astrogems"}:
        grids = [ch.grid(rows["core"].get_group(x), rows["astrogem"].get_group(x), role) for x in (i, j)]
        if None in grids:
            return None
        system, change = "ark grid", {"grid": grids}
    else:
        return None
    m = ch.model(p, rows["piece"].get_group(i), rows["core"].get_group(i), score.loc[i])
    if m is None:
        return None
    if "piece" in change:
        levels = list(m["start"])
        levels[change["piece"]] = change["to"]
        change = {"levels": levels}
    return system, {"model": m, **change}


def report(name, real, got, mask, systems):
    for s in SYSTEMS:
        k = mask & (systems == s) & (np.abs(got) > 0.02)
        if k.sum() < 3:
            continue
        off = np.abs(real[k] - got[k]) / np.abs(got[k])
        print(f"| {name} | {s} | {k.sum()} | {np.median(np.abs(got[k])):.3f} | {np.median(off):.2%} | {np.quantile(off, 0.75):.1%} | {np.median(real[k] / got[k]):.4f} |")


if __name__ == "__main__":
    data = ch.load()
    two = pairs(data)
    data = ch.subset(data, {x for pair in two for x in pair})
    score, _ = ch.cp(data)
    p = data["p"]

    print("CP from the formula\n\n| Role | Profiles | Median difference | Within 1% of it |\n| --- | --- | --- | --- |")
    for role in ("dps", "support"):
        d = np.log(p.cp / score[role])[score.role == role]
        print(f"| {role} | {len(d)} | {d.median():+.2%} | {(abs(d - d.median()) < 0.01).mean():.1%} |")
    s = score.role == "support"
    print(f"\nHP counted is the HP shown, within 0.1%, for {((score.hp / p.hp)[s] - 1).abs().lt(0.001).mean():.0%} of supports; the rest had buffs on\n")

    by = {}
    for k, (t, cols) in ROWS.items():
        d = data[t][["pid", *cols]].fillna(-1).sort_values(["pid", *cols])
        by[k] = {pid: tuple(zip(*(g[c] for c in cols))) for pid, g in d.groupby("pid")}
    rows = {t: data[t].groupby("pid") for t in ("piece", "gem", "core", "astrogem")}
    found = [(i, j, c) for i, j in two if (c := case(i, j, data, by, score))]
    cases = ch.HERE / "results/cases.json"
    cases.write_text(json.dumps([c for _, _, (_, c) in found]), encoding="utf-8")
    subprocess.run(["cargo", "build", "--release", "-q", "-p", "hf-combat-power", "--example", "cp_check"], cwd=ch.ROOT, check=True)
    got = subprocess.run([ch.ROOT / "target/release/examples/cp_check.exe", cases], capture_output=True, text=True, check=True).stdout
    got = np.array(json.loads(got))
    i, j, systems = [x[0] for x in found], [x[1] for x in found], np.array([x[2][0] for x in found])
    real = 100 * np.log(p.cp[j].values / p.cp[i].values)
    role = score.role[i].values
    print("One change of a real character, %CP\n\n| Role | System | Changes | Median step | Median error, of the step | 75th percentile | Real / model |\n|" + " --- |" * 7)
    report("DPS", real, got, role == "dps", systems)
    report("Support", real, got, role == "support", systems)
    pd.to_pickle((i, j, systems, real, got, role), ch.HERE / "results/checked.pkl")
