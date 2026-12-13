"""
Honing, gems and prices of the characters behind gen.py's scenarios, for the default G (../README.md "The default G").

    python accounts.py prices   results/prices.json: current market prices of both regions (the site's own API)
    python accounts.py          results/tune_accounts.json and held_accounts.json, by the scenarios' ids
    then examples/floor.rs on each -> results/tune_floor.json (read by gem_tuning.rs), and
    python accounts.py report

Profiles don't show owned materials, so each character gets the bound and roster-bound stock of a real saved state
(analytics, real3) of the same gear tier: any character within 5 honing levels, or the 8 nearest, from the "dev"
rosters for the tuning half and the "test" ones for the held-out half.
"""

import collections
import json
import math
import random
import statistics as st
import sys
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT = HERE / "results"
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "honing_poc"))
import gen  # noqa: E402
import poc  # noqa: E402

API = "https://api.honing-forecast.com"
# base item level of the two T4 gear tiers, in the payload's tier order
BASES = [1590, 1675]
# profile slot (weapon, head, chest, pants, gloves, shoulders) -> piece_index
PIECE = [5, 0, 2, 3, 4, 1]
# Kenicards' lostark.bible page, 2026-12-09 (+19 everywhere, vambrace +0): main stat and weapon power honing does not give,
# and base attack % that is from neither gems nor the vambrace
MAIN_STAT, WEAPON_POWER, ATTACK = 707828, 229830, 1.5
# base attack % of a skill gem by level (ItemGradeOptionStatic)
GEM_ATTACK = [0, 0, 0.05, 0.1, 0.2, 0.3, 0.45, 0.6, 0.8, 1.0, 1.2]
VAMBRACE = (10500, 3500)  # its main stat and weapon power at +0
SLUGS = {
    "Serca Red": ("destiny-crystallized-destruction-stone", 100), "Serca Blue": ("destiny-crystallized-guardian-stone", 100),
    "Serca Leaps": ("great-destiny-leapstone", 1), "Serca Fusion": ("superior-abidos-fusion-material", 1),
    "Red": ("destiny-destruction-stone", 100), "Blue": ("destiny-guardian-stone", 100), "Leaps": ("destiny-leapstone", 1),
    "Fusion": ("abidos-fusion-material", 1), "Shards": ("destiny-shard-pouch-l", 3000),
    "Glacier's Breath": ("glaciers-breath", 1), "Lava's Breath": ("lavas-breath", 1),
    **{f"Scroll {k} {a}": (f"artisans-{s}-level-{k}", 1) for k in range(1, 5) for a, s in (("Weapon", "metallurgy"), ("Armor", "tailoring"))},
    **{f"{r} {a}": (f"{s}-hellfire-{r}", 1) for r in ("11-14", "15-18", "19-20") for a, s in (("Weapon", "metallurgy"), ("Armor", "tailoring"))},
    **{f"Enhanced 19-20 {a}": (f"enhanced-{s}-hellfire-19-20", 1) for a, s in (("Weapon", "metallurgy"), ("Armor", "tailoring"))},
    **{f"{r} {a}": (f"{s}-tremor-{r}", 1) for r in ("12-15", "16-19") for a, s in (("Weapon", "metallurgy"), ("Armor", "tailoring"))},
}


def prices():
    def get(path):
        req = urllib.request.Request(API + path, headers={"User-Agent": "python"})
        return json.load(urllib.request.urlopen(req, timeout=30))

    out = {}
    for region in ("nae", "euc"):
        raw = {x["item_slug"]: float(x["price"]) for x in get(f"/prices/{region}?items={','.join(sorted({s for s, _ in SLUGS.values()}))}")}
        gem = [[None] * 11 for _ in range(2)]
        for s in get(f"/latest/gems/{region}")["searches"]:
            if s["rows"]:
                gem[s["item"] == "doomfire"][s["gem_level"]] = min(r["buy_now"] for r in s["rows"] if r["buy_now"])
        out[region.upper()] = {"materials": {k: raw[s] / n for k, (s, n) in SLUGS.items()}, "gems": gem}
    (OUT / "prices.json").write_text(json.dumps(out, indent=1))


