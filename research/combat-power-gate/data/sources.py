"""Where Part 2 materials come from, out of a Part 2 client: python sources.py [tag in the game files' history] -> sources.json

Amounts by reward CP grade are lists from grade 1; the grades' lower bounds are reward_combat_power_tiers in tables.json, and the client
already has amounts up to grade 12.
"""
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SNAPSHOT = sys.argv[1] if len(sys.argv) > 1 else "kr-2026-12-23"
sys.path.insert(0, str(ROOT / "scanner_setup/game_files"))
import history  # noqa: E402

NAMES = {
    "생명의 파괴석 조각": "destruction stone shard", "생명의 수호석 조각": "guardian stone shard", "루멘테르 융화 재료 조각": "fusion shard",
    "보구 마력핵 조각": "treasure core shard", "장신구 마력핵 조각": "accessory core shard",
    "생명의 파괴석": "destruction stone", "생명의 수호석": "guardian stone", "루멘테르 융화 재료": "fusion", "장신구 마력핵": "accessory core",
    "보구 마력핵": "treasure core", "장신구 마력 제어기": "accessory line reroll", "보구 마력 제어기": "treasure line reroll",
    "고대 무기 조율석": "weapon tuning stone", "고대 방어구 조율석": "armour tuning stone", "고대 보구 조율석": "treasure tuning stone",
    "고대 장신구 조율석": "accessory tuning stone", "각인 비법서": "engraving manual", "운명의 성장 주화 I": "growth coin 1",
    "운명의 성장 주화 II": "growth coin 2", "1레벨 광휘의 보석": "level 1 gem", "페이토 눈꽃 토큰": "snow token", "클리어 메달": "clear medal",
    "고대의 백금화": "ancient platinum coin", "모험가의 두툼한 금괴 (귀속)": "1,000 bound gold", "대양의 주화": "ocean coin", "성장의 비약": "companion growth elixir",
}
MONEY = {1: "silver", 2: "gold"}


def rows(table, where=""):
    return [{k: v for k, v in dict(r).items() if v} for r in history.table(SNAPSHOT, table).execute(f"SELECT * FROM {table} {where}")]


MSG = {r["KEY"].lower(): re.sub("<[^>]+>", "", r.get("MSG", "")).strip() for r in rows("GameMsg")}
ITEM = {r["PrimaryKey"]: r for r in rows("Item")}
BOX = {r["PrimaryKey"]: r for r in rows("RandomBoxBase")}
BASE, ENTITY = defaultdict(list), defaultdict(list)
for r in rows("DropBase"):
    BASE[r["PrimaryKey"]].append(r)
for r in rows("DropEntity"):
    ENTITY[r["PrimaryKey"]].append(r)


def name(i):
    korean = MSG.get(ITEM[i]["Name"].lower(), str(i))
    return NAMES.get(korean, korean)


def drop(index):
    """(name, amount, first grade, last grade) of each thing a drop gives; gear by the class columns is left out."""
    for b in BASE[index]:
        for e in ENTITY[b["EntityIndex"]]:
            what = name(e["NormalId"]) if e.get("NormalId") else MONEY.get(e.get("NormalMoneyType"))
            if what:
                bar = re.match(r"([\d,]+) (?:귀속 )?골드", what)
                n = e.get("NormalMinCount", 1) * b.get("Repetition", 1) * (int(bar[1].replace(",", "")) if bar else 1)
                yield "gold" if bar else what, n, *(b.get(f"{m}RewardBattlePointGrade") or b.get(f"{m}ExpeditionRewardBattlePointGrade", 0) for m in ("Min", "Max"))


def by_grade(index):
    out = defaultdict(lambda: [0] * 12)
    for what, n, low, high in drop(index):
        for g in range(low, high + 1):
            if g:
                out[what][g - 1] += n
    return dict(out)


def total(index):
    return dict(sum((Counter({what: n}) for what, n, *_ in drop(index)), Counter()))


def offers(shop):
    limits = {r["PrimaryKey"]: r for r in rows("AcquireLimit")}
    return [{
        "item": name(r["ItemIndex"]), "count": r.get("BundleAmount", 1), "cost": r["BarterQuantity"],
        "with": name(r["BarterItemIndex"]) if r.get("BarterItemIndex", 0) > 1000 else "gold",
        "limit": r.get("PurchaseLimit") or (f"{limits[r['ShopLimitIndex']]['LimitCount']} a week" if r.get("ShopLimitIndex") else None),
    } for r in rows("DirectShop", f"WHERE ShopMetaId = {shop}")]


requests = {r["PrimaryKey"]: r for r in rows("CompanionRequestReward")}
missions = []
for r in rows("EventMissionObjective", "WHERE PrimaryKey = 36000 AND SecondaryKey > 1"):
    times = rows("CommonMission", f"WHERE PrimaryKey = {r['MissionId']}")[0].get("ObjCount", 1)
    missions.append([MSG[f"sys.arkboostplus.mission_name_{r['MissionId']}"], times, name(r["RewardItemId1"]), r["RewardItemCount1"]])
compass = defaultdict(list)
for r in rows("MysticTreasureReward", "WHERE PrimaryKey IN (4991, 4992)"):
    if amounts := by_grade(r["GoldGradeDropIndex"]):
        compass["character" if r["PrimaryKey"] == 4991 else "roster"].append(amounts)

out = {
    "_about": f"Part 2 material sources of the client {SNAPSHOT}, written by sources.py",
    "ark_booster": dict(sum((Counter(total(r["RewardDropBase1"])) for k, r in requests.items() if k >= 900000), Counter())),
    "ark_booster_plus": {cp: {"free": total(BOX[61106880 + i]["DropIndex"]), "premium": total(BOX[61106885 + i]["DropIndex"])}
                         for i, cp in enumerate((2000, 2500, 3250, 4000, 4500))},
    "ark_booster_plus_side_missions": missions,
    "request_weight": {"gear, each of 16": 25, "any other reward": 800},
    "request": {k: v for r in requests.values() if 1016 <= r["PrimaryKey"] < 2000 for k, v in by_grade(r["RewardDropBase1"]).items()},
    "compass_normal": compass,
    "paradise_by_level": {r["SecondaryKey"]: [by_grade(r[f"MainDropId{i}"]) for i in range(1, 21) if r.get(f"MainDropId{i}")]
                          for r in rows("TrinityInfernoReward", "WHERE PrimaryKey = 1200")},
    "frontier_first_clear": [total(BOX[76100000 + i]["DropIndex"]) for i in range(15)],
    "frontier_weekly_level_1_gems": [sum(total(BOX[76101090 + i]["DropIndex"]).values()) for i in range(15)],
    # one of the two a week, by the best stage
    "frontier_weekly_support": {side: [total(BOX[76101060 + 2 * i + k]["DropIndex"]) for i in range(15)] for k, side in enumerate(("gear", "accessory"))},
    # shards a minute for the roster; 1,000 make a stone or fusion, 2,000 a core
    "companion_expedition": {name(r["RewardItemID"]): {"from_stage": r["UnlockStage"], "a_minute": [r[f"RewardAmountGrade{g:02}"] for g in range(1, 13)]}
                             for r in rows("CompanionIdleGameMine") if r.get("RewardItemID")},
    "coin_shop": offers(2400), "growth_material_shop": offers(2000), "snow_festival_shop": offers(9999),
}
(Path(__file__).parent / "sources.json").write_text(json.dumps(out, ensure_ascii=False, indent=1), encoding="utf-8", newline="\n")
