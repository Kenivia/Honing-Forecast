"""What `cargo run --release -p hf-cp --example policies` printed: python -X utf8 summary_policies.py every|compare <files>"""
import collections
import json
import sys

import numpy as np


def every(rows):
    print("policy, everything owned: cases, most steps and ways | mean score less mean gold, of the gold: by the guess, by senseless ones | wrong chances seen")
    by = collections.defaultdict(list)
    for r in rows:
        by[r["policy"], r["with"]].append(r)
    for key, v in sorted(by.items()):
        off = lambda k: max(abs(r[k]) / max(1, r["gold"]) for r in v)
        luck = [r for r in v if r["ways"] > 1]
        seen = sum(abs(r["off, wrong chances"]) / max(1, r["gold"]) > 1e-9 for r in luck)
        print(f"{key[0]}, {key[1]}: {len(v)}, {max(r['limit'] for r in v)}, {max(r['ways'] for r in v)} | "
              f"{off('off'):.0e}, {off('off, bad guesses'):.0e} | {seen} of {len(luck)}")


def compare(rows):
    # the same cases in several files are put together
    cases = {}
    for r in rows:
        if "rows" in r:
            cases.setdefault((r["cp"], r["owned"]), []).extend(r["rows"])
    rows = [{"rows": x} for x in cases.values()]
    rows = [r for r in rows if len(r["rows"]) == max(len(x["rows"]) for x in rows)]
    base = "ours, first plan"
    names = [x["policy"] for x in rows[0]["rows"] if x["need"] == 1]
    se = lambda x: x.std(ddof=1) / len(x) ** 0.5
    for need in (1, 4, 8):
        cells = [{x["policy"]: x for x in r["rows"] if x["need"] == need} for r in rows]
        print(f"\n+{need}%: {len(cells)} cases. Dearer than the first plan pooled, median case, worst tenth over | cheaper in cases (by 3 errors) | "
              "failed plays, cases with any | a play's noise, % of the mean: gold, score, by the crude guess | gold less score, crude less score, in errors | acts, ms a play")
        for name in names:
            some = [c for c in cells if c[name]["reached"] == len(c[name]["gold"])]
            failed = 1 - np.mean([c[name]["reached"] / len(c[name]["gold"]) for c in cells])
            tail = f"{100 * failed:.1f}%, {len(cells) - len(some)}"
            if not some:
                print(f"{name}: never there | {tail}")
                continue
            a = [{k: np.array(c[name][k]) for k in ("gold", "score", "crude")} for c in some]
            b = [np.array(c[base]["score"]) for c in some]
            more = np.array([x["score"].mean() / y.mean() - 1 for x, y in zip(a, b)])
            error = [((se(x["score"]) ** 2 + se(y) ** 2) ** 0.5) for x, y in zip(a, b)]
            less = [y.mean() - x["score"].mean() > 3 * e + 1e-3 * y.mean() for x, y, e in zip(a, b, error)]
            pooled = sum(x["score"].mean() for x in a) / sum(y.mean() for y in b) - 1
            pm = sum(e ** 2 for e in error) ** 0.5 / sum(y.mean() for y in b)
            noise = [100 * np.median([x[k].std(ddof=1) / x["score"].mean() for x in a]) for k in ("gold", "score", "crude")]
            # every case apart from the others, so errors add up as squares
            apart = [sum((x[k] - x["score"]).mean() for x in a) / max(1e-9, sum(se(x[k] - x["score"]) ** 2 for x in a) ** 0.5) for k in ("gold", "crude")]
            acts = np.mean([c[name]["acts"] for c in some])
            ms = 1e3 * np.mean([c[name]["seconds"] / len(c[name]["gold"]) for c in some])
            print(f"{name}: {100 * pooled:+.1f} ±{100 * pm:.1f}%, {100 * np.median(more):+.1f}, {100 * np.quantile(more, 0.9):+.0f} | {sum(less)} | {tail} | "
                  f"{noise[0]:.0f}, {noise[1]:.1f}, {noise[2]:.1f} | {apart[0]:+.1f}, {apart[1]:+.1f} | {acts:.0f}, {ms:.0f}")


rows = [json.loads(line) for f in sys.argv[2:] for line in open(f, encoding="utf8") if line.startswith("{")]
{"every": every, "compare": compare}[sys.argv[1]](rows)
