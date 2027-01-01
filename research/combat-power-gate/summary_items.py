"""Owned things bought whole, out of `items`: python -X utf8 summary_items.py <file>..
By stock: % CP that is there at once; for each target the mean gold paid, its error, what ignoring the stock costs in % of the gold without
it, and by how much the plan's figure is off. At the end how many plays cost something else in the game (none should)."""
import json
import sys
from collections import defaultdict

for name in sys.argv[1:]:
    cases, other = defaultdict(list), 0
    for line in open(name, encoding="utf8"):
        r = json.loads(line)
        cases[r["own"]].append(r)
        other += sum(x[3] for x in r["counted"] + r["ignored"])
    print(name)
    for own, rows in cases.items():
        out = []
        for k in range(3):
            n = len(rows)
            plan, paid = (sum(r["counted"][k][i] for r in rows) / n for i in (0, 1))
            error = sum(r["counted"][k][2] ** 2 for r in rows) ** 0.5 / n
            ignored = sum(r["ignored"][k][1] for r in rows) / n
            out.append(f"{paid / 1e3:6.0f}k ±{100 * error / ignored:3.1f}% {100 * (1 - paid / ignored):+6.1f}% {100 * (plan - paid) / ignored:+5.1f}%")
        print(f"  {own:36} {len(rows):3} {sum(r['free'] for r in rows) / len(rows):6.2f} | " + " | ".join(out))
    print(f"  {other} plays cost something else in the game")
