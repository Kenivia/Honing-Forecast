"""Where `gems first` spends its time: python summary_profile.py <output of the timed runner>.
Shares of a set's play time, inclusive unless it says otherwise; the slowest scenario apart."""
import json
import sys
from collections import defaultdict

SLOWEST = "mixed48"
plays, setup = [], None
for line in open(sys.argv[1], encoding="utf-8"):
    r = json.loads(line)
    if "setup" in r:
        setup = r
    elif "prof" in r:
        plays.append(r)


def add(rows):
    out = defaultdict(lambda: [0, 0.0])
    for p in rows:
        for k, (n, s) in p.items():
            out[k][0] += n
            out[k][1] += s
    return out


def leaf(t, name, under=""):
    """(count, seconds) of every path that ends in `name` and goes through `under`"""
    hit = [v for k, v in t.items() if k.split("/")[-1] == name and under in k]
    return sum(v[0] for v in hit), sum(v[1] for v in hit)


def report(title, t, secs, n):
    print(f"\n== {title}: {n} plays, {secs:.0f} s, {secs / max(n, 1):.1f} s a play")
    rows = [
        ("end tables", "table", ""),
        ("  packing each future", "pack new", "table"),
        ("  gains", "gains", "table"),
        ("    best layout with the gem", "best holding", "table"),
        ("    every layout that could win", "all holding", "table"),
        ("    the other side's layouts", "other side", "table"),
        ("    gains that came to 0", "gain 0", "table"),
        ("    gains over 0", "gain > 0", "table"),
        ("cutting solver", "solver", ""),
        ("price curves", "curves: cuttings", ""),
        ("honing curve", "honing curve", ""),
        ("honing choice", "honing choice", ""),
        ("real grid", "real grid", ""),
        ("trail", "trail", ""),
        ("DECIDE", "DECIDE", ""),
        ("STEP", "STEP", ""),
        ("gem cut", "by step: gem cut", ""),
        ("gem left raw", "by step: gem left raw", ""),
    ]
    for label, name, under in rows:
        c, s = leaf(t, name, under)
        print(f"{label:34}{100 * s / secs:6.1f}%  n {c:>10}  {1e6 * s / max(c, 1):>12.1f} us each")
    (tables, futures), (hits, _) = leaf(t, "futures"), leaf(t, "table hit")
    packs, gems = leaf(t, "gems", "table")
    keys, gains = leaf(t, "keys")[0], leaf(t, "gain 0")[0] + leaf(t, "gain > 0")[0]
    print(
        f"tables {tables} (found again {hits}), futures a table {futures / max(tables, 1):.1f}, "
        f"gems a packing {gems / max(packs, 1):.1f}, gains a table and future "
        f"{gains / max(packs, 1):.0f} of {keys / max(packs, 1):.0f}"
    )


secs = lambda rows: sum(r["secs"] for r in rows)
rest = [r for r in plays if r["name"] != SLOWEST]
slow = [r for r in plays if r["name"] == SLOWEST]
report("all but the slowest", add(r["prof"] for r in rest), secs(rest), len(rest))
if slow:
    report(SLOWEST, add(r["prof"] for r in slow), secs(slow), len(slow))
if setup:
    t = add([setup["setup"]])
    total = sum(v[1] for k, v in t.items() if "/" not in k)
    report(f"setup (cpu {setup['cpu']:.0f} s)", t, total, 0)

print("\nscenario, gems uncut, s a play, end tables %, gains %, solver %, curves %, raw %, gems a packing")
by = defaultdict(list)
for r in plays:
    by[r["name"]].append(r)
for name, rows in sorted(by.items(), key=lambda x: -secs(x[1]) / len(x[1])):
    t, s = add(r["prof"] for r in rows), max(secs(rows), 1e-9)
    share = [100 * leaf(t, k)[1] / s for k in ("table", "gains", "solver", "curves: cuttings", "by step: gem left raw")]
    packs, gems = leaf(t, "gems", "table")
    print(f"{name:9}{rows[0]['gems']:4}{s / len(rows):8.1f}" + "".join(f"{x:7.1f}" for x in share) + f"{gems / max(packs, 1):7.1f}")