def stocks():
    """split -> tier -> [(mean honing level, character, labels, {material: (bound, roster-bound)})], a character's first state"""
    out = {"dev": [[], []], "test": [[], []]}
    seen = set()
    for f in sorted((ROOT / "research/optimizer/scenarios/real3").glob("*.json")):
        j = json.loads(f.read_text(encoding="utf-8"))
        s, who = j["steps"][0], (j["meta"]["roster"], j["meta"]["char"], j["steps"][0]["tier"])
        at = {}
        for u in s["upgrade_info"]:
            if u["is_normal_honing"] and u["piece_index"] < 6:
                at[u["piece_index"]] = min(at.get(u["piece_index"], 99), u["upgrade_index"])
        if who in seen or not at:
            continue
        seen.add(who)
        out[j["meta"]["split"]][s["tier"]].append((st.mean(at.values()), who, s["material_labels"], {k: (m["bound"], m["roster"]) for k, m in s["materials"].items()}))
    return out


def wear(p, honing, adv=0):
    """main stat or weapon power of a piece"""
    tier = p["tier"]
    table = GEAR[["lower", "upper"][tier]]
    table = table["weapon_power"] if p["piece"] == 5 else table["main_stat"][poc.PIECES[p["piece"]]]
    return table[str(BASES[tier] + 5 * honing + (adv if tier == 0 else 0))]


def upgrade(piece, index, normal=True):
    return {"piece_index": piece, "upgrade_index": index, "is_normal_honing": normal, "starting_artisan": 0.0, "starting_num_taps": 0,
            "state": None, "unlocked": False, "adv_progress": None if normal else [0, 0, False, False], "double_balls": False}


def payload(tier, labels, own, price):
    mats = {}
    for k in labels:
        x = price["materials"].get(k, 0.0)
        mats[k] = {"bound": own[k][0], "roster": own[k][1], "tradable": 0.0, "taxed_price": 0.95 * x, "market_price": x}
    return {"material_labels": labels, "materials": mats, "plans": [["Worthless", "Worthless", "TaxedSell"]], "optimizer_plan": 0,
            "upgrade_info": [], "special_budget": 0, "special_state": None, "tier": tier, "express_event": False,
            "min_resolution": 1, "num_threads": 1, "adv_cache": None}


