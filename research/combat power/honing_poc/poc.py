"""
Honing-only proof of concept for a combat power target (../README.md): which honing set gives the best
chance of reaching a CP target within a gold budget, on Kenicards (Serca +19 everywhere) and today's tables.

    python poc.py run [--limit N]     solve every candidate set (results/sets.jsonl, resumes)
    python poc.py report              tables in results/report.md
    python poc.py switch-input ...    input for crates/combat_power/examples/switch.rs (see switch_input)
    python poc.py replan-input ...    the same, plus inners=a,b and optional gems (as gems-input), for examples/replan.rs
    python poc.py gems-input ...      input for crates/combat_power/examples/gems.rs (see gems_input)
"""

import itertools
import json
import math
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SAVE = ROOT / "tests/V14 config.json"
GAME = HERE.parent / "game_data.json"
OUT = HERE / "results"
BIN = HERE / "target/release/cp-honing-poc.exe"

CHAR = "Kenicards"
CP_NOW = 4576.06  # read in game 2026-12-09
LABELS = ["Serca Red", "Serca Blue", "Serca Leaps", "Shards", "Serca Fusion", "Gold", "Silver",
          "Glacier's Breath", "Lava's Breath", "12-15 Armor", "12-15 Weapon", "16-19 Armor", "16-19 Weapon"]
PIECES = ["helmet", "shoulders", "chest", "pants", "gloves", "weapon"]  # piece_index order
START, CAP = 19, 25
# Paroxysmal's lostark.bible page (ilvl 1797.5): totals behind base attack, for the part honing does not give
REF_MS, REF_WP, REF_LEVEL = 897414, 288617, 24.5


def stat_tables():
    gear = json.loads(GAME.read_text(encoding="utf-8"))["gear"]["upper"]

    def at(table, n):  # honing level n (fractional interpolates), upper set starts at 1675 = +0
        lo, hi = math.floor(n), math.ceil(n)
        a, b = table[str(1675 + 5 * lo)], table[str(1675 + 5 * hi)]
        return a + (b - a) * (n - lo)

    ms = {p: (lambda n, t=gear["main_stat"][p]: at(t, n)) for p in PIECES[:5]}
    wp = lambda n: at(gear["weapon_power"], n)
    return ms, wp


MS, WP = stat_tables()
MS_OTHER = REF_MS - sum(MS[p](REF_LEVEL) for p in PIECES[:5])
WP_OTHER = REF_WP - WP(REF_LEVEL)


def log_cp(levels):
    """ln CP up to a constant: base attack = sqrt(MS WP / 6) (1 + bonus), so half of each log."""
    ms = MS_OTHER + sum(MS[p](levels[i]) for i, p in enumerate(PIECES[:5]))
    wp = WP_OTHER + WP(levels[5])
    return 0.5 * math.log(ms) + 0.5 * math.log(wp)


NOW = [START] * 6
LOG_NOW = log_cp(NOW)


def cp_of(levels):
    return CP_NOW * math.exp(log_cp(levels) - LOG_NOW)


def payload():
    save = json.loads(SAVE.read_text(encoding="utf-8"))
    prof = next(p for p in save["profiles"] if p["char_name"] == CHAR)
    rid = prof["roster_id"]
    region = save["all_regions"][rid]
    bundle = save["selected_bundles"][region]
    prices = {}
    for key, price in save["mats_prices"][region]["values"].items():
        label, n = key.rsplit(" x", 1)
        if label not in bundle or bundle[label] == int(n):
            prices[label] = price / int(n)
    mats = {}
    for label in LABELS:
        bound = prof["bound_budgets"]["values"].get(label, 0)
        roster = save["roster_mats_owned"][rid]["values"].get(label, 0)
        tradable = save["tradable_mats_owned"][rid]["values"].get(label, 0)
        if label == "Gold":
            tradable = 0  # tradable gold is the budget, counted outside
        p = prices[label]
        mats[label] = {"bound": bound, "roster": roster, "tradable": tradable, "taxed_price": 0.95 * p, "market_price": p}
    return {
        "material_labels": LABELS, "materials": mats,
        "plans": [["Worthless"] * 3], "optimizer_plan": 0,
        "upgrade_info": [], "special_budget": prof["special_budget"]["values"]["Serca Special Leap"],
        "special_state": None, "special_label": "Serca Special Leap", "tier": 1,
        "express_event": prof["express_event"], "min_resolution": prof["min_resolution"],
        "num_threads": 1, "metric_type": 1, "adv_cache": None, "dist_plan": None,
    }


def candidate_sets():
    """Armour pieces share cost tables and all start at +19, so a set that puts a higher level on a piece
    with less main stat per level is beaten by swapping: only levels non-increasing in main stat order."""
    order = sorted(range(5), key=lambda i: -(MS[PIECES[i]](START + 1) - MS[PIECES[i]](START)))
    out = []
    for w in range(START, CAP + 1):
        for armour in itertools.combinations_with_replacement(range(CAP, START - 1, -1), 5):
            levels = [0] * 6
            for i, lv in zip(order, armour):
                levels[i] = lv
            levels[5] = w
            ups = [[i, START, lv] for i, lv in enumerate(levels) if lv > START]
            out.append({"id": "".join(str(lv - START) for lv in levels), "upgrades": ups})
    return out


