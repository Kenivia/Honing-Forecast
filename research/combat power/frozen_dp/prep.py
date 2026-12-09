"""
Inputs for the frozen-plan loss solver (src/main.rs, ../README.md "Frozen plan loss").

    python prep.py synth                 results/input_synth.json: Kenicards' prices, chosen sets
    python prep.py real <scenario>...    results/input_real.json: real3 scenarios' upgrades and prices
    python prep.py report                results/report.md from results/*.jsonl

Costs are market prices only: nothing owned, no special leaps, no events.
"""

import json
import math
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT = HERE / "results"
sys.path.insert(0, str(HERE.parent / "honing_poc"))
import poc  # noqa: E402  (CP model and Kenicards' payload)

DATA = json.loads((ROOT / "crates/core/src/constants/Serca Oct 2026.json").read_text(encoding="utf-8"))
BASE = ["Serca Red", "Serca Blue", "Serca Leaps", "Shards", "Serca Fusion", "Gold", "Silver"]
JUICE = ["Glacier's Breath", "Lava's Breath", "12-15 Armor", "12-15 Weapon", "16-19 Armor", "16-19 Weapon"]
COST = ["NORMAL_ARMOR_COST", "NORMAL_WEAPON_COST", "NORMAL_VAMBRACE_COST"]
UNLOCK = ["NORMAL_ARMOR_UNLOCK", "NORMAL_WEAPON_UNLOCK", "NORMAL_VAMBRACE_UNLOCK"]
NAMES = ["H", "S", "C", "P", "G", "W"]
BUDGETS = [0.1, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5]


def upgrade(piece, ui, price, artisan=0.0, taps=0, unlocked=False):
    """piece_index 0-4 armour, 5 weapon; ui = target level - 1. Rates out of 100,000."""
    t = 1 if piece == 5 else 0
    tap = sum(DATA[COST[t]][m][ui] * price[BASE[m]] for m in range(7))
    unlock = 0 if unlocked or taps else sum(DATA[UNLOCK[t]][m][ui] * price[BASE[m]] for m in range(7))
    # a price of 999999 marks a juice that cannot be bought
    juices = [(r[4], r[5] * price[JUICE[r[0]]]) for r in DATA["JUICE_BOOKS_AVAIL"]
              if r[1] == 0 and r[2] == t and r[3] == ui + 1 and price[JUICE[r[0]]] < 999999]
    at = lambda k: DATA[k][t][ui] * 10
    threshold = at("ARTISAN_THRESHOLD")
    return {"base": at("NORMAL_CHANCES"), "bonus": at("NORMAL_FAIL_BONUS"), "bonus_max": at("NORMAL_FAIL_BONUS_MAX"),
            "threshold": threshold, "tap_gold": tap, "unlock_gold": unlock, "juices": juices,
            "start_artisan": round(artisan * threshold), "start_taps": taps}


def cp_table(pieces, others):
    """CP by levels done per piece, last fastest; pieces = [(piece_index, start level, n)]"""
    out = []

    def go(i, done):
        if i == len(pieces):
            lv = list(others)
            for (p, s, _), d in zip(pieces, done):
                lv[p] = s + d
            out.append(poc.cp_of(lv))
            return
        for d in range(pieces[i][2] + 1):
            go(i + 1, done + [d])

    go(0, [])
    return out


def case(name, pieces, price, unit, modes, others=None, order_limit=5000, top=None, starts=None):
    """pieces = [(piece_index, start level, target level)]"""
    others = others or [19] * 6
    starts = starts or {}
    return {
        "name": name, "unit": unit, "budget_fracs": BUDGETS, "modes": modes, "order_limit": order_limit, "top_orders": top,
        "pieces": [{"name": NAMES[p], "upgrades": [upgrade(p, ui, price, *(starts.get(p, (0.0, 0, False)) if ui == s else (0.0, 0, False)))
                                                   for ui in range(s, e)]} for p, s, e in pieces],
        "cp": cp_table([(p, s, e - s) for p, s, e in pieces], others),
    }


def kenicards_prices():
    return {k: v["market_price"] for k, v in poc.payload()["materials"].items()}