def log_attack(ms, wp, vambrace, gems):
    """ln of base attack: main stat and weapon power without the vambrace's, its level (None: not worn), base attack % of gems"""
    flat = breaks = 0
    if vambrace is not None:
        v = GEAR["vambrace"]
        ms, wp, flat = ms + VAMBRACE[0] + v["main_stat"][vambrace], wp + VAMBRACE[1] + v["weapon_power"][vambrace], v["flat"][vambrace]
        breaks = min(3, max(0, vambrace // 5 - 1))
    return math.log(math.sqrt(ms * wp / 6) + flat) + math.log(100 + ATTACK + gems + breaks)


def others():
    """main stat and weapon power of neither the honed pieces nor the vambrace"""
    ms = sum(wear({"piece": p, "tier": 1}, 19) for p in range(5))
    return MAIN_STAT - ms - VAMBRACE[0], WEAPON_POWER - wear({"piece": 5, "tier": 1}, 19) - VAMBRACE[1]


def account(d, i, stock, price, rng):
    pieces = [{"piece": PIECE[p["slot"]], "tier": BASES.index(p["base"]), "honing": p["honing"], "adv": p["adv"]}
              for p in d["pieces"] if p["base"] in BASES]
    now = {p["piece"]: wear(p, p["honing"], p["adv"]) for p in pieces}
    ms, wp = others()
    ms += sum(v for k, v in now.items() if k < 5)
    # an Esther weapon (no honing here) counts as a +25 one
    wp += now.get(5, poc.WP(25))
    vamb, gems = d["vambrace"], sum(GEM_ATTACK[g["level"]] for g in d["gems"])
    base = log_attack(ms, wp, vamb, gems)
    tiers = []
    for tier in (0, 1):
        mine = [p for p in pieces if p["tier"] == tier]
        nxt = []
        for p in mine:
            steps = [(True, p["honing"], p["honing"] + 1, p["adv"])] if p["honing"] < 25 else []
            if tier == 0 and p["adv"] < 40 and p["adv"] % 10 == 0:
                steps.append((False, p["adv"] // 10, p["honing"], p["adv"] + 10))
            for normal, index, honing, adv in steps:
                more = wear(p, honing, adv) - now[p["piece"]]
                to = log_attack(ms, wp + more, vamb, gems) if p["piece"] == 5 else log_attack(ms + more, wp, vamb, gems)
                nxt.append([[upgrade(p["piece"], index, normal)], 100 * (to - base)])
        # the vambrace's next level, and the next two that end in 5 or 0, where its flat attack and limit breaks are
        if tier == 1 and vamb is not None:
            for to in sorted({vamb + 1, *(x for x in (5, 10, 15, 20, 25) if x > vamb)})[:3]:
                if to <= 25:
                    nxt.append([[upgrade(6, k) for k in range(vamb, to)], 100 * (log_attack(ms, wp, to, gems) - base)])
        if not nxt:
            continue
        level = st.mean(p["honing"] for p in mine)
        near = sorted(stock[tier], key=lambda s: abs(s[0] - level))
        near = [s for i, s in enumerate(near) if i < 8 or abs(s[0] - level) <= 5]
        _, _, labels, own = rng.choice(near)
        tiers.append({"next": nxt, "payload": payload(tier, labels, own, price)})
    # +24 to +25 gloves, the armour piece worth the most CP, with nothing owned
    gain = wear({"piece": 4, "tier": 1}, 25) - wear({"piece": 4, "tier": 1}, 24)
    labels = stock[1][0][2]
    last = {"next": [[[upgrade(4, 24)], 100 * (base - log_attack(ms - gain, wp, vamb, gems))]], "payload": payload(1, labels, {k: (0, 0) for k in labels}, price)}
    gems = [{k: g[k] for k in ("level", "damage", "bound")} for g in d["gems"]]
    attack = ATTACK + (min(3, max(0, vamb // 5 - 1)) if vamb is not None else 0)
    return {"id": i, "region": d["region"], "honing": tiers, "last": last, "gems": gems, "attack": attack, "ilvl": d["ilvl"], "cp": d["cp"]}


def build():
    global GEAR
    GEAR = json.loads((HERE.parent / "game_data.json").read_text(encoding="utf-8"))["gear"]
    price, stock = json.loads((OUT / "prices.json").read_text()), stocks()
    for name, rows in gen.sets().items():
        rng = random.Random(name)
        split = {"tune": "dev", "held": "test"}[name]
        done = [account(d, s["id"], stock[split], price[d["region"]], rng) for s, d in rows]
        (OUT / f"{name}_accounts.json").write_text(json.dumps({
            "accounts": done, "gem_price": {r: p["gems"] for r, p in price.items()}}))
        print(name, len(done))


def report():
    floor = json.loads((OUT / "tune_floor.json").read_text())
    acc = {a["id"]: a for a in json.loads((OUT / "tune_accounts.json").read_text())["accounts"]}
    q = lambda x: " / ".join(f"{v / 1e3:,.0f}" for v in st.quantiles(x, n=4))
    by = collections.defaultdict(list)
    for i, f in floor.items():
        by[max(b for b in gen.BANDS[:-1] if acc[int(i)]["ilvl"] >= b)].append(f)
    print("gold per 1% CP, thousands: quartiles over characters\n")
    print("| Band | Characters | Default G | Set by a gem | Cheapest gem | Cheapest honing | Cheapest honing, no stock |\n|" + " --- |" * 7)
    for band, fs in sorted(by.items()):
        low = lambda key, system: [min(x["g"] for x in f[key] if x["system"] == system) for f in fs if any(x["system"] == system for x in f[key])]
        print(f"| {band} | {len(fs)} | {q([f['stock'][0]['g'] for f in fs if f['stock']])} | "
              f"{sum(f['stock'][0]['system'] == 'gem' for f in fs if f['stock']) / len(fs):.0%} | {q(low('stock', 'gem'))} | "
              f"{q(low('stock', 'honing'))} | {q(low('bare', 'honing'))} |")


if __name__ == "__main__":
    {"": build, "prices": prices, "report": report}[sys.argv[1] if len(sys.argv) > 1 else ""]()
