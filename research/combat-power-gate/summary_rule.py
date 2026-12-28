"""python summary_rule.py <base> <other> <files>: how much dearer the plays of one order tried by `order played` or `made` are than
another's on the same luck; by need, and for made-up players by what they are"""
import json, sys
import numpy as np
base, other, files = sys.argv[1], sys.argv[2], sys.argv[3:]
R = [json.loads(l) for f in files for l in open(f)]
def of(r):
    a, b = (np.array(r["rows"][r["tried"].index(k)][1]) for k in (base, other))
    ok = np.isfinite(a) & np.isfinite(b)
    d = (b - a)[ok]
    return a[ok].mean(), d.mean(), d.std(ddof=1) / len(d) ** .5, len(d)
X = [(r, *of(r)) for r in R]
def show(name, some):
    if not some: return
    low, d, se = (np.array([x[k] for x in some]) for k in (1, 2, 3))
    q = 100 * d / np.maximum(low, 1000)
    clear = np.abs(d) > np.maximum(2.5 * se, .005 * low)
    print(f"{name:26} n {len(some):4} pooled {100*d.sum()/low.sum():+6.2f} ±{100*(se**2).sum()**.5/low.sum():.2f}%  mean case {q.mean():+6.2f} ±{q.std()/len(q)**.5:.2f}%  clearly cheaper {int((clear&(d<0)).sum()):3} dearer {int((clear&(d>0)).sum()):3}  worst {q.max():+6.1f}  best {q.min():+6.1f}")
print(f"{other} against {base}")
show("all", X)
if "made" in R[0]:
    m = lambda x: x[0]["made"]
    part = lambda x: np.mean([min(a / b, 10) for a, b in zip(m(x)["stock"][:5], m(x)["enough"][:5]) if b])
    gems = lambda x: sum(m(x)["gems"])
    kinds = {"need under 1.5%": lambda x: x[0]["need"] < 1.5, "1.5 to 4%": lambda x: 1.5 <= x[0]["need"] < 4, "over 4%": lambda x: x[0]["need"] >= 4,
             "nothing to hone with": lambda x: part(x) == 0, "little": lambda x: 0 < part(x) < .7, "about enough": lambda x: .7 <= part(x) < 2.5, "plenty": lambda x: part(x) >= 2.5,
             "honing early (under +8)": lambda x: m(x)["honing"] < 8, "middle": lambda x: 8 <= m(x)["honing"] < 16, "late (over +16)": lambda x: m(x)["honing"] >= 16,
             "infusing fresh": lambda x: m(x)["infusing"] < 1e5, "infusing far": lambda x: m(x)["infusing"] > 1e6,
             "no owned gems": lambda x: gems(x) == 0, "owned gems": lambda x: gems(x) > 0, "over 40": lambda x: gems(x) > 40, "some free": lambda x: m(x)["gems"][1] > 0}
    for k, f in kinds.items(): show(k, [x for x in X if f(x)])
else:
    for need in (1, 4, 8): show(f"+{need}%", [x for x in X if x[0]["need"] == need])
    for own in sorted({r["owned"] for r in R}): show(f"stones x{own}", [x for x in X if x[0]["owned"] == own])
import collections
print("begins with", collections.Counter(r["first"][:1] for r in R), "in full", collections.Counter(r["first"] for r in R).most_common(8))
print("seconds, median by order tried", [round(float(np.median([r["seconds"][k] for r in R])), 1) for k in range(len(R[0]["tried"]))])
X.sort(key=lambda x: -x[2] / max(1, x[1]))
for x in X[:5]: print("dearest", int(x[0]["cp"]), x[0].get("grown"), x[0].get("owned"), x[0]["need"], x[0]["first"], "%.0f + %.0f ±%.0f" % x[1:4], {k: v for k, v in x[0].get("made", {}).items() if k in ("honing", "infusing", "gems")})
