"""python summary_bounds.py <file of `bounds whole`>...: how far what is paid is over what no policy can beat, pooled over
accounts, in % of the gold paid. The worst tenth and the median are over accounts."""
import json, sys

OWNED = ["nothing 0", "enough 0.3", "enough 1", "enough 3", "western 1", "western rich 1"]


def row(rs, i):
    x = [r["needs"][i] for r in rs]
    x = [n for n in x if n["paid"][0] and n["paid"][0] > 1]
    total = lambda f: sum(map(f, x))
    paid = total(lambda n: n["paid"][0])
    error = total(lambda n: n["paid"][1] ** 2 + n["hindsight"][1] ** 2) ** 0.5
    under = lambda f: 100 * (total(f) / paid - 1)
    each = sorted(100 * (n["hindsight"][0] / n["paid"][0] - 1) for n in x)
    sure = total(lambda n: n["sure"][1]) / total(lambda n: n["sure"][0]) - 1
    return (f"{len(x):4}{paid / len(x) / 1e3:9.0f}k{under(lambda n: n['planned']):+8.1f}{under(lambda n: n['by price']):+9.1f}"
            f"{under(lambda n: n['hindsight'][0]):+10.1f} ±{100 * error / paid:.1f}{each[len(each) // 10]:+9.1f}{each[len(each) // 2]:+8.1f}{100 * sure:+9.1f}")


for file in sys.argv[1:]:
    R = [json.loads(l) for l in open(file, encoding="utf-8") if l.startswith("{")]
    print(f"\n{file}: {len(R)} cases, longest {max(r['seconds'] for r in R):.0f} s, all {sum(r['seconds'] for r in R) / 3600:.1f} core hours")
    print(f"{'':22}case     paid    plan by price hindsight       worst  median sure alone")
    for i, need in enumerate([1, 4, 8]):
        for owned in OWNED:
            rs = [r for r in R if r["owned"] == owned]
            if rs:
                print(f"+{need}% {owned:18}{row(rs, i)}")
        print(f"+{need}% {'all':18}{row(R, i)}")
        for role in ("Dps", "Support"):
            print(f"+{need}% {role:18}{row([r for r in R if r['role'] == role], i)}")
    z = [((n["hindsight"][0] - n["paid"][0]) / max((n["hindsight"][1] ** 2 + n["paid"][1] ** 2) ** 0.5, 1e-4 * n["paid"][0] + 1), r["cp"], r["owned"], n["need"])
         for r in R for n in r["needs"] if n["paid"][0] is not None]
    print("furthest over what is paid, in errors:", [(round(a, 1), *b) for a, *b in sorted(z, reverse=True)[:4]])
