"""
What the CP formula can't explain, grouped so that a missing rule shows (../README.md "After a patch"): weapon power no buff
adds up to, the same wrong ratio on several characters, the same HP off, each with what those characters have in common.

    python leftovers.py     (after characters.py)
"""

import sys

import pandas as pd

import characters as ch

THINGS = {"line": ["slot", "kind", "stat"], "engraving": ["engraving", "level"], "core": ["item"], "card": ["card"], "gem": ["item"], "piece": ["item"]}


def common(data, pids, among):
    """what most of `pids` have and few of `among` do"""
    out = []
    for t, cols in THINGS.items():
        share = lambda ids: data[t][data[t].pid.isin(ids)].drop_duplicates(["pid", *cols]).groupby(cols).size() / len(ids)
        d = pd.DataFrame({"here": share(pids), "all": share(among)}).fillna({"all": 0})
        d = d[(d.here > 0.5) & (d.here > 3 * d["all"])].sort_values("all").head(2)
        out += [f"{t} {k} ({r.here:.0%} of them, {r['all']:.1%} of all)" for k, r in d.iterrows()]
    return "; ".join(out) or "nothing"


def groups(title, value, names, data, among):
    """the values several characters share"""
    print(f"\n{title}")
    found = value.groupby(value).groups.items()
    for v, pids in sorted(((v, i) for v, i in found if names[i].nunique() >= 3), key=lambda x: -len(x[1]))[:12]:
        print(f"  {v:g}: {len(pids)} profiles, {names[pids].nunique()} characters | in common: {common(data, pids, among)}")


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    data = ch.load()
    score, _ = ch.cp(data)
    p, names = data["p"], data["p"].region + data["p"].name
    good = {role: score.index[(score.off.abs() < 1e-5) & (score.role == role)] for role in ("dps", "support")}
    for role in ("dps", "support", ""):
        off = score.off[score.role == role].abs()
        print(f"{role or 'neither'}: {len(off)} profiles, {(off < 1e-5).mean():.2%} exact, {(off >= 5e-5).sum()} off")

    groups("Weapon power that no feast, bracelet buff or snack adds up to", (p.weapon_over[p.buffs.isna()] / 10).round() * 10, names, data, good["dps"])

    off = score[(score.off.abs() >= 5e-5) & (score.off.abs() < 0.2) & p.buffs.notna()]
    dps = off[(off.role != "support") & ~p["class"][off.index].isin(ch.SUPPORTS) | (off.role == "dps")]
    # every pet step is a guess at once: the right one is the one that gives a round number
    groups("DPS: CP over ours without a pet, in bp (add 31, 54 or 77 to ours for the pet steps)", ((p.cp / score.dps - 1) * 1e4)[dps.index].round(1), names, data, good["dps"])
    support = off[off.role == "support"]
    part = (p.cp - score.attack) / (score.support - score.attack)  # of our HP part
    flat = (1 - part) * p.hp / (p.hp_pct * (1 + p.vigor / ch.VIGOR))
    groups("Supports: flat HP we have too much", (flat[support.index] / 10).round() * 10, names, data, good["support"])
