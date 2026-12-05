# Weekly income of one character by item level and date, per material, band (character-bound / roster-bound / tradable)
# and scope (character, or roster: once per roster, for processing later). Today's amounts (frontend/Data/
# income_community.json, income.json) rolled back with the dates of AI notes/Forecasting/Domain knowledge.md and the
# patch notes; what is not known is a parameter (PARAMS). Hell from hell.py.
import json
import re

import pandas as pd

from forecasting import hell, timeline
from forecasting.data import ROOT

D = pd.Timestamp
COMMUNITY = json.load(open(ROOT / "frontend" / "Data" / "income_community.json"))
GAME = json.load(open(ROOT / "frontend" / "Data" / "income.json"))
OLD = D("2000-01-01")  # out before the data starts

# when each Kurzan Front / Chaos Rift, Chaos Gate and hourglass tier reached the West
CONTENT_FROM = {1640: D("2024-10-09"), 1660: D("2024-10-09"), 1680: D("2025-01-22"), 1700: D("2025-05-21"),
                1720: D("2025-11-19"), 1730: D("2026-04-15"), 1750: D("2026-06-10"), 1770: D("2026-10-21")}
RAID_FROM = {"Act 4: Fortress of Destruction": D("2025-11-19"), "Denouement: Final Day": D("2025-11-19"),
             "Witch of Agony, Serca": D("2026-04-15"), "Horizon Cathedral": D("2026-06-17"),
             "Belgardin, Arbiter of Death": D("2026-10-21")}
# Chaos Gate: tradable shard pouches a run (mean of the range, in shards; S / M / L = 1000 / 2000 / 3000), breath 2-8 each
GATE = {1640: 4 * 1000, 1680: 2.5 * 2000, 1700: 2.5 * 3000, 1720: 3.5 * 3000, 1730: 4 * 3000, 1750: 4 * 3000, 1770: 5.5 * 3000}
# Chaos Gate character-bound gold a run from 2026-02-04 (KR notice 2025-12-10; 1720 a loakraken issue, backed by KR 1730
# going 3,000 -> 3,500 on 2026-01-07 (arca.live);
# 1730 / 1770 LoaGuard); below 1720 unknown
GATE_GOLD = {1720: 3000, 1730: 3500, 1770: 7000}
# Fate Ember harvest chest (1640-1719) by size
EMBER_CHEST = {"L": {"Shards": 4 * 3000, "Leaps": 120, "Red": 2500, "Blue": 5000},
               "M": {"Shards": 2 * 3000, "Leaps": 60, "Red": 1500, "Blue": 3000},
               "S": {"Shards": 1 * 3000, "Leaps": 30, "Red": 700, "Blue": 1400}}
# one player's embers by period, split at 2025-07-23 and 2026-04-15 (research/income/fate_embers/discord_drops.csv;
# the first period from 2025-01-01): play as (characters, days in the period, chaos days a week), 2025 12 characters
# 5 days, 2026 6 characters 6 days, to 2026-12-05; only gold and material chests used. 2025-11-19 to 12-31 (Kazeros
# final act, almost no chaos) left out, its drops and its days
EMBER_PERIODS = {OLD: dict(embers=620, play=[(12, 203, 5)], gold=1125.5e3, chests={"L": 6, "M": 26, "S": 136}),
                 D("2025-07-23"): dict(embers=404, play=[(12, 120, 5), (6, 104, 6)], gold=1336e3,
                                       chests={"L": 11, "M": 18, "S": 68}),
                 D("2026-04-15"): dict(embers=467, play=[(6, 234, 6)], gold=3710e3, chests={"L": 4, "M": 6, "S": 53})}


def rested(days):
    # unrested runs a week from chaos days played: a skipped day adds half a rest bonus, a full one doubles a run
    return days + min(days, (7 - days) / 2)


def ember(date):
    # (embers a run, gold an ember, material bag an ember) for the period's values
    y = EMBER_PERIODS[max(d for d in EMBER_PERIODS if d <= date)]
    rate = y["embers"] / sum(c * n / 7 * rested(d) for c, n, d in y["play"])
    bag = {}
    for size, n in y["chests"].items():
        for k, v in EMBER_CHEST[size].items():
            bag[k] = bag.get(k, 0) + v * n / y["embers"]
    return rate, y["gold"] / y["embers"], bag
