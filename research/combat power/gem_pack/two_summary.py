# Summarise results/two.csv: per pair kind and G, what lookahead, the order and knowing B's
# start effects are worth, as % of the joint gain (start classes weighted by their chance).
import csv, sys
from collections import defaultdict

W = [2 / 12, 4 / 12, 4 / 12, 2 / 12]
rows = defaultdict(dict)  # (account, pair, G) -> {(order, i, j): (joint, myopic, averaged)}
cols = "account,pair,G,order,i,j,joint,myopic,averaged".split(",")
for line in list(csv.reader(open(sys.argv[1] if len(sys.argv) > 1 else "results/two.csv")))[1:]:
    # the pair name may hold a comma
    r = dict(zip(cols, [line[0], ",".join(line[1:-7])] + line[-7:]))
    k = (r["account"], r["pair"], r["G"])
    rows[k][(int(r["order"]), int(r["i"]), int(r["j"]))] = tuple(
        float(r[c]) for c in ("joint", "myopic", "averaged")
    )

agg = defaultdict(lambda: defaultdict(float))
worst = defaultdict(lambda: defaultdict(float))
for (acc, pair, g), m in rows.items():
    if len(m) < 32:
        continue
    grp = (pair, g, "strong" if acc.split()[-2] == "200" else "mid")
    a, w = agg[grp], worst[grp]
    a["n"] += 1
    for i in range(4):
        for j in range(4):
            p = W[i] * W[j]
            o0, o1 = m[(0, i, j)], m[(1, j, i)]
            best = max(o0[0], o1[0])
            a["gain"] += p * best
            for o, x in ((0, o0), (1, o1)):
                a[f"look{o}"] += p * (x[0] - x[1])
                a[f"avg{o}"] += p * (x[0] - x[2])
                a[f"j{o}"] += p * x[0]
                if x[0] > 0.02:
                    w["look"] = max(w["look"], (x[0] - x[1]) / x[0])
                    w["avg"] = max(w["avg"], (x[0] - x[2]) / x[0])
            a["order0"] += p * (best - o0[0])
            a["orderw"] += p * (best - min(o0[0], o1[0]))
            # myopic first gem, but the better order for it
            a["mybest"] += p * (best - max(o0[1], o1[1]))
            if best > 0.02:
                w["orderw"] = max(w["orderw"], (best - min(o0[0], o1[0])) / best)

print("Each cell: mean over accounts and start effects, as % of the joint gain; worst case in brackets (only cases gaining > 0.02 %CP).")
print("look = myopic first gem (then exact B) vs joint, same order; avg = first gem plans on B's start effects averaged;")
print("order = fixed order (listed pair's first gem first) vs the better order; worse order = the worse order.\n")
print("| pair | accounts | G | joint gain %CP | myopic loss | myopic, better order | averaged-B loss | fixed order loss | worse order loss |")
print("|---|---|---|---|---|---|---|---|---|")
pct = lambda x, d: f"{100 * x / d:.2f}%" if d > 0 else "-"
for grp in sorted(agg, key=lambda k: (k[0], k[2], -float(k[1]))):
    a, w = agg[grp], worst[grp]
    jj = a["j0"] + a["j1"]
    gl = "free" if grp[1] == "inf" else f"{float(grp[1]) / 1000:.0f}k"
    print(
        f"| {grp[0]} | {grp[2]} ({int(a['n'])}) | {gl} | {a['gain'] / a['n']:.3f} "
        f"| {pct(a['look0'] + a['look1'], jj)} ({100 * w['look']:.1f}%) "
        f"| {pct(a['mybest'], a['gain'])} "
        f"| {pct(a['avg0'] + a['avg1'], jj)} ({100 * w['avg']:.1f}%) "
        f"| {pct(a['order0'], a['gain'])} | {pct(a['orderw'], a['gain'])} ({100 * w['orderw']:.1f}%) |"
    )
