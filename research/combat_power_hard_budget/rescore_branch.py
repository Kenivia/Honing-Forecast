"""
A branching run's states scored again by another build (`budget_gems ... branch 0`), against the first run's plays:
the start states are the same and so are their steps, so only the estimates change (README.md, "Branching").

    python rescore_branch.py results/<run>.jsonl results/<estimates only>.jsonl
"""

import collections
import itertools
import json
import sys

from summary_branch import ESTIMATES, load, mean, rms, se, top


def main(old_path, new_path):
    sys.stdout.reconfigure(encoding="utf-8")
    old = {(s["name"], s["j"]): s for s in load([old_path]) if s["policy"] == "start"}
    new = {}
    with open(new_path, encoding="utf-8") as f:
        for r in map(json.loads, f):
            if r.get("policy") == "start":
                new[(r["name"], r["j"])] = r
    pairs = []
    for k, s in old.items():
        r = new[k]
        assert [m for m, _ in r["menu"]] == [m for m, _ in s["menu"]], k
        t = dict(s, est={e: [q for _, q in r["menu"]] if e == "menu" else r[e] for e in ESTIMATES})
        pairs.append((s, t))
    print(f"{len(pairs)} start states, the same steps in both")

    for label, i in (("before", 0), ("after", 1)):
        states = [p[i] for p in pairs]
        pick = [mean(s["x"][1 + top(s["est"]["menu"])]) - mean(s["x"][0]) for s in states]
        print(f"\n{label}: the menu's pick over as it is {mean(pick):+.4f} ± {se(pick):.4f}")
        P = collections.defaultdict(list)
        cut = []
        for s in states:
            x = s["x"][1:]
            errs = [q - mean(o) for q, o in zip(s["est"]["menu"], x)]
            for a, b in itertools.combinations(range(len(x)), 2):
                ka, kb = s["kinds"][a], s["kinds"][b]
                if ka > kb:
                    a, b, ka, kb = b, a, kb, ka
                d = [p - q for p, q in zip(x[a], x[b])]
                P[(ka, kb)].append((errs[a] - errs[b], se(d)))
            for k, e in zip(s["kinds"], errs):
                o = [v for kk, v in zip(s["kinds"], errs) if kk != "cut"]
                if k == "cut" and o:
                    cut.append(e - mean(o))
        print(f"  a gem against the rest of its menu: rms {rms(cut):.4f}, over 0.1 in {sum(abs(v) > 0.1 for v in cut)} of {len(cut)}")
        for (ka, kb), v in sorted(P.items()):
            var = mean(e * e for e, _ in v) - mean(n * n for _, n in v)
            print(f"  {ka}/{kb} {len(v)}: rms {rms(e for e, _ in v):.4f}, noise removed {max(var, 0) ** 0.5:.4f}, bias {mean(e for e, _ in v):+.4f} ± {se([e for e, _ in v]):.4f}")
        whole = [mean(q - mean(o) for q, o in zip(s["est"]["menu"], s["x"][1:])) for s in states]
        print(f"  off, whole: {mean(whole):+.4f}, rms {rms(whole):.4f}")


if __name__ == "__main__":
    main(*sys.argv[1:])
