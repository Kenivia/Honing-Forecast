"""Gem test (README): python summary_gems.py <chain outputs> -- <pair outputs>. Errors are standard errors across accounts."""
import json, re, sys
import numpy as np

sys.stdout.reconfigure(encoding="utf-8")
UNIT, SHOW = 0.005, (0.5, 1, 2, 4)
read = lambda ps: [json.loads(l) for p in ps for l in open(p) if l.startswith("{")]
i = sys.argv.index("--") if "--" in sys.argv else len(sys.argv)
pair = read(sys.argv[i + 1:])
# only accounts that finished (named in the .time file), once each: jobs that hit the limit left some half done
rows = {}
for p in sys.argv[1:i]:
    done = {m[1] for l in open(p.replace(".jsonl", ".time")) if (m := re.match(r"(.+) \d+ s$", l))}
    rows |= {(r["name"], r["gems"]): r for l in open(p) if l.startswith("{") and l.endswith("}\n") for r in [json.loads(l)] if r["name"] in done}
chain = list(rows.values())
last = {}
for r in chain:
    last[r["name"]] = max(last.get(r["name"], 0), r["gems"])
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
    views = {f"first {n} gems": [r for r in chain if r["gems"] == n] for n in (1, 2, 4, 8)}
    views["all gems (12 at most)"] = [r for r in chain if r["gems"] == last[r["name"]]]
    for side in ("dps", "support"):
        views[f"all gems, {side}"] = [r for r in views["all gems (12 at most)"] if r["name"].startswith(side)]
    for n, view in views.items():
        print(f"\n{n}\n| Target | accounts | no gems | saved by the best | " + " | ".join(names) + " |")
        for t in SHOW:
            rows = []
            for r in view:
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
