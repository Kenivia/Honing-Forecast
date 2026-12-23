"""Gems and honing in one order (README): python summary_joint.py <outputs of target_sets joint>"""
import json, sys
from collections import defaultdict
import numpy as np

sys.stdout.reconfigure(encoding="utf-8")
cases = defaultdict(dict)
for p in sys.argv[1:]:
    for l in open(p):
        r = json.loads(l)
        cases[f"{r['base']}g" + (f", shuffled {r['prices']}" if r["prices"] != "0" else ""), r["stock"], r["target"], r["name"]][r["way"]] = r
cases = {k: v for k, v in cases.items() if len(v) == 4}
WAYS = ("Gems", "Hone", "Any", "Fair")
cost = {w: np.array([v[w]["first"] - np.array(v[w]["saved"]) for v in cases.values()]) for w in WAYS}
assert all(abs(v["Gems"]["first"] - v[w]["first"]) < 1 for v in cases.values() for w in WAYS)
off = np.array([[np.array(v[w]["paid"]) + v[w]["saved"] - v[w]["first"] for v in cases.values()] for w in WAYS])
for i, w in enumerate(WAYS):
    print(w, f"paid less estimate {off[i].mean():.0f} +-{(off[i].var(axis=1, ddof=1) / off[i].shape[1]).sum() ** 0.5 / off[i].shape[0]:.0f} a case")
keys = list(cases)


def table(name, at, on):
    print(f"\n| {name} | cases | gems first | honing first | free order | free, compared fairly | the case's best order | fair better by 0.5% and 1k | gems better so | fair tries an upgrade before the last gem | most gained by fair |")
    for x in list(dict.fromkeys(sorted(at))) + ["all"]:
        i = np.array([o and (x == "all" or a == x) for a, o in zip(at, on)])
        if not i.any():
            continue
        g, h, a, f = (cost[w][i] for w in WAYS)
        # the best order by one half of the plays, scored on the other
        n = np.arange(g.shape[1]) % 2 == 0
        best = np.zeros((2, i.sum()))
        for k, half in enumerate((n, ~n)):
            pick = np.argmin([x[:, half].mean(axis=1) for x in (g, h, a, f)], axis=0)
            best[k] = [((g, h, a, f)[p] - g)[c, ~half].mean() for c, p in enumerate(pick)]
        best = best.mean(axis=0)
        se = lambda d: 100 * (d.var(axis=1, ddof=1) / d.shape[1]).sum() ** 0.5 / g.mean(axis=1).sum()
        d = (g - f).mean(axis=1)
        far = lambda d: np.mean((d > 0.005 * g.mean(axis=1)) & (d > 1000))
        early = np.mean([np.mean(np.array(v["Fair"]["before"]) > 0) for v, on in zip(cases.values(), i) if on])
        pct = lambda d: f"{100 * d.sum() / g.sum():+.2f}% +-{se(d):.2f}"
        print(f"| {x} | {i.sum()} | {g.mean() / 1e3:.0f}k | {pct(h - g)} | {pct(a - g)} | {pct(f - g)} | {100 * best.sum() / g.mean(axis=1).sum():+.2f}% | {far(d):.0%} | {far(-d):.0%} | {early:.0%} | {d.max() / 1e3:.0f}k, {100 * (d / np.maximum(g.mean(axis=1), 5e3)).max():.0f}% |")


owned = [k[1] != "nothing" for k in keys]
table("nothing owned, by prices", [k[0] for k in keys], [not x for x in owned])
table("stock owned, by prices", [k[0] for k in keys], owned)
table("by stock", [k[1] for k in keys], [True] * len(keys))
table("stock owned, by target", [k[2] for k in keys], owned)
d = (cost["Gems"] - cost["Fair"]).mean(axis=1)
noise = (cost["Gems"] - cost["Fair"]).std(axis=1, ddof=1) / cost["Fair"].shape[1] ** 0.5
for name, order in (("most gained by the fair order", np.argsort(-d)), ("most lost", np.argsort(d))):
    print("\n" + name)
    for i in order[:7]:
        v = cases[keys[i]]
        print(keys[i], f"gems first {cost['Gems'][i].mean() / 1e3:.0f}k, free {cost['Fair'][i].mean() / 1e3:.0f}k, by {d[i] / 1e3:.0f}k +-{noise[i] / 1e3:.0f}k, upgrades before the last gem {np.mean(v['Fair']['before']):.1f}")