def synth():
    price = kenicards_prices()
    full = ["full", "commit", "drop"]
    cases = [
        case("W19-20 G19-20", [(5, 19, 20), (4, 19, 20)], price, 500, full),
        case("W19-21 G19-21", [(5, 19, 21), (4, 19, 21)], price, 500, full),
        case("G19-21 H19-21", [(4, 19, 21), (0, 19, 21)], price, 250, full),
        case("W23-25 G23-25", [(5, 23, 25), (4, 23, 25)], price, 1000, full),
        case("W19-22 G19-22", [(5, 19, 22), (4, 19, 22)], price, 500, full),
        # larger exact cases, to check commit and commit+drop against full
        case("W19-23 G19-23", [(5, 19, 23), (4, 19, 23)], price, 500, full),
        case("G19-20 H19-20 S19-20", [(4, 19, 20), (0, 19, 20), (1, 19, 20)], price, 500, full),
        case("W19-20 G19-20 H19-20", [(5, 19, 20), (4, 19, 20), (0, 19, 20)], price, 1000, full),
        case("W19-21 G19-20 H19-20", [(5, 19, 21), (4, 19, 20), (0, 19, 20)], price, 2000, full),
    ]
    OUT.mkdir(exist_ok=True)
    (OUT / "input_synth.json").write_text(json.dumps({"cases": cases}), encoding="utf-8")


def real(names):
    cases = []
    for n in names:
        sc = json.loads((ROOT / f"research/optimizer/scenarios/real3/{n}.json").read_text(encoding="utf-8"))["steps"][0]
        assert sc["tier"] == 1 and not sc["express_event"]
        price = {k: v["market_price"] for k, v in sc["materials"].items()}
        by = {}
        for u in sc["upgrade_info"]:
            assert u["is_normal_honing"] and u["piece_index"] < 6
            by.setdefault(u["piece_index"], []).append(u)
        pieces, starts = [], {}
        for p, us in sorted(by.items(), key=lambda x: -x[0]):
            us.sort(key=lambda u: u["upgrade_index"])
            s = us[0]["upgrade_index"]
            assert [u["upgrade_index"] for u in us] == list(range(s, s + len(us)))
            pieces.append((p, s, s + len(us)))
            starts[p] = (us[0]["starting_artisan"] or 0.0, us[0]["starting_num_taps"] or 0, us[0]["unlocked"])
        others = [round(sum(s for _, s, _ in pieces) / len(pieces))] * 6
        cheapest = min(upgrade(p, s, price)["tap_gold"] for p, s, _ in pieces)
        modes = ["full", "commit", "drop"]  # full is skipped by the solver when too large
        cases.append(case(n, pieces, price, max(100, round(cheapest / 40, -1)), modes, others, top=800, starts=starts))
    OUT.mkdir(exist_ok=True)
    (OUT / "input_real.json").write_text(json.dumps({"cases": cases}), encoding="utf-8")


def report():
    lines = ["# Frozen plan loss: results", "",
             "Mean CP gain within a gold budget. Each cell is the share of the best gain known: full where it ran, else the best of commit, commit+drop and frozen+skip.",
             "Columns: full = exact adaptive DP (any piece, any time); commit = adaptive, but an upgrade once started is finished;",
             "commit+drop = commit, plus dropping the current upgrade for good (that piece is then done);",
             "order+juice = the best frozen order with juice chosen on the fly; frozen = best order and juice plan fixed in advance;",
             "frozen+skip = the tuned frozen plans, but an unaffordable next tap drops that piece and the order goes on;",
             "frozen/mean juice = best order with each upgrade's least-mean-gold juice plan.", ""]
    for f in [OUT / "synth.jsonl", OUT / "real.jsonl"]:
        for line in f.read_text(encoding="utf-8").splitlines():
            r = json.loads(line)
            cp0 = r["cp0"]
            lines += [f"## {r['name']} ({f.stem})", "",
                      f"CP {cp0:.1f} to {r['cp_all']:.1f} if all done; mean cost of all {r['mean_total_gold'] / 1e6:.2f}M; "
                      f"unit {r['unit']} gold; {r['orders']} orders; tap states {r['tap_states']}; secs {json.dumps({k: round(v) for k, v in r['secs'].items()})}", "",
                      "| budget | best gain (CP) | full | commit | commit+drop | order+juice | frozen | frozen+skip | frozen/mean juice | frozen order |",
                      "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"]
            for row in r["rows"]:
                ref = row["full"] if "full" in row else max(row["commit"], row["drop"], row["frozen_skip"])
                gain = ref - cp0
                pct = lambda k: f"{100 * (row[k] - cp0) / gain:.2f}%" if k in row and gain > 1e-9 else "-"
                lines.append(f"| {row['frac']:.2f} ({row['budget_gold'] / 1e6:.2f}M) | {gain:.2f} | {pct('full')} | {pct('commit')} | {pct('drop')} | "
                             f"{pct('order_adaptive_juice')} | {pct('frozen')} | {pct('frozen_skip')} | {pct('frozen_mean_juice')} | {row['frozen_order']} |")
            lines.append("")
    (OUT / "report.md").write_text("\n".join(lines), encoding="utf-8", newline="\n")
    print("\n".join(lines))


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "synth":
        synth()
    elif cmd == "real":
        real(sys.argv[2:])
    elif cmd == "report":
        report()


# ---- two upgrades with owned materials (src/bin/owned.rs) ----
MATS = BASE + ["Glacier's Breath", "Lava's Breath"]


