"""python -X utf8 summary_sources.py <file..>: made-up choices of `sources`, how much dearer the rule's answer is than the best of
all, and the best that takes one thing alone; pooled by case, over all accounts and targets, and the worst. With `LATE`: what
opening late saves over opening all at the start, its error, and what knowing all luck beforehand would save."""
import json
import sys
from collections import defaultdict

rows = [json.loads(line) for file in sys.argv[1:] for line in open(file, encoding="utf8")]
by = defaultdict(list)
for r in rows:
    by[r["case"]].append(r)
    by["all"].append(r)
if "late" in rows[0]:
    for case, all in by.items():
        first, late, known = (sum(r["late"][k] for r in all) for k in (0, 1, 3))
        error = sum(r["late"][2] ** 2 for r in all) ** 0.5
        print(f"  {case:12} {len(all):3}  {100 * (1 - late / first):+.3f}% (±{100 * error / first:.3f}), known {100 * (1 - known / first):+.2f}%")
    sys.exit()
over = lambda a, b: 100 * (a / b - 1) if b > 1 else 100.0 * (a > 1)
print("case, cases, saved by the best, rule over the best: pooled, worst, cases over 0.1%; one thing alone: pooled")
for case, all in by.items():
    total = lambda k: sum(r[k] for r in all)
    worst = max(all, key=lambda r: over(r["rule"], r["best"]))
    print(f"  {case:12} {len(all):3}  {100 * (1 - total('best') / total('none')):4.0f}%  {over(total('rule'), total('best')):+5.2f}% "
          f"{over(worst['rule'], worst['best']):+5.2f}% {sum(over(r['rule'], r['best']) > 0.1 for r in all):3}  "
          f"{over(total('alone'), total('best')):+5.1f}%")