SERCA = {"Red": "Serca Red", "Blue": "Serca Blue", "Leaps": "Serca Leaps", "Fusion": "Serca Fusion"}
# event shops (TjallingOtter's buyout sheets, Expert shop for Mokoko Bootcamp): once per roster, spread evenly over the
# event, roster-bound
SHOPS = pd.read_csv(ROOT / "research" / "forecasting" / "event_shops.csv", parse_dates=["start", "end"])
# what one item gives (EFTable_RandomBoxEntity): a bag, or (T4 pick, Serca pick) for selection chests offering both;
# support chest half Lava 3 / half Glacier 9
STONES = lambda n: ({"Red": 2 * n}, {"Serca Red": n})
GUARDS = lambda n: ({"Blue": 2 * n}, {"Serca Blue": n})
SHOP_BAG = {"Destiny Destruction Stone Pouch": {"Red": 75}, "Destiny Guardian Stone Pouch": {"Blue": 75},
            "Destiny Destruction Stone Pouch II": STONES(75), "Destiny Guardian Stone Pouch II": GUARDS(75),
            "Destiny Destruction Stone Pouch III": STONES(75), "Destiny Guardian Stone Pouch III": GUARDS(75),
            "Honing Leapstone Selection Chest VII": {"Leaps": 5}, "Honing Leapstone Selection Chest VIII": ({"Leaps": 10}, {"Serca Leaps": 5}),
            "Honing Leapstone Selection Chest IX": ({"Leaps": 10}, {"Serca Leaps": 5}),
            "Honing Shard Selection Chest III": {"Shards": 2000}, "Destiny Shard Pouch (M)": {"Shards": 2000},
            "Honing Support Selection Chest II": {"Lava's Breath": 1.5, "Glacier's Breath": 4.5},
            "Abidos Fusion Material Selection Chest": {"Fusion": 5}, "Honing Fusion Material Selection Chest": {"Fusion": 5},
            "Honing Fusion Material Selection Chest II": ({"Fusion": 10}, {"Serca Fusion": 5}),
            "Honing Fusion Material Selection Chest III": ({"Fusion": 10}, {"Serca Fusion": 5}),
            "Thick Gold Bar (Bound)": {"Gold": 1000}, "[Event] 10,000 Gold Bars": {"Gold": 10000}}
# the client has both a character- and a roster-bound "[Event] 10,000 Gold Bars"; which one Maharaka Returns sells is unchecked
SHOP_BAND = {"[Event] 10,000 Gold Bars": "character"}
# hell key tiers by the Paradise seasons (1750 assumed with season 4, the user)
HELL_FROM = {1640: D("2025-07-23"), 1680: D("2025-07-23"), 1700: D("2025-11-19"), 1730: D("2025-11-19"), 1750: D("2026-07-15")}
HELL = {}  # hell.table(), filled on first use
ROSTER = {"field boss", "event shop"}  # once per roster
CUBE_TICKET = "Ebony Cube Entrance Ticket"
# raid gold changes from the patch notes (raid totals, tradable share before; blank = split unchanged), newest first
GOLD_CHANGES = pd.read_csv(ROOT / "research" / "forecasting" / "raid_gold_changes.csv", parse_dates=["date"]).sort_values("date", ascending=False)
# Guardian Raid stones a run before 2026-02-04 (then removed); Nsbhyfr's sheets, unchanged 2024-12 to 2025-08. Krathios
# (1720) never measured: Drextalas times Drextalas / Skolakia per material (the user). Stones tradable, leapstones bound
GUARDIAN_OLD = {1640: {"Red": 96, "Blue": 292, "Leaps": 12}, 1680: {"Red": 147.7, "Blue": 448.5, "Leaps": 18.1},
                1700: {"Red": 187.3, "Blue": 569.3, "Leaps": 21}}
GUARDIAN_OLD[1720] = {k: v * v / GUARDIAN_OLD[1680][k] for k, v in GUARDIAN_OLD[1700].items()}
# Sevek Atun field boss a kill from 2026-02-04, tradable, once per roster (Nsbhyfr 2026-02 / 06; 1770 LoaGuard KR); below
# 1700 and before 2026-02-04 unknown
FIELD_BOSS = {1700: (timeline.BOUND, {"Red": 1231.1, "Blue": 3868.8, "Leaps": 99}),
              1720: (timeline.BOUND, {"Red": 1639, "Blue": 5014.7, "Leaps": 114.4}),
              1730: (timeline.SERCA, {"Serca Red": 496.3, "Serca Blue": 1546.9, "Serca Leaps": 41.2}),
              1750: (D("2026-06-10"), {"Serca Red": 705, "Serca Blue": 2185, "Serca Leaps": 49}),
              1770: (D("2026-10-21"), {"Serca Red": 1026, "Serca Blue": 3018, "Serca Leaps": 63})}

