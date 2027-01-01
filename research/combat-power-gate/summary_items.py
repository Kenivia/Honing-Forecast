"""Owned things bought whole, out of `items`: python -X utf8 summary_items.py <file>..
By stock: % CP that the bound ones add at once; for each target the mean gold with it in the plan, and how much more the plans say
when it is ignored, and when bound ones are used at once and the rest sold, in % of the gold with nothing owned. With plays what they paid."""
import json
import sys
from collections import defaultdict

for name in sys.argv[1:]:
    cases = defaultdict(list)
    for line in open(name, encoding="utf8"):
        r = json.loads(line)
        cases[r["kind"], r["own"]].append(r)
    print(name)
    for (kind, own), rows in sorted(cases.items()):
        out = []
        for k in range(3):
            # by plays if there are any
            one = lambda r, way: r[way][k][0] if r[way][k][1] is None else r[way][k][1]
            ignored, first, inside = (sum(one(r, way) for r in rows) / len(rows) for way in ("ignored", "first", "inside"))
            worst = max((one(r, "first") - one(r, "inside")) / max(one(r, "ignored"), 1) for r in rows)
            out.append(f"{inside / 1e3:7.0f}k {100 * (ignored - inside) / ignored:+6.1f} {100 * (first - inside) / ignored:+6.1f} (worst {100 * worst:+5.1f})")
        own = own.replace('["necklace", "earring1", "earring2", "ring1", "ring2"]', "all five").replace('["ring1", "ring2"]', "one ring")
        print(f"  {own:32} {len(rows):3} {sum(r['free'] for r in rows) / len(rows):6.2f} | " + " | ".join(out))
