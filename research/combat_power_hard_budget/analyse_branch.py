"""
Analysis of a branching run (README.md, "Branching", pilot): upgrades first, the estimate's errors between kinds
of steps, and whether a small model can learn them.

    python analyse_branch.py results/branch_pilot.jsonl
"""

import sys, itertools, collections, math
from summary_branch import load, mean, rms, se
import numpy as np
from sklearn.ensemble import HistGradientBoostingRegressor
from sklearn.model_selection import GroupKFold

S = load(sys.argv[1:])
n = len(S[0]["x"][0])
print(len(S), "states", n, "plays")

# (a) upgrades first
rows = []
for s in S:
    base = s["x"][0]
    best_other = max([q for k, q in zip(s["kinds"], s["est"]["menu"]) if k != "hone"], default=-9)
    for i, (k, q) in enumerate(zip(s["kinds"], s["est"]["menu"])):
        if k != "hone":
            continue
        d = [a - b for a, b in zip(s["x"][1 + i], base)]
        rows.append(dict(s=s, i=i, d=mean(d), se=se(d), lead=q - best_other, top=q == max(s["est"]["menu"])))
z = [r["d"] / r["se"] for r in rows if r["se"] > 1e-9]
print(f"\nupgrade options {len(rows)}; mean over as it is {mean(r['d'] for r in rows):+.4f} ± {se([r['d'] for r in rows]):.4f}")
print(f"z>2: {sum(v > 2 for v in z)}, z<-2: {sum(v < -2 for v in z)} of {len(z)} (2.3% each by chance = {0.023 * len(z):.1f})")
# best upgrade of a state, picked on half the plays and scored on the other half
gain = []
for s in S:
    hs = [i for i, k in enumerate(s["kinds"]) if k == "hone"]
    if not hs:
        continue
    both = []
    for h in (0, 1):
        x = s["x"]
        k = max(hs, key=lambda i: mean(x[1 + i][h::2]) - mean(x[0][h::2]))
        both.append(mean(x[1 + k][1 - h :: 2]) - mean(x[0][1 - h :: 2]))
    gain.append((s, mean(both)))
print(f"best upgrade first (split halves), {len(gain)} states: {mean(g for _, g in gain):+.4f} ± {se([g for _, g in gain]):.4f}")
for name, f in [("start", lambda s: s["policy"] == "start"), ("explore", lambda s: s["policy"] == "explore")]:
    g = [v for s, v in gain if f(s)]
    print(f"  {name} {len(g)}: {mean(g):+.4f} ± {se(g):.4f}")
for j in range(4):
    g = [v for s, v in gain if s["j"] == j]
    print(f"  budget {j} {len(g)}: {mean(g):+.4f} ± {se(g):.4f}")

# simple rules: hone first when the menu puts an upgrade ahead of everything else by more than t
print("\nrule: upgrade first when the menu's best upgrade leads the rest by t (states with an upgrade)")
by_state = collections.defaultdict(list)
for r in rows:
    by_state[id(r["s"])].append(r)
for t in (-0.01, 0, 0.002, 0.005, 0.01, 0.02):
    g, used = [], 0
    for rs in by_state.values():
        r = max(rs, key=lambda r: r["lead"])
        if r["lead"] > t:
            g.append(r["d"]); used += 1
        else:
            g.append(0.0)
    sel = [v for v in g if v != 0.0]
    print(f"  t {t:+.3f}: used on {used}, gain {mean(g):+.4f} ± {se(g):.4f}; where used {mean(sel) if sel else 0:+.4f}")
# the cheapest upgrade first
for rule, pick in [("lowest piece/level", lambda rs: rs[0])]:
    g = [pick(rs)["d"] for rs in by_state.values()]
    print(f"  always the first upgrade on the menu: {mean(g):+.4f} ± {se(g):.4f}")

# features against the best upgrade's gain
def feats(s):
    return dict(gold=s["gold"], left=s["gold"] / s["budget"] if s["budget"] else 0, uncut=bin(s["uncut"]).count("1"), pct=s["pct"], j=s["j"], start=s["policy"] == "start")
print("\nbest upgrade's gain by feature (halves):")
for key, edges in [("left", [0, 0.2, 0.6, 1.01]), ("uncut", [0, 10, 18, 40]), ("gold", [0, 1e5, 4e5, 1e9])]:
    for a, b in zip(edges, edges[1:]):
        g = [v for s, v in gain if a <= feats(s)[key] < b]
        if g:
            print(f"  {key} {a:g}-{b:g}: {len(g)} states, {mean(g):+.4f} ± {se(g):.4f}")

# (b) estimate errors between pairs, measurement noise taken out
print("\nerror between two steps of a state (estimate gap - measured gap), noise removed")
P = collections.defaultdict(list)
for s in S:
    x = s["x"][1:]
    for a, b in itertools.combinations(range(len(x)), 2):
        ka, kb = sorted((s["kinds"][a], s["kinds"][b]))
        if (s["kinds"][a], s["kinds"][b]) != (ka, kb):
            a, b = b, a
        d = [p - q for p, q in zip(x[a], x[b])]
        for e in ("menu", "fine"):
            err = s["est"][e][a] - s["est"][e][b] - mean(d)
            P[(ka, kb, e)].append((err, se(d), s))
