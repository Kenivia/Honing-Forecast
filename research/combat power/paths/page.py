"""
Data of the path explorer page (page/index.html): results/page/<character index>.json, from the runs of examples/paths.rs.

    python page.py      works while the gem runs go on: missing cases are left out
"""

import json
import math
import shutil
from pathlib import Path

HERE = Path(__file__).resolve().parent
RES = HERE / "results"
# floor.rs
GEM_CP = [0, 1.28, 1.92, 2.56, 3.2, 3.84, 4.48, 5.12, 5.76, 6.4, 7.04]
GEM_ATTACK = [0, 0, 0.05, 0.1, 0.2, 0.3, 0.45, 0.6, 0.8, 1.0, 1.2]


def skill(gems, price, attack, g):
    """each skill gem's best level at G: buy it (selling the old one unless bound) or fuse one level up"""
    out = []
    for x in gems:
        p, l = price[x["damage"]], x["level"]
        sold = 0 if x["bound"] else 0.95 * p[l]
        ways = [(f"buy a level {k}", k, p[k] - sold) for k in range(l + 1, 11) if p[k]]
        if l < 10:
            ways.append((f"buy {3 if x['bound'] else 2} of its level and fuse", l + 1, (3 if x["bound"] else 2) * p[l]))
        pct = lambda k: 100 * (math.log((100 + GEM_CP[k]) / (100 + GEM_CP[l])) + math.log(1 + (GEM_ATTACK[k] - GEM_ATTACK[l]) / (100 + attack)))
        best = max(((pct(k) - gold / g, how, k, gold) for how, k, gold in ways), default=(0,))
        if best[0] > 0:
            out.append({"damage": x["damage"], "from": l, "to": best[2], "how": best[1], "gold": round(best[3]), "pct": round(pct(best[2]), 4)})
    return sorted(out, key=lambda x: x["gold"] / x["pct"])


def slim(x, digits=4):
    if isinstance(x, float):
        return round(x, digits) if abs(x) < 100 else round(x)
    if isinstance(x, dict):
        return {k: slim(v, digits) for k, v in x.items()}
    return [slim(v, digits) for v in x] if isinstance(x, list) else x


def main():
    inp, hon = (json.loads((RES / f"{n}.json").read_text()) for n in ("input", "honing"))
    cuts = [json.loads(x) for x in (RES / "gems.jsonl").read_text().splitlines()]
    out = RES / "page"
    out.mkdir(exist_ok=True)
    for i, c in enumerate(inp["characters"]):
        single = next(x for x in hon["characters"] if x["character"] == c["name"])
        offers = [(gold / pct, f"{'helmet shoulders chest pants gloves weapon vambrace'.split()[p]} +{c['model']['start'][p] + k + 1}")
                  for p, ways in enumerate(single["alone"]) for k, (gold, pct) in enumerate(ways)]
        offers += [(x["g"], "skill gem, " + x["step"]) for x in single["skill"]]
        attack = c["model"]["vambrace"]["attack_other"] + max(0, c["model"]["start"][6] // 5 - 1)
        data = {
            "name": c["name"], "cp": c["cp"], "start": c["model"]["start"], "gems": sorted((g["level"] for g in c["gems"]), reverse=True),
            # %CP of each next level of a piece
            "levels": [[b - a for a, b in zip([0] + [w[1] for w in ways], [w[1] for w in ways])] for ways in single["alone"]],
            # cheapest honing, gold per 1% CP
            "first": min(gold / pct for ways in single["alone"] for gold, pct in ways),
            "least": dict(zip(("g", "by"), min(offers))),
            "uncut": [{k: u[k] for k in ("name", "base", "side", "rarity", "sl")} for u in c["uncut"]],
            "skill": {int(g): skill(c["gems"], inp["gem_price"], attack, g) for g in inp["gs"]},
            "honing": {int(h["g"]): {k: h[k] for k in ("pct", "gold", "runs")} for h in hon["honing"] if h["character"] == c["name"]},
            "cuts": {f"{int(x['g'])} {int(x['min'])}": {k: x[k] for k in ("pct", "gold", "gems", "runs")} for x in cuts if x["character"] == c["name"]},
        }
        # a step a list: shorter
        for x in data["cuts"].values():
            for r in x["runs"]:
                r["steps"] = [[s["profit"], s["skipped"] and 1 or 0, s["taps"], s["rerolls"], s["bought"] and 1 or 0, s["gold"], s["gain"], s["gem"]] for s in r["steps"]]
        (out / f"{i}.json").write_text(json.dumps(slim(data), separators=(",", ":")))
        print(c["name"], "least G", round(data["least"]["g"] / 1e3), data["least"]["by"], "| gem cases", len(data["cuts"]), "| skill gems", {g // 1000: len(v) for g, v in data["skill"].items()})
    shutil.copy(HERE / "page/index.html", out / "index.html") if (HERE / "page/index.html").exists() else None


if __name__ == "__main__":
    main()
