"""
Tables from research/experiments/combat_power_crate/examples/budget.rs (README.md, "Honing policy").

    python summary.py results/<run>.jsonl ...
    python summary.py carry results/<run>.jsonl     the leftover gold and artisan settings

Figures are mean %CP of a policy as % of the reference's, summed over the scenarios (so big gains weigh most), with
the worst scenario; "price" is the best of the ten fixed G for that scenario and budget, picked on these plays.
"""

import json
import sys


def rows(path):
    with open(path, encoding="utf-8") as f:
        out = [json.loads(x) for x in f]
    for r in out:
        r["price"] = max((r[f"price{k}"] for k in range(10)), key=lambda p: p["mean"])
    return out


def mean(r, key):
    return r[key]["mean"] if isinstance(r[key], dict) else r[key]


def share(rs, key, ref):
    rs = [r for r in rs if mean(r, ref) > 1e-3]
    if not rs:
        return "-"
    each = [mean(r, key) / mean(r, ref) for r in rs]
    se = sum((r[key]["se"] if isinstance(r[key], dict) else 0.0) ** 2 for r in rs) ** 0.5
    total = sum(mean(r, ref) for r in rs)
    return f"{100 * sum(mean(r, key) for r in rs) / total:.2f} ± {100 * se / total:.2f} (worst {100 * min(each):.1f}, {sum(x > 0.99 for x in each)}/{len(rs)} over 99)"


def table(rs):
    for name, ref in [("the optimum", "optimum"), ("the optimum, dropped pieces stay dropped", "drop_optimum"), ("the best fixed G", "price")]:
        known = [r for r in rs if r.get(ref) is not None]
        if not known:
            continue
        keys = [k for k in ("plan", "price", "switch", "price_switch") if k in known[0] and k != ref]
        print(f"\n% of {name}, {len(known)} of {len(rs)}\n")
        print("| budget | " + " | ".join(keys) + " |\n| --- " + "| --- " * len(keys) + "|")
        for s in [*sorted({r["share"] for r in known}), None]:
            some = [r for r in known if s in (None, r["share"])]
            print(f"| {s or 'all'} | " + " | ".join(share(some, k, ref) for k in keys) + " |")


def carry(path):
    with open(path, encoding="utf-8") as f:
        rs = [json.loads(x) for x in f]
    base = {(r["name"], r["share"]): r["mean"] for r in rs if r["gold"] == r["artisan"] == 0}
    print("| gold | artisan | CP, % of both at 0 | worst | under 99% | purse left, % |\n| --- | --- | --- | --- | --- | --- |")
    for g, a in sorted({(r["gold"], r["artisan"]) for r in rs}):
        some = [r for r in rs if (r["gold"], r["artisan"]) == (g, a) and base[r["name"], r["share"]] > 1e-3]
        each = [r["mean"] / base[r["name"], r["share"]] for r in some]
        total = sum(r["mean"] for r in some) / sum(base[r["name"], r["share"]] for r in some)
        left = sum(r["left"] / r["purse"] for r in some) / len(some)
        print(f"| {g} | {a} | {100 * total:.2f} | {100 * min(each):.1f} | {sum(x < 0.99 for x in each)} of {len(each)} | {100 * left:.1f} |")


if __name__ == "__main__":
    if sys.argv[1] == "carry":
        carry(sys.argv[2])
        sys.exit()
    for path in sys.argv[1:]:
        rs = rows(path)
        print(f"\n# {path}")
        table(rs)
        d = [r["switch"]["mean"] - r["price"]["mean"] for r in rs]
        m = sum(d) / len(d)
        names = {r["name"] for r in rs}
        by = [sum(x for x, r in zip(d, rs) if r["name"] == n) / sum(r["name"] == n for r in rs) for n in names]
        se = (sum((x - m) ** 2 for x in by) / (len(by) - 1) / len(by)) ** 0.5
        print(f"\nswitch - best fixed G: {m:+.4f} ± {se:.4f} %CP across {len(by)} scenarios; best tenth hold {100 * sum(sorted(by)[-(len(by) // 10 or 1):]) / sum(by):.0f}% of it")
        off = [abs(r["plan"] - r["plan_exact"]) for r in rs if "plan_exact" in r]
        if off:
            print(f"\nplan value against the scorer's enumeration: largest difference {max(off):.5f} %CP over {len(off)}")
        z = [(r["switch"]["realized"] - r["switch"]["mean"]) / r["switch"]["realized_se"] for r in rs if r["switch"]["realized_se"] > 1e-9]
        print(f"realized - luck removed, in standard errors: mean {sum(z) / len(z):+.2f}, rms {(sum(x * x for x in z) / len(z)) ** 0.5:.2f}; "
              f"switch {max(r['switch']['secs'] for r in rs):.1f}s at most, tuning {max(r['tuning_secs'] for r in rs):.1f}s")
