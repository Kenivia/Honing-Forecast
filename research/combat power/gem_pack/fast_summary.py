# results/fast.csv -> results/fast.md: per pair kind and G, % of the joint gain each variant loses,
# % of myopic's gap it recovers, and the median packs it needs
import csv, collections, statistics

rows = list(csv.DictReader(open("results/fast.csv")))
groups = collections.defaultdict(lambda: collections.defaultdict(list))
variants = []
for r in rows:
    if r["variant"] not in variants:
        variants.append(r["variant"])
    groups[(r["pair"], r["G"])][r["variant"]].append(r)

gs = ["inf", "1000000", "200000", "50000"]
out = []
for pair in sorted({k[0] for k in groups}):
    out.append(f"\n## {pair}\n")
    out.append("| variant | " + " | ".join(f"G {g}: lost / recovered" for g in gs) + " | median packs |")
    out.append("|---" * (len(gs) + 2) + "|")
    for v in variants:
        cells, packs = [], []
        for g in gs:
            rs = groups[(pair, g)].get(v, [])
            if not rs:
                cells.append("")
                continue
            j = sum(float(r["joint"]) for r in rs)
            m = sum(float(r["myopic"]) for r in rs)
            x = sum(float(r["value"]) for r in rs)
            lost = 100 * (j - x) / j if j > 1e-9 else 0
            rec = 100 * (x - m) / (j - m) if j - m > 1e-9 else float("nan")
            cells.append(f"{lost:.2f}% / {rec:.0f}%")
            packs += [int(r["packs"]) for r in rs]
        out.append(f"| {v} | " + " | ".join(cells) + f" | {statistics.median(packs) if packs else 0:.0f} |")
    rs = groups[(pair, gs[0])]["pair"]
    out.append(f"\n{len(rs)} cases; myopic loses " + ", ".join(
        f"{100 * (1 - sum(float(r['myopic']) for r in groups[(pair, g)]['pair']) / max(1e-12, sum(float(r['joint']) for r in groups[(pair, g)]['pair']))):.2f}% at G {g}"
        for g in gs) + ".")
open("results/fast.md", "w").write("\n".join(out) + "\n")
print("\n".join(out))
