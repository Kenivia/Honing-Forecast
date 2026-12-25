"""Steps off the menu against as it is (README, "Branching"): python summary_wide.py <pilot run> <wider run>.
The wider run plays its steps on the pilot's luck; as it is and the menu come from the pilot."""
import json
import sys
from collections import defaultdict

import numpy as np


def load(path):
    states, plays, extra, base = {}, defaultdict(dict), {}, defaultdict(dict)
    for line in open(path):
        d = json.loads(line)
        if "extra" in d:
            extra[d["id"]] = d
        elif "plays" in d:
            for k, p in enumerate(d["plays"]):
                plays[d["id"]][d["m"] + k] = p
            for k, p in enumerate(d.get("base", [])):
                base[d["id"]][d["m"] + k] = p
        elif "menu" in d:
            states[d["id"]] = d
    return states, plays, extra, base


def kind(step, menu):
    if "hone" in step:
        return "upgrade, other tap cap"
    gem = next((m[0] for m in menu if "cut" in m[0]), None)
    if step["cut"] != gem["cut"]:
        return "next gem"
    half = step["g"] < gem["g"]
    return f"gem at {'half' if half else 'twice'} the gold a 1% CP"


def mean_se(x):
    x = np.asarray(x)
    return x.mean(), x.std(ddof=1) / np.sqrt(len(x))


def main():
    states, pilot, _, _ = load(sys.argv[1])
    wide, plays, extra, base = load(sys.argv[2])
    # luck shared: as it is played again on the first plays
    gaps = [abs(base[i][m][0] - pilot[i][m][0][0]) for i in base for m in base[i]]
    # the wider run's own state ids differ: match its menus by scenario and budget
    menus = {(d["name"], d["j"]): [m[0] for m in d["menu"]] for d in wide.values()}
    for i, e in extra.items():
        assert (e["name"], e["j"]) == (states[i]["name"], states[i]["j"])
        assert menus[e["name"], e["j"]] == [m[0] for m in states[i]["menu"]]
    print(f"{sum(len(plays[i]) >= 4 for i in extra)} of {len(extra)} states, as it is again on {len(gaps)} plays: largest gap {max(gaps):.2e}")
    by = defaultdict(list)
    for i, e in extra.items():
        steps = e["extra"]
        ms = sorted(m for m in plays[i] if m in pilot[i])
        if len(ms) < 4:
            continue
        old = np.array([[o[0] for o in pilot[i][m]] for m in ms])  # as it is, then the menu
        new = np.array([[o[0] for o in plays[i][m]] for m in ms])
        menu = states[i]["menu"]
        for k, s in enumerate(steps):
            d = new[:, k] - old[:, 0]
            by[kind(s, menu)].append((d.mean(), d.std(ddof=1) / np.sqrt(len(d))))
        # the best step, picked on one half of the plays and scored on the other
        h = len(ms) // 2
        for label, gain in [
            ("best of the menu (split halves)", old[:, 1:] - old[:, :1]),
            ("best of the menu and off it (split halves)", np.hstack([old[:, 1:], new]) - old[:, :1]),
        ]:
            if not gain.shape[1]:
                continue
            a, b = gain[:h], gain[h:]
            best = (b[:, a.mean(0).argmax()].mean() + a[:, b.mean(0).argmax()].mean()) / 2
            by[label].append((best, 0))
    print("| First step | States | %CP over as it is | Over by 2 se | Under by 2 se | Largest |")
    print("| --- | --- | --- | --- | --- | --- |")
    for k, v in by.items():
        g = np.array(v)
        m, se = mean_se(g[:, 0])
        hi = (g[:, 0] > 2 * g[:, 1]).sum() if g[:, 1].any() else "-"
        lo = (g[:, 0] < -2 * g[:, 1]).sum() if g[:, 1].any() else "-"
        print(f"| {k} | {len(g)} | {m:+.4f} ± {se:.4f} | {hi} | {lo} | {g[:, 0].max():+.3f} |")


if __name__ == "__main__":
    main()