for (ka, kb, e), v in sorted(P.items()):
    if e != "menu":
        continue
    errs = [a for a, _, _ in v]
    var = mean(a * a for a in errs) - mean(b * b for _, b, _ in v)
    fine = P[(ka, kb, "fine")]
    varf = mean(a * a for a, _, _ in fine) - mean(b * b for _, b, _ in fine)
    med = sorted(abs(a) for a in errs)[len(errs) // 2]
    print(f"  {ka}/{kb} {len(v)}: rms {rms(errs):.4f}, noise {rms(b for _, b, _ in v):.4f}, true ~{math.sqrt(max(var, 0)):.4f} (4x other luck {math.sqrt(max(varf, 0)):.4f}), median |err| {med:.4f}, bias {mean(errs):+.4f} ± {se(errs):.4f}")

print("\n  true error by feature, all pairs (menu):")
allp = [t for (ka, kb, e), v in P.items() if e == "menu" for t in v]
for key, edges in [("left", [0, 0.2, 0.6, 1.01]), ("uncut", [0, 10, 18, 40]), ("gold", [0, 1e5, 4e5, 1e9]), ("j", [0, 1, 2, 3, 4])]:
    for a, b in zip(edges, edges[1:]):
        v = [(e, n_) for e, n_, s in allp if a <= feats(s)[key] < b]
        if v:
            var = mean(e * e for e, _ in v) - mean(n_ * n_ for _, n_ in v)
            print(f"    {key} {a:g}-{b:g}: {len(v)} pairs, true ~{math.sqrt(max(var, 0)):.4f}, raw {rms(e for e, _ in v):.4f}")
# heavy tail: share of squared error from the worst 5% of pairs
e2 = sorted((e * e for e, _, _ in allp), reverse=True)
print(f"  worst 5% of pairs carry {sum(e2[: len(e2) // 20]) / sum(e2):.0%} of the squared error")
worst = sorted(allp, key=lambda t: -abs(t[0]))[:8]
for e, n_, s in worst:
    print(f"    {s['name']} {s['policy']} b{s['j']} err {e:+.3f} noise {n_:.3f}")


# (c) can a small model learn the errors


KINDS = ["hone", "cut", "buy"]

# cut error relative to other steps, by start/explore
for pol in ("start", "explore"):
    r = []
    for s in S:
        if s["policy"] != pol or len(s["menu"]) < 2:
            continue
        errs = [q - mean(o) for q, o in zip(s["est"]["menu"], s["x"][1:])]
        for k, e in zip(s["kinds"], errs):
            if k == "cut":
                o = [x for kk, x in zip(s["kinds"], errs) if kk != "cut"]
                if o:
                    r.append(e - mean(o))
    print(f"{pol}: cut against the rest of its menu, {len(r)} states, rms {rms(r):.4f}, over 0.1 {sum(abs(v) > 0.1 for v in r)}")

# rows: one per option, target = estimate error relative to the state's mean error (what decides the pick)
X, y, w, g = [], [], [], []
names = sorted({s["name"] for s in S})
for s in S:
    if len(s["menu"]) < 2:
        continue
    errs = [q - mean(o) for q, o in zip(s["est"]["menu"], s["x"][1:])]
    m = mean(errs)
    best = max(s["est"]["menu"])
    for (step, q), k, e, o in zip(s["menu"], s["kinds"], errs, s["x"][1:]):
        f = [KINDS.index(k), s["gold"], s["gold"] / max(s["budget"], 1), bin(s["uncut"]).count("1"), s["pct"], s["j"],
             s["policy"] == "start", q - best, step.get("g", 0), step.get("cap", 0), len(s["menu"])]
        X.append(f); y.append(e - m); g.append(names.index(s["name"]))
X, y, g = np.array(X, float), np.array(y), np.array(g)
print(f"\n{len(y)} options, target rms {np.sqrt((y**2).mean()):.4f}")

def cv(idx_train_groups, reps=5):
    out = []
    for rep in range(reps):
        pred = np.zeros_like(y)
        for tr, te in GroupKFold(5).split(X, y, g):
            rng = np.random.default_rng(rep)
            keep_groups = set(rng.permutation(np.unique(g[tr]))[:idx_train_groups])
            tr2 = np.array([i for i in tr if g[i] in keep_groups])
            mdl = HistGradientBoostingRegressor(max_iter=200, learning_rate=0.05, max_leaf_nodes=8, min_samples_leaf=10).fit(X[tr2], y[tr2])
            pred[te] = mdl.predict(X[te])
        out.append(1 - ((y - pred) ** 2).sum() / (y**2).sum())
    return np.mean(out), np.std(out)

for n in (12, 24, 36, 47):
    r2, sd = cv(n)
    print(f"  trained on {n} scenarios: R2 on unseen scenarios {r2:+.3f} ± {sd:.3f}")
# the same without the worst 5% of rows (is anything learnable apart from the cut fault?)
cut = np.abs(y) < np.quantile(np.abs(y), 0.95)
X, y, g = X[cut], y[cut], g[cut]
print(f"without the worst 5%: target rms {np.sqrt((y**2).mean()):.4f}")
for n in (24, 47):
    r2, sd = cv(n)
    print(f"  trained on {n} scenarios: R2 {r2:+.3f} ± {sd:.3f}")