def run(limit=None):
    OUT.mkdir(exist_ok=True)
    path = OUT / "sets.jsonl"
    done = {json.loads(l)["id"] for l in path.read_text().splitlines()} if path.exists() else set()
    todo = [s for s in candidate_sets() if s["id"] not in done]
    todo.sort(key=lambda s: sum(u[2] - u[1] for u in s["upgrades"]))
    if limit:
        todo = todo[:: max(1, len(todo) // limit)][:limit]
    print(f"{len(done)} done, solving {len(todo)}")
    inp = json.dumps({"payload": payload(), "sets": todo, "samples": 100_000, "quantiles": 1000})
    with open(path, "a") as f:
        proc = subprocess.Popen([str(BIN)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        proc.stdin.write(inp)
        proc.stdin.close()
        for n, line in enumerate(proc.stdout, 1):
            f.write(line)
            f.flush()
            r = json.loads(line)
            if n % 50 == 0 or limit:
                print(n, r["id"], round(r["mean"]), round(r["secs"], 1), flush=True)
        proc.wait()


def load():
    rows = []
    for line in (OUT / "sets.jsonl").read_text().splitlines():
        r = json.loads(line)
        levels = [START + int(c) for c in r["id"]]
        rows.append({"id": r["id"], "levels": levels, "cp": cp_of(levels), "mean": r["mean"], "q": r["q"]})
    return rows


def chance(r, budget):
    """P(gold spent <= budget), read off the quantiles."""
    q = r["q"]
    lo, hi = 0, len(q)
    while lo < hi:
        mid = (lo + hi) // 2
        if q[mid] <= budget:
            lo = mid + 1
        else:
            hi = mid
    return lo / len(q)


def name(levels):
    short = ["H", "S", "C", "P", "G"]
    arm = " ".join(f"{short[i]}{levels[i]}" for i in range(5))
    return f"W{levels[5]} | {arm}"


def report():
    rows = load()
    targets = [4650, 4700, 4750, 4800, 4850, 4900, 5000, 5100]
    lines = ["# Honing-only proof of concept: results", "",
             f"Kenicards, Serca +19 on all six, CP {CP_NOW}. Sets are target levels W weapon | H helmet S shoulders C chest P pants G gloves.",
             "Gold is cash: materials bought beyond what is owned (tradable included) plus the gold fee, net of 380k bound gold.", ""]
    for x in targets:
        ok = [r for r in rows if r["cp"] >= x - 1e-9]
        if not ok:
            continue
        by_mean = min(ok, key=lambda r: r["mean"])
        lines += [f"## Target {x} (+{100 * (x / CP_NOW - 1):.2f}%), {len(ok)} sets reach it", "",
                  f"Cheapest on average: {name(by_mean['levels'])}, mean {by_mean['mean'] / 1e6:.2f}M, CP {by_mean['cp']:.0f}", "",
                  "| budget | best chance | its set | its mean | cheapest-on-average set's chance |",
                  "| --- | --- | --- | --- | --- |"]
        m = by_mean["mean"]
        for f in [0.5, 0.75, 1.0, 1.25, 1.5, 2.0]:
            b = f * m
            best = max(ok, key=lambda r: (chance(r, b), -r["mean"]))
            pb, pm = chance(best, b), chance(by_mean, b)
            mark = "" if best["id"] == by_mean["id"] else " (differs)"
            lines.append(f"| {b / 1e6:.2f}M ({f:.2f} x mean) | {pb:.1%} | {name(best['levels'])}{mark} | {best['mean'] / 1e6:.2f}M | {pm:.1%} |")
        lines += ["", "| confidence | budget needed, best set | its set | budget needed, cheapest-on-average set |",
                  "| --- | --- | --- | --- |"]
        for c in [0.5, 0.9, 0.95, 0.99]:
            i = round(c * 1000)
            best = min(ok, key=lambda r: r["q"][i])
            lines.append(f"| {c:.0%} | {best['q'][i] / 1e6:.2f}M | {name(best['levels'])} | {by_mean['q'][i] / 1e6:.2f}M |")
        lines.append("")
    (OUT / "report.md").write_text("\n".join(lines), encoding="utf-8")
    print("\n".join(lines))


def switch_input(args, out="switch_input.json"):
    """Input for crates/combat_power/examples/switch.rs: Kenicards' prices, no special leaps, synthetic bound
    stock (args: label=amount, acc_gold=, acc_pct=, gs=a,b), weapon +20, then more honing
    (gloves=, weapon= levels) or an accessory."""
    opts = dict(a.split("=", 1) for a in args)
    pay = payload()
    pay["special_budget"] = 0
    pay["plans"] = [["Worthless", "Worthless", "Market"]]
    for label, m in pay["materials"].items():
        m["bound"] = float(opts.pop(label, 0))
        m["roster"] = m["tradable"] = 0
    model = {"start": NOW, "main_stat": [[MS[p](n) for n in range(CAP + 1)] for p in PIECES[:5]],
             "weapon_power": [WP(n) for n in range(CAP + 1)], "main_stat_other": MS_OTHER, "weapon_power_other": WP_OTHER}
    gloves, weapon = int(opts.pop("gloves", 3)), int(opts.pop("weapon", 1))
    goals = [[START] * 4 + [g, w] for w in range(START, START + weapon + 1) for g in range(START, START + gloves + 1)]
    acc = {"name": "acc", "gold": float(opts.pop("acc_gold", 1e5)), "pct": float(opts.pop("acc_pct", 0.1))}
    gs = [float(x) for x in opts.pop("gs", "1e6").split(",")]
    plays = int(opts.pop("plays", 2000))
    map_taps = [int(x) for x in opts.pop("map", "").split(",") if x] or None
    inners = [int(x) for x in opts.pop("inners", "100").split(",")]
    gems = []
    for spec in filter(None, opts.pop("gems", "").split(",")):
        name, rarity, base, side, s0, s1 = spec.split(":")
        gems.append({"name": name, "rarity": int(rarity), "base": int(base), "side": int(side), "sl": [int(s0), int(s1)]})
    grid = {"uncut": gems, "cores": int(opts.pop("cores", 0)), "hist": int(opts.pop("hist", 40)), "account": int(opts.pop("account", 0)),
            "max_cutters": int(opts.pop("max_cutters", 32))}
    assert not opts, opts
    OUT.mkdir(exist_ok=True)
    (OUT / out).write_text(json.dumps({
        "payload": pay, "model": model, "accessories": [acc], "goals": goals, "piece_order": [5, 4, 0, 1, 2, 3],
        "gs": gs, "plays": plays, "seed": 1, "map_taps": map_taps, "inners": inners, **grid}))


def gems_input(args):
    """Input for crates/combat_power/examples/gems.rs: Kenicards' prices, no special leaps, every gold tradable,
    synthetic bound stock (label=amount), honing goals (gloves=, weapon= levels above +19), accessories
    (acc=name:gold:pct,...), a synthetic account (cores= 0 all ancient | 1 all relic | 2 mixed, hist=, account=)
    and uncut gems (gems=name:rarity:base:side:sl0:sl1,...; rarity 0 epic | 1 rare | 2 uncommon), g=, plays=, inner=."""
    opts = dict(a.split("=", 1) for a in args)
    pay = payload()
    pay["special_budget"] = 0
    pay["plans"] = [["Worthless", "Worthless", "Market"]]
    for label, m in pay["materials"].items():
        m["bound"] = 0.0 if label == "Gold" else float(opts.pop(label, 0))
        m["roster"] = m["tradable"] = 0
    model = {"start": NOW, "main_stat": [[MS[p](n) for n in range(CAP + 1)] for p in PIECES[:5]],
             "weapon_power": [WP(n) for n in range(CAP + 1)], "main_stat_other": MS_OTHER, "weapon_power_other": WP_OTHER}
    gloves, weapon = int(opts.pop("gloves", 0)), int(opts.pop("weapon", 1))
    goals = [[START] * 4 + [g, w] for w in range(START, START + weapon + 1) for g in range(START, START + gloves + 1)]
    accs = [dict(zip(["name", "gold", "pct"], a.split(":"))) for a in opts.pop("acc", "").split(",") if a]
    for a in accs:
        a["gold"], a["pct"] = float(a["gold"]), float(a["pct"])
    gems = []
    for spec in opts.pop("gems", "A:1:0:0:0:1,B:1:0:0:0:1").split(","):
        name, rarity, base, side, s0, s1 = spec.split(":")
        gems.append({"name": name, "rarity": int(rarity), "base": int(base), "side": int(side), "sl": [int(s0), int(s1)]})
    out = {"payload": pay, "model": model, "accessories": accs, "goals": goals, "uncut": gems, "seed": 1,
           "g": float(opts.pop("g", 2e5)), "plays": int(opts.pop("plays", 200)), "inner": int(opts.pop("inner", 100)),
           "cores": int(opts.pop("cores", 0)), "hist": int(opts.pop("hist", 40)), "account": int(opts.pop("account", 0))}
    assert not opts, opts
    OUT.mkdir(exist_ok=True)
    (OUT / "gems_input.json").write_text(json.dumps(out))


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "gems-input":
        gems_input(sys.argv[2:])
    elif cmd == "switch-input":
        switch_input(sys.argv[2:])
    elif cmd == "replan-input":
        switch_input(sys.argv[2:], "replan_input.json")
    elif cmd == "run":
        run(int(sys.argv[3]) if len(sys.argv) > 3 else None)
    elif cmd == "report":
        report()
    elif cmd == "info":
        print("MS other", round(MS_OTHER), "WP other", round(WP_OTHER), "sets", len(candidate_sets()))
        print("all +25:", round(cp_of([25] * 6), 1), " weapon +25 only:", round(cp_of([19] * 5 + [25]), 1),
              " gloves +20:", round(cp_of([19, 19, 19, 19, 20, 19]), 2), " weapon +20:", round(cp_of([19] * 5 + [20]), 2))
        print(json.dumps(payload()["materials"], indent=0)[:1500])
