"""Gem test (README): python summary_gems.py <chain outputs> -- <pair outputs>. Errors are standard errors across accounts."""
import collections, json, sys
import numpy as np

UNIT, SHOW = 0.005, (0.5, 1, 2, 4)
read = lambda ps: [json.loads(l) for p in ps for l in open(p) if l.startswith("{")]
i = sys.argv.index("--") if "--" in sys.argv else len(sys.argv)
chain, pair = read(sys.argv[1:i]), read(sys.argv[i + 1:])
se = lambda x: np.std(x, ddof=1) / len(x) ** 0.5 if len(x) > 1 else 0


def table(rows, names, sure, best):
    """rows of gold by policy: what gems save, and what each policy loses of it"""
    if not rows:
        return "-"
    save = np.array([r[sure] - r[best] for r in rows])
    out = f"{len(rows)} | {np.mean([r[sure] for r in rows]) / 1e3:.0f}k | {save.mean() / 1e3:.1f}k"
    for n in names:
        lost = np.array([r[n] - r[best] for r in rows])
        assert lost.min() > -1, (n, lost.min())
        out += f" | {lost.mean() / 1e3:.2f} ± {se(lost) / 1e3:.2f}k ({100 * lost.sum() / max(save.sum(), 1):.1f}%, worst {lost.max() / 1e3:.0f}k)"
    return out


names = ["sets only", "slope", "one price", "each price", "sets and gems"]
if chain:
    count = collections.Counter(r["gems"] for r in chain)
    for n in sorted(count):
        print(f"\n{n} gems\n| Target | accounts | no gems | saved by the best | " + " | ".join(names) + " |")
        for t in SHOW:
            rows = []
            for r in (r for r in chain if r["gems"] == n):
                # targets within 0.25 %CP, averaged, as the cost goes in steps
                ds = [d for d in range(int((t - 0.25) / UNIT), int((t + 0.25) / UNIT) + 1) if d < len(r["best"])]
                if len(ds) > 40:
                    row = {k: np.mean([r[k][d] for d in ds]) for k in ("sure", "best", "sets only", "slope", "each price", "sets and gems")}
                    row["one price"] = np.mean([min(o[d] for o in r["one price"]) for d in ds])
                    rows.append(row)
            print(f"| {t} | {table(rows, names, 'sure', 'best')} |")
if pair:
    names = ["sets only", "slope", "apart"]
    print("\npairs\n| Target | cells | no gems | saved by the best | " + " | ".join(names) + " |")
    for same in (True, False):
        for t in SHOW:
            print(f"| {t}, {'one kind' if same else 'two kinds'} | {table([r for r in pair if r['target'] == t and r['same'] == same], names, 'sure', 'best')} |")
