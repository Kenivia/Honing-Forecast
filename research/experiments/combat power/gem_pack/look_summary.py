# Summarise results/look.csv: each lookahead candidate's loss against the exact joint DP, as % of
# the joint gain (start classes weighted by chance, both orders), and the share of myopic's gap
# it recovers.
import csv, sys
from collections import defaultdict

W = [2 / 12, 4 / 12, 4 / 12, 2 / 12]
C = ["myopic", "subst", "pair", "pairpos"]
cols = "account,kind,G,order,i,j,joint,myopic,subst,pair,pairpos".split(",")
agg = defaultdict(lambda: defaultdict(float))
worst = defaultdict(lambda: defaultdict(float))
for line in list(csv.reader(open(sys.argv[1] if len(sys.argv) > 1 else "results/look.csv")))[1:]:
    r = dict(zip(cols, line))
    acc = r["account"]
    grp = (r["kind"], "strong" if acc.split()[-2] == "200" else "mid", r["G"])
    p = W[int(r["i"])] * W[int(r["j"])]
    a, w = agg[grp], worst[grp]
    j = float(r["joint"])
    a["joint"] += p
    a["J"] += p * j
    for c in C:
        a[c] += p * (j - float(r[c]))
        if j > 0.02:
            w[c] = max(w[c], (j - float(r[c])) / j)

print("Loss against the exact joint DP, % of the joint gain (mean; worst case in brackets, cases gaining > 0.02 %CP); recovered = share of myopic's gap closed.\n")
print("| pair | accounts | G | joint gain %CP | " + " | ".join(C) + " | recovered: " + " / ".join(C[1:]) + " |")
print("|---|---|---|---|" + "---|" * len(C) + "---|")
for grp in sorted(agg, key=lambda k: (k[0], k[1], -float(k[2]))):
    a, w = agg[grp], worst[grp]
    gl = "free" if grp[2] == "inf" else f"{float(grp[2]) / 1000:.0f}k"
    cells = [f"{100 * a[c] / a["J"]:.2f}% ({100 * w[c]:.1f}%)" if a["J"] > 1e-9 else "-" for c in C]
    rec = [f"{100 * (1 - a[c] / a['myopic']):.0f}%" if a["myopic"] > 1e-12 else "-" for c in C[1:]]
    print(f"| {grp[0]} | {grp[1]} | {gl} | {a['J'] / a['joint']:.3f} | " + " | ".join(cells) + " | " + " / ".join(rec) + " |")
