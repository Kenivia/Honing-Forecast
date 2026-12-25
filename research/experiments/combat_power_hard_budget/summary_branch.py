"""
Tables from `budget_gems ... branch <n>` (README.md, "Branching").

    python summary_branch.py results/<run>.jsonl ...     several files: parts of one run

A state's options are its menu and "as it is" (gems first going on by itself), each played on n times by gems first on
the same luck. "Best measured" is picked on half of the plays and scored on the other half, both ways. Errors are
standard errors across states.
"""

import collections
import json
import sys

ESTIMATES = {"menu": "the menu", "fresh": "other luck", "fine": "other luck, 4x"}


def mean(x):
    x = list(x)
    return sum(x) / len(x)


def se(x):
    x = list(x)
    m = mean(x)
    return (sum((v - m) ** 2 for v in x) / max(1, len(x) - 1) / len(x)) ** 0.5


def rms(x):
    return mean(v * v for v in x) ** 0.5


def load(paths):
    out = []
    for path in paths:
        states, plays = {}, collections.defaultdict(dict)
        with open(path, encoding="utf-8") as f:
            for r in map(json.loads, f):
                if "menu" in r:
                    states[r["id"]] = r | {"cpu": 0.0}
                elif "plays" in r:
                    plays[r["id"]][r["m"]] = r["plays"]
                    states[r["id"]]["cpu"] += r["secs"]
        n = max(sum(map(len, p.values())) for p in plays.values())
        for id, s in states.items():
            x = [p for m in sorted(plays[id]) for p in plays[id][m]]
            if len(x) == n:
                s["x"] = [[p[k][0] for p in x] for k in range(len(x[0]))]
                s["raw"] = [[p[k][1] for p in x] for k in range(len(x[0]))]
                s["est"] = {e: [q for _, q in s["menu"]] if e == "menu" else s[e] for e in ESTIMATES}
                s["kinds"] = [next(k for k in ("hone", "cut", "buy") if k in m) for m, _ in s["menu"]]
                out.append(s)
    return out


def top(values):
    return max(range(len(values)), key=values.__getitem__)


def main(paths):
    sys.stdout.reconfigure(encoding="utf-8")
    states = load(paths)
    n = len(states[0]["x"][0])
    print(f"{len(states)} states of {len({s['name'] for s in states})} scenarios, {n} plays an option, {mean(len(s['menu']) for s in states):.1f} steps a menu, {sum(s['cpu'] for s in states) / 3600:.1f} core-hours")

    # every pick against going on as it is
    gain = collections.defaultdict(list)
    for s in states:
        x = s["x"]
        for e, name in ESTIMATES.items():
            gain[f"highest by {name}"].append(mean(x[1 + top(s["est"][e])]) - mean(x[0]))
        gain["a random step"].append(mean(mean(o) for o in x[1:]) - mean(x[0]))
        both = []
        for h in (0, 1):
            k = top([mean(o[h::2]) for o in x])
            both.append(mean(x[k][1 - h::2]) - mean(x[0][1 - h::2]))
        gain["best measured"].append(mean(both))
    print("\n| First step | %CP over as it is | States over +0.005 | Under -0.005 |\n| --- | --- | --- | --- |")
    for k, v in gain.items():
        print(f"| {k} | {mean(v):+.4f} ± {se(v):.4f} | {sum(g > 0.005 for g in v)} | {sum(g < -0.005 for g in v)} |")

    # how wrong the estimates are, and how much of it every option of a state shares
    print("\n| Estimate | Off, whole | Off between a state's steps | hone | cut | buy |\n| --- | --- | --- | --- | --- | --- |")
    for e, name in ESTIMATES.items():
        whole, inside, kinds = [], [], collections.defaultdict(list)
        for s in states:
            off = [q - mean(o) for q, o in zip(s["est"][e], s["x"][1:])]
            whole.append(mean(off))
            if len(off) > 1:
                inside += [o - mean(off) for o in off]
                for k, o in zip(s["kinds"], off):
                    kinds[k].append(o - mean(off))
        each = " | ".join(f"{mean(kinds[k]):+.4f} ± {se(kinds[k]):.4f}" if kinds[k] else "-" for k in ("hone", "cut", "buy"))
        print(f"| {name} | {mean(whole):+.4f}, rms {rms(whole):.4f} | rms {rms(inside):.4f} | {each} |")
    many = [s for s in states if len(s["menu"]) > 1]
    noise = [a - b for s in many for a, b in zip(*([q - mean(s["est"][e]) for q in s["est"][e]] for e in ("menu", "fresh")))]
    print(f"two draws of luck differ by rms {rms(noise):.4f} between a state's steps: {rms(noise) / 2**0.5:.4f} of noise in one")

    # what the measuring itself is worth
    diffs = [[a - b for a, b in zip(o, s["x"][0])] for s in states for o in s["x"][1:]]
    sds = sorted(se(d) * n**0.5 for d in diffs)
    print(f"\na step against as it is, sd of one play: median {sds[len(sds) // 2]:.4f}, 90th percentile {sds[len(sds) * 9 // 10]:.4f}, most {sds[-1]:.4f}; after {n} plays rms error {rms(se(d) for d in diffs):.4f}")
    real = [mean(o) - mean(mean(q) for q in s["x"][1:]) for s in many for o in s["x"][1:]]
    print(f"steps of a state differ by rms {rms(real):.4f} as measured")
    same = [all(abs(v) < 1e-9 for v in d) for d in diffs]
    print(f"steps that always end as it is would: {sum(same)} of {len(same)}")
    off = [[a - b for a, b in zip(r, o)] for s in states for r, o in [(s["raw"][0], s["x"][0])]]
    z = [mean(o) / se(o) for o in off if se(o) > 1e-9]
    print(f"realized - luck removed, as it is: {mean(mean(o) for o in off):+.4f} ± {sum(se(o) ** 2 for o in off) ** 0.5 / len(off):.4f} %CP; z mean {mean(z):+.2f}, rms {rms(z):.2f}")

    print("\n| State | Budget | Gold | Uncut | Best step | Over as it is | The menu's pick | Over as it is | Core-min |\n| --- " + "| --- " * 8 + "|")
    for s in sorted(states, key=lambda s: (s["name"], s["j"])):
        d = [[a - b for a, b in zip(o, s["x"][0])] for o in s["x"][1:]]
        a, b = top([mean(v) for v in d]), top(s["est"]["menu"])

        def label(k):
            m = s["menu"][k][0]
            return next(f"{t} {m[t]}" for t in ("hone", "cut", "buy") if t in m)

        cells = [label(a), f"{mean(d[a]):+.4f} ± {se(d[a]):.4f}", label(b), f"{mean(d[b]):+.4f} ± {se(d[b]):.4f}"]
        print(f"| {s['name']} {s['policy']} {s['step'][0]}/{s['step'][1]} | {s['j']} | {s['gold']:.0f} | {bin(s['uncut']).count('1')} | {' | '.join(cells)} | {s['cpu'] / 60:.0f} |")


if __name__ == "__main__":
    main(sys.argv[1:])
