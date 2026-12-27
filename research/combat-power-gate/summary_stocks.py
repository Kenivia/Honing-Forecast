"""python summary_stocks.py <stocks.jsonl>...: what is really paid over the sweep of owned stock, pooled over accounts; then
how much dearer it is planned again by streaks, only after upgrades, after every tap"""
import json, sys

R = [json.loads(l) for f in sys.argv[1:] for l in open(f) if l.startswith("{")]
SHAPES = ["nothing", "honing only", "cores only", "balanced", "lopsided", "western", "western rich"]


def row(rs, i):
    p = [r["played"][i] for r in rs]
    p = [x for x in p if x["paid"][0] is not None and x["ignored"][0] is not None]
    total = lambda f: sum(map(f, p))
    paid = total(lambda x: x["paid"][0])
    se = total(lambda x: x["paid"][1] ** 2) ** 0.5
    pct = lambda x: 100 * (x / paid - 1)
    worse = sum(x["paid"][0] > x["ignored"][0] + 2 * (x["paid"][1] ** 2 + x["ignored"][1] ** 2) ** 0.5 for x in p)
    return (f"{len(p):5} {paid / len(p) / 1e3:8.0f} {100 * se / paid:5.1f}% {pct(total(lambda x: x['planned'])):+7.1f}% "
            f"{pct(total(lambda x: x['bound'])):+7.1f}% {pct(total(lambda x: x['ignored'][0])):+7.1f}%"
            + "".join(f"{pct(total(lambda x: x[k][0])):+7.2f}%" for k in ("by streaks", "by upgrades", "by taps"))
            + f" {worse:5}")


HEAD = f"{'':34}cases  paid k  noise  planned    bound  ignored streaks upgrade    taps worse"
if __name__ == "__main__":
    for i, need in enumerate(p["need"] for p in R[0]["played"]):
        for g in sorted({r["grown"] for r in R}):
            print(f"\n+{need:.0f}%, infused to {g / 1e6:.0f}M\n{HEAD}")
            rs = [r for r in R if r["grown"] == g]
            for role in ("Dps", "Support"):
                print(f"{role:34}{row([r for r in rs if r['role'] == role], i)}")
            for shape in SHAPES:
                for size in sorted({r["size"] for r in rs if r["shape"] == shape}):
                    print(f"{shape + ' ' + str(size):34}{row([r for r in rs if r['shape'] == shape and r['size'] == size], i)}")
