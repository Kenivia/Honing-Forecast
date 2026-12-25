"""python summary_coins.py <coins.jsonl..>: growth coins on top of owned stock, pooled over accounts: % dearer than the
plan by the rule, for no coins, all coins into the option worth most, and the best split of the grid; the rule's worst
cases; gold saved a coin; gold really paid; where the rule's coins go"""
import json, sys

R = [json.loads(l) for f in sys.argv[1:] for l in open(f) if l.startswith("{")]
NAMES = ["destruction", "guardian", "fusion", "-", "-", "accessory", "treasure"]

print(f"{'':32}cases  rule k     none      one     best  worst over best  gold a coin   paid saved   where to")
for i, need in enumerate(p["need"] for p in R[0]["planned"]):
    print(f"+{need:.0f}%")
    cells = sorted({(r["shape"], r["size"], r["coins"] if r["coins"] in (3e3, 3e4, 1e5) else 0) for r in R})
    for cell in cells + [None]:
        rs = [r for r in R if cell in (None, (r["shape"], r["size"], r["coins"] if r["coins"] in (3e3, 3e4, 1e5) else 0))]
        rs = [r for r in rs if r["planned"][i]["rule"] is not None and r["planned"][i]["none"] is not None]
        p = [r["planned"][i] for r in rs]
        total = lambda k: sum(x[k] for x in p)
        rule = total("rule")
        over = sorted((x["rule"] / x["best"] - 1 for x in p if x["best"] > 0), reverse=True)
        paid = [sum(x["paid"][k][0] for x in p) for k in (0, 1)]
        se = sum(x["paid"][0][1] ** 2 + x["paid"][1][1] ** 2 for x in p) ** 0.5
        to = [sum(x["split"][m] for x in p) for m in range(7)]
        name = "all" if cell is None else f"{cell[0]} {cell[1]} {'own' if not cell[2] else int(cell[2])}"
        print(f"{name:32}{len(p):5}{rule / len(p) / 1e3:8.0f}" + "".join(f"{100 * (total(k) / rule - 1):+8.1f}%" for k in ("none", "one", "best"))
              + "  " + "".join(f"{100 * x:5.1f}%" for x in (over + [0, 0])[:2])
              + f"{(total('none') - rule) / max(1, sum(r['coins'] for r in rs)):10.1f}"
              + f"{100 * (1 - paid[1] / paid[0]):9.1f}% ±{100 * se / paid[0]:.1f}   "
              + " ".join(f"{NAMES[m]} {100 * t / max(1, sum(to)):.0f}%" for m, t in enumerate(to) if t > 0.005 * sum(to)))