PARAMS = {
    "chaos_days": 7,  # Kurzan Front / Chaos Rift days a week, rest bonus by rested()
    "pre_bound_share": 0.5,  # Kurzan / Chaos stones before 2026-02-04 as a share of today's (the user: about doubled)
    "ember_scale_high": 1.5,  # Abundance / Emergency chests (1720+) against Harvest; unknown
    "gate_runs": 4,  # Chaos Gate days a week (Mon, Thu, Sat, Sun)
    "gate_breath": 5,  # each breath a gate run
    "cube_runs": 1,
    "raids": 3,  # newest raids entered, highest difficulty but Solo / Extreme, no bonus chests
    "guardian_runs": 7,  # Guardian Raids a week (rested counted as runs)
    "field_boss_runs": 3,  # Sevek Atun kills a week (Tue, Fri, Sun), rewards once per roster
    # hell keys a week, all rare (really top 10% 2 epic + 1 rare, top 30% 1 epic + 2 rare, the rest 3 rare)
    "hell_keys": 3,
}


def highest(rows, ilvl, date, released=lambda r: CONTENT_FROM.get(r["item_level"], OLD)):
    ok = [r for r in rows if r["item_level"] <= ilvl and released(r) <= date]
    return max(ok, key=lambda r: r["item_level"]) if ok else None


def gate_gold(raid, gold, date):
    # {band: gold} of one gate on a date: today's walked back through the later changes; bound gold keeps today's
    # character / roster split
    char, roster, tradable = gold
    raid_total = sum(sum(g["gold"]) for g in raid["gates"])
    rows = GOLD_CHANGES[(GOLD_CHANGES.group == raid["group"]) & (GOLD_CHANGES.difficulty == raid["difficulty"])]
    for r in rows[rows.date > date].itertuples():
        total = (char + roster + tradable) * r.before / raid_total  # the notes' totals do not always chain: trust "before"
        raid_total = r.before
        share = r.before_tradable if pd.notna(r.before_tradable) else tradable / (char + roster + tradable or 1)
        char_share = char / (char + roster) if char + roster else 0
        tradable = total * share
        char, roster = (total - tradable) * char_share, (total - tradable) * (1 - char_share)
    return {"character": char, "roster": roster, "tradable": tradable}


def gems(row):
    # a community row's gems as lv 1 equivalents (three of a level fuse into one of the next): mean of a range, the first
    # number when the wiki disagrees; a lvl-3 gem chest counted as one lvl-3 gem
    m = re.match(r"([\d.]+)(?:-([\d.]+))? lvl-(\d+)", row.get("gems", ""))
    if not m:
        return {}
    lo, hi, lvl = float(m[1]), float(m[2] or m[1]), int(m[3])
    return {"Gems": (lo + hi) / 2 * 3 ** (lvl - 1)}


def to_tier(bag, ilvl, date):
    # Serca materials at 1730+ once Serca is out, T4 ones otherwise; one Serca unit is five T4 units (CONVERTS_FROM)
    if ilvl >= 1730 and date >= timeline.SERCA:
        return {SERCA.get(k, k): v / 5 if k in SERCA else v for k, v in bag.items()}
    t4 = {v: k for k, v in SERCA.items()} | {"Serca Special Leap": "Special Leap"}
    return {t4.get(k, k): v * 5 if k in t4 else v for k, v in bag.items()}


