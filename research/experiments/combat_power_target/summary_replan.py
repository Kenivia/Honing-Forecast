"""Planning again after every finished upgrade (README): python summary_replan.py <outputs of target_sets replan>"""
import json, sys
from collections import defaultdict
import numpy as np

sys.stdout.reconfigure(encoding="utf-8")
cases = defaultdict(dict)
for p in sys.argv[1:]:
    for l in open(p):
        r = json.loads(l)
        cases[r["name"], r["stock"], r["target"]][r["order"], r["how"]] = r
kinds = sorted({k for v in cases.values() for k in v})
assert all(set(v) == set(kinds) for v in cases.values()), "unfinished cases"
print(len(cases), "cases,", len({k[0] for k in cases}), "accounts")
MAIN = max(kinds, key=lambda k: ["Juice", "Quick", "Full", "Look", "Cap"].index(k[1]) + (k[0] == "Wild"))
first = np.array([v[MAIN]["first"] for v in cases.values()])
bound = np.array([v[MAIN]["bound"] for v in cases.values()])
gain = {k: np.array([np.mean(v[k]["saved"]) for v in cases.values()]) for k in kinds}
noise = {k: np.array([np.var(v[k]["saved"], ddof=1) / len(v[k]["saved"]) for v in cases.values()]) for k in kinds}


def spread(x):
    """noise of a mean over cases, by play: cases may share their luck"""
    x = np.mean(x, axis=0)
    return x.std(ddof=1) / len(x) ** 0.5


off = np.array([np.array(v[MAIN]["paid"]) + v[MAIN]["saved"] - v[MAIN]["first"] for v in cases.values()])
print(f"paid less estimate: {off.mean():.0f} +-{spread(off):.0f} a case")
print("\n| order, way | saved of all gold | less than the main one | mean saved | upgrades | set changed |")
for k in kinds:
    g, all = gain[k], np.array([v[k]["saved"] for v in cases.values()])
    less = np.array([v[MAIN]["saved"] for v in cases.values()]) - all
    pct = 100 / first.mean()
    m = lambda x: np.mean([np.mean(v[k][x]) for v in cases.values()])
    print(f"| {k} | {pct * g.mean():.2f}% +-{pct * spread(all):.2f} | {pct * less.mean():.2f}% +-{pct * spread(less):.2f} | {g.mean() / 1e3:.1f}k | {m('upgrades'):.1f} | {m('changed'):.2f} |")


def table(name, at):
    print(f"\n| {name} | cases | first plan | bound under it | saved | of the gap | median case | 90th pct | most | most gold | under 0.1% |")
    for x in sorted(set(at)) + ["all"]:
        i = np.array([x == "all" or a == x for a in at])
        g, f, b = gain[MAIN][i], first[i], bound[i]
        s = 100 * g / f
        print(f"| {x} | {i.sum()} | {f.mean() / 1e3:.0f}k | {100 * (1 - b.sum() / f.sum()):.1f}% | {100 * g.sum() / f.sum():.2f}% | {100 * g.sum() / (f - b).sum():.0f}% | {np.median(s):.2f}% | {np.percentile(s, 90):.1f}% | {s.max():.1f}% | {g.max() / 1e3:.0f}k | {np.mean(s < 0.1):.0%} |")


table("stock", [k[1] for k in cases])
table("target", [k[2] for k in cases])
print("\nmost saved")
for i in np.argsort(-gain[MAIN])[:8]:
    k = list(cases)[i]
    print(k, f"first {first[i] / 1e3:.0f}k bound {bound[i] / 1e3:.0f}k saved {gain[MAIN][i] / 1e3:.0f}k +-{noise[MAIN][i] ** 0.5 / 1e3:.0f}k")

if MAIN[1] == "Cap":
    look = np.array([np.mean(v["Wild", "Look"]["saved"]) for v in cases.values()])
    quick = np.array([np.mean(v["Wild", "Quick"]["saved"]) for v in cases.values()])
    caps = np.array([np.mean([len(x) for x in v[MAIN]["caps"]]) for v in cases.values()])
    print("\n| stock or target | quick | look | cap | cases with a cap planned | caps planned a run | bailed out of a run | all cases' gain from caps |")
    for x in ["double", "just enough", "lopsided", "real", 1, 2, 4, 8, "all"]:
        i = np.array([x == "all" or x in k[1:] for k in cases])
        f = first[i].sum() / 100
        bailed = np.mean([np.mean(v[MAIN]["bailed"]) for v, on in zip(cases.values(), i) if on])
        print(f"| {x} | {quick[i].sum() / f:.2f}% | {look[i].sum() / f:.2f}% | {gain[MAIN][i].sum() / f:.2f}% | {np.mean(caps[i] > 0):.0%} | {caps[i].mean():.2f} | {bailed:.2f} | {(gain[MAIN] - look)[i].mean() / 1e3:.1f}k |")
    size = [c for v in cases.values() for x in v[MAIN]["caps"] for c in x]
    print("caps, taps:", np.percentile(size, [10, 25, 50, 75, 90]))
    d = gain[MAIN] - look
    print(f"caps' gain: median {np.median(d):.0f}, 90th {np.percentile(d, 90) / 1e3:.0f}k, most {d.max() / 1e3:.0f}k, top 10% of cases hold {np.sort(d)[-len(d) // 10:].sum() / d.sum():.0%}; worse by over 5k in {np.mean(d < -5000):.0%}")