def owned_upgrade(piece, ui):
    t = 1 if piece == 5 else 0
    breath = [r for r in DATA["JUICE_BOOKS_AVAIL"] if r[0] == t and r[1] == 0 and r[2] == t and r[3] == ui + 1][0]
    juice = [0.0] * 9
    juice[7 + t] = breath[5]
    at = lambda k: DATA[k][t][ui] * 10
    return {"base": at("NORMAL_CHANCES"), "bonus": at("NORMAL_FAIL_BONUS"), "bonus_max": at("NORMAL_FAIL_BONUS_MAX"),
            "threshold": at("ARTISAN_THRESHOLD"), "tap": [DATA[COST[t]][m][ui] for m in range(7)] + [0, 0],
            "unlock": [DATA[UNLOCK[t]][m][ui] for m in range(7)] + [0, 0], "juice_rate": breath[4], "juice": juice}


def owned_case(name, ups, mats, others=None, owned=True):
    """ups = [(piece, ui)] x 2; mats = payload materials {label: {bound, roster, tradable, market_price}}"""
    lv = list(others or [19] * 6)
    sequential = ups[0][0] == ups[1][0]
    cp = []
    for done in range(4):
        x = list(lv)
        for b, (p, ui) in enumerate(ups):
            if done >> b & 1:
                x[p] = max(x[p], ui + 1)
            elif not sequential or b == 0:
                x[p] = ui
        cp.append(poc.cp_of(x))
    return {"name": name, "ups": [owned_upgrade(p, ui) for p, ui in ups], "sequential": sequential,
            "price": [mats[m]["market_price"] for m in MATS],
            "owned": [(mats[m]["bound"] + mats[m]["roster"] + mats[m]["tradable"]) if owned else 0 for m in MATS],
            "cp": cp, "budget_fracs": BUDGETS}


def owned_cases():
    ken = poc.payload()["materials"]
    sc = json.loads((ROOT / "research/optimizer/scenarios/real3/r3_f667ab09_30ac9a_f0_s1.json").read_text(encoding="utf-8"))["steps"][0]
    cases = [
        owned_case("W19-20 G19-20, Kenicards' stock", [(5, 19), (4, 19)], ken),
        owned_case("W19-20 G19-20, nothing owned", [(5, 19), (4, 19)], ken, owned=False),
        owned_case("G19-20 H19-20, Kenicards' stock", [(4, 19), (0, 19)], ken),
        owned_case("W19-21, Kenicards' stock", [(5, 19), (5, 20)], ken),
        owned_case("r3_f667ab09_30ac9a_f0 (P, G +22-23), its stock", [(3, 22), (4, 22)], sc["materials"], others=[22] * 6),
    ]
    OUT.mkdir(exist_ok=True)
    (OUT / "input_owned.json").write_text(json.dumps({"cases": cases}), encoding="utf-8")


def owned_report():
    lines = ["# Two upgrades with owned materials: results", "",
             "Leftovers worthless; everything past the stock bought at market. Adaptive = exact DP over both upgrades' taps,",
             "juiced taps and done flags (any upgrade, any time; a sequential pair in order). Frozen = per-tap juice plans",
             "(and an order for CP) fixed in advance, tuned by exact best responses from several starts.", ""]
    for line in (OUT / "owned.jsonl").read_text(encoding="utf-8").splitlines():
        r = json.loads(line)
        cp0 = r["cp0"]
        ga, gf = r["gold_adaptive"], r["gold_frozen"]
        lines += [f"## {r['name']}", "", f"Fixed goals (finish both), mean gold: adaptive {ga:,.0f}, frozen {gf:,.0f}, "
                  f"frozen costs {100 * (gf / ga - 1) if ga > 0 else 0:.3f}% more ({gf - ga:,.0f} gold). Tap states {r['states']}, {r['secs']:.0f}s.", "",
                  "| budget (x frozen mean gold) | adaptive gain (CP) | frozen | frozen, gold-optimal plans |", "| --- | --- | --- | --- |"]
        for row in r["rows"]:
            gain = row["adaptive"] - cp0
            pct = lambda k: f"{100 * (row[k] - cp0) / gain:.2f}%" if gain > 1e-9 else "-"
            lines.append(f"| {row['frac']:.2f} ({row['budget_gold'] / 1e6:.2f}M) | {gain:.2f} | {pct('frozen')} | {pct('frozen_gold_plans')} |")
        lines.append("")
    (OUT / "owned_report.md").write_text("\n".join(lines), encoding="utf-8", newline="\n")
    print("\n".join(lines))


if __name__ == "__main__" and sys.argv[1] == "owned":
    owned_cases()
elif __name__ == "__main__" and sys.argv[1] == "owned-report":
    owned_report()