def sources(date, ilvl, p=PARAMS):
    # (source, label, band, scope, units a week) for one character; band character / roster / tradable, scope roster
    # for once-per-roster sources. Materials of unknown binding are counted character-bound
    out = []
    add = lambda src, bag, band, n=1.0: out.extend((src, k, band, "roster" if src in ROSTER else "character", v * n)
                                                   for k, v in bag.items() if k != "Silver" and v)
    serca = ilvl >= 1730 and date >= timeline.SERCA
    runs = rested(p["chaos_days"])

    chaos = highest(COMMUNITY["chaos"], ilvl, date)
    if chaos:
        bag = dict(chaos["bag"])
        stones = {k: bag.pop(k) for k in ("Red", "Blue") if k in bag}
        bag = to_tier(bag, ilvl, date)
        add("chaos", bag, "character", runs)
        if date >= timeline.BOUND:
            add("chaos", stones, "character", runs)
        else:
            add("chaos", stones, "tradable", runs * p["pre_bound_share"])
        rate, gold, chest = ember(date)
        add("fate ember", {"Gold": gold}, "tradable", runs * rate)
        add("fate ember", to_tier(chest, ilvl, date), "tradable" if date >= timeline.BOUND else "character",
            runs * rate * (p["ember_scale_high"] if ilvl >= 1720 else 1))

    guardian = max([g for g in GUARDIAN_OLD if g <= ilvl and CONTENT_FROM[g] <= date], default=None)
    if guardian and date < timeline.BOUND:
        bag = dict(GUARDIAN_OLD[guardian])
        add("guardian", {"Leaps": bag.pop("Leaps")}, "character", p["guardian_runs"])
        add("guardian", bag, "tradable", p["guardian_runs"])
    shade = highest(COMMUNITY["guardian"], ilvl, date)
    if shade:
        add("guardian", gems(shade), "character", p["guardian_runs"])

    boss = max([b for b, (start, _) in FIELD_BOSS.items() if b <= ilvl and start <= date], default=None)
    if boss:
        add("field boss", to_tier(FIELD_BOSS[boss][1], ilvl, date), "tradable", p["field_boss_runs"])

    gate = max([g for g in GATE if g <= ilvl and CONTENT_FROM[g] <= date], default=None)
    if gate:
        add("chaos gate", {"Shards": GATE[gate], "Lava's Breath": p["gate_breath"], "Glacier's Breath": p["gate_breath"]}, "tradable", p["gate_runs"])
        gold = max([g for g in GATE_GOLD if g <= ilvl], default=None)
        if gold and date >= timeline.BOUND:
            add("chaos gate", {"Gold": GATE_GOLD[gold]}, "character", p["gate_runs"])

    cube = highest(COMMUNITY["cube"], ilvl, date, lambda r: OLD)
    if cube:
        cube_bag = to_tier(cube["bag"], ilvl, date) | gems(cube)
        add("cube", cube_bag, "character", p["cube_runs"])

    for r in SHOPS[(SHOPS.start <= date) & (date < SHOPS.end)].itertuples():
        n = r.qty * r.pack * (1 if r.limit == "weekly" else 7 / (r.end - r.start).days)
        bag = SHOP_BAG.get(r.item)
        if isinstance(bag, tuple):
            bag = bag[serca]
        if bag:
            add("event shop", to_tier(bag, ilvl, date), SHOP_BAND.get(r.item, "roster"), n)
        elif CUBE_TICKET in r.item and cube:
            add("event shop", cube_bag, "roster", n)

    tier = max([t for t in HELL_FROM if t <= ilvl and HELL_FROM[t] <= date], default=None)
    if tier:
        if not HELL:
            HELL.update(hell.table())
        bag = HELL[(tier, bool(date >= hell.STREAKS_FROM))]
        if bag:
            add("hell", to_tier(bag, ilvl, date), "character", p["hell_keys"])

    hourglass = highest(COMMUNITY["hourglass"], ilvl, date)
    if hourglass:
        sands = min(COMMUNITY["max_sand"], runs * COMMUNITY["sand_per_rift_run"])
        add("hourglass", hourglass["bag"] | gems(hourglass), "character", 1 + sands)

    groups = {}
    for r in GAME["raids"]:
        if r["item_level"] <= ilvl and RAID_FROM.get(r["group"], OLD) <= date and r["difficulty"] not in ("Solo", "Extreme"):
            groups.setdefault(r["group"], []).append(r)
    newest = sorted(groups.values(), key=lambda rs: -max(x["item_level"] for x in rs))[: p["raids"]]
    for rs in newest:
        raid = max(rs, key=lambda x: x["item_level"])
        for gate_ in raid["gates"]:
            add("raids", to_tier(gate_["mats"], ilvl, date), "character")
            for band, gold in gate_gold(raid, gate_["gold"], date).items():
                add("raids", {"Gold": gold}, band)
    return out


COLUMNS = ["source", "label", "band", "scope", "units"]


def weekly(date, ilvl, p=PARAMS):
    # units a week by label (rows) and band (columns)
    d = pd.DataFrame(sources(date, ilvl, p), columns=COLUMNS)
    return d.pivot_table(index="label", columns="band", values="units", aggfunc="sum")


def table(weeks, ilvls, p=PARAMS):
    # long table for every week and item level: week, ilvl, then COLUMNS
    return pd.DataFrame([(w, i, *s) for w in weeks for i in ilvls for s in sources(w, i, p)], columns=["week", "ilvl", *COLUMNS])
