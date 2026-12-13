"""
Scenarios for the hard-budget honing policies (README.md, "Honing policy").

    python gen.py     results/pairs.json (40 scenarios of 2 upgrades), tune.json (40 of 3-6), bare.json (20 of 3-5,
                      nothing owned), large.json (12 of 7-9), and held.json (60 of 3-6, from other rosters)

As ../combat power/policy_tuning/gen.py (real Serca states, stock cut to the upgrades kept), with bound gold: none for
a third, else up to the gold fees of those upgrades. Budgets are set by the runner.
"""

import json
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "combat power/policy_tuning"))
import gen as tuning  # noqa: E402

if __name__ == "__main__":
    by_split = tuning.states()
    (HERE / "results").mkdir(exist_ok=True)
    for file, split, n, seed, shape in [("pairs", "dev", 40, 11, {"pieces": (1, 2), "ups": (2, 2)}),
                                        ("tune", "dev", 40, 12, {}),
                                        ("bare", "dev", 20, 13, {"pieces": (2, 3), "ups": (3, 5)}),
                                        ("large", "dev", 12, 14, {"pieces": (3, 4, 5), "ups": (7, 9)}),
                                        ("held", "test", 60, 15, {})]:
        rng, chars = random.Random(seed), by_split[split]
        if file == "large":
            chars = {k: [s for s in v if len(s[0]) >= 5 and max(s[0].values()) <= 22] for k, v in chars.items()}
            chars = {k: v for k, v in chars.items() if v}
        rows = []
        for i in range(n):
            r = tuning.scenario(rng, f"{file}{i}", chars, **shape)
            mats, start, top = r["payload"]["materials"], r["model"]["start"], r["top"]
            fees = sum(tuning.demand(p, ui)["Gold"] for p in range(6) for ui in range(start[p], top[p]))
            mats["Gold"]["bound"] = fees * max(0.0, rng.uniform(-0.5, 1.0))
            if file == "bare":
                for m in mats.values():
                    m["bound"] = m["roster"] = m["tradable"] = 0.0
            rows.append(r)
        (HERE / f"results/{file}.json").write_text(json.dumps(rows), encoding="utf-8", newline="\n")
        print(file, n)
