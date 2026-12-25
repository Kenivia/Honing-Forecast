"""
Summarises results/*.jsonl of the gem cutting runs (works while they run): python summary.py

Per job, case and item level band: each rule's mean replaced score (E[%CP] - E[gold] / G) and its difference from
the case's first rule, over scenarios (standard error across them). `pairs`: the exact loss against the best possible.
"""

import collections
import json
import math
from pathlib import Path

HERE = Path(__file__).resolve().parent


def ms(x):
    m = sum(x) / len(x)
    return m, math.sqrt(sum((a - m) ** 2 for a in x) / max(1, len(x) - 1) / len(x))


def rows(job):
    f = HERE / "results" / f"{job}.jsonl"
    return [json.loads(x) for x in f.read_text().splitlines()] if f.exists() else []


def scores(v):
    return [ms([p - q / v["g"] + s for p, q, s in zip(r["pct"], r["gold"], r["swap"])])[0] for r in v["rules"]]


def floor(job):
    """`floor` and `final`: at multiples of each account's own default G, over the accounts that finished every case."""
    by = collections.defaultdict(dict)
    for v in rows(job):
        by[v["id"]][v["n"], v["times"]] = v
    cases = sorted({c for a in by.values() for c in a})
    if not cases:
        return
    done = [a for a in by.values() if len(a) == len(cases)]
    print(f"\n{job}: {len(done)} accounts; lookahead - gem by gem, ± 2 SE")
    for name, bands in [("all", (1700, 1740, 1760, 1780)), ("weak", (1700, 1740)), ("strong", (1760, 1780)), *((str(b), (b,)) for b in (1700, 1740, 1760, 1780))]:
        for c in cases:
            at = [a[c] for a in done if a[c]["band"] in bands]
            first, second = zip(*map(scores, at))
            base, (m, se) = ms(first)[0], ms([b - a for a, b in zip(first, second)])
            spend = [ms([ms(v["rules"][i]["gold"])[0] for v in at])[0] / 1e3 for i in (0, 1)]
            rel = ms([b - a - m / base * a for a, b in zip(first, second)])[1] / base
            print(f"  {name:>6} {len(at):>3} {c[0]} gems x{c[1]} | {base:.4f} | {m:+.4f} ± {2 * se:.4f} | {100 * m / base:+.1f}% ± {200 * rel:.1f} | gold {spend[0]:.0f}k, {spend[1]:.0f}k")


def main():
    for job in ["gain", "many", "order", "cheap"]:
        cases = collections.defaultdict(list)
        for v in rows(job):
            cases[v["n"], v["g"], v["mix"], v["free"]].append(v)
        for (n, g, mix, free), vs in sorted(cases.items()):
            print(f"\n{job}: {n} gems, G {g / 1e3:.0f}k, {mix}{', free' if free else ''}")
            for band in ["all", *sorted({v["band"] for v in vs})]:
                at = [v for v in vs if band in ("all", v["band"])]
                score = {}
                for i, r in enumerate(at[0]["rules"]):
                    score[r["rule"]] = [ms([p - q / g + s for p, q, s in zip(v["rules"][i]["pct"], v["rules"][i]["gold"], v["rules"][i]["swap"])])[0] for v in at]
                first = next(iter(score))
                out = [f"{first} {ms(score[first])[0]:.4f}"]
                for r, x in list(score.items())[1:]:
                    m, se = ms([a - b for a, b in zip(x, score[first])])
                    out.append(f"{r} {m:+.4f} ± {se:.4f}")
                print(f"  {band!s:>5} {len(at):>4} | " + " | ".join(out))
    floor("floor")
    floor("final")
    cases = collections.defaultdict(list)
    for v in rows("pairs"):
        for r in v["rows"]:
            for band in ("all", v["band"]):
                cases[v["pair"], r["g"], str(band)].append(r)
    print("\npairs: best possible %CP, then the loss of each rule")
    for (pair, g, band), rs in sorted(cases.items()):
        print(f"  {pair} G {g / 1e3:.0f}k {band:>5} {len(rs):>4} | {ms([r['joint'] for r in rs])[0]:.5f} | "
              + " | ".join(f"{k} {ms([r['joint'] - r[k] for r in rs])[0]:.5f} ± {ms([r['joint'] - r[k] for r in rs])[1]:.5f}" for k in ("myopic", "one", "library")))


if __name__ == "__main__":
    main()
