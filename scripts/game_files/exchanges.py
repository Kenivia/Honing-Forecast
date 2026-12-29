"""
Writes research/income/exchanges.csv: every offer of the raid exchanges, the Clear Medal shop and the event shops, in
the newest NA client and the Korean one of Part 2. What it means: AI notes/Game/Exchanges.md.

    python scripts/game_files/exchanges.py
"""

import csv
import re
import sqlite3
import sys
from functools import cache
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scanner_setup/game_files"))
import history

CLIENTS = {"NA": "latest", "KR": "kr-2026-12-23"}
OUT = ROOT / "research/income/exchanges.csv"
# ItemAssemblyPack: the crafting windows of the raid NPCs
PACKS = {52327000: "Horizon Cathedral", 52800010: "Shadow raids", 40000000: "Kazeros Extreme", 67500000: "Ark Grid"}
NPC_SHOPS = {52325000: "Older Kazeros raids", 52326000: "Behemoth"}  # Shop
SHOPS = {90000: "Clear Medal", 3000: "Clear Medal", 2000: "Growth materials", 2100: "Pheyto Members", 2400: "Growth coins", 2500: "Companion expedition"}  # DirectShopMeta; event shops have dates and are found by them
PERIOD = {1: "day", 2: "week", 5: "once"}  # acquirelimitrefreshtype
BARTER = {1: "Silver", 7: "Gold", 14: "free"}  # shopbartertype, 3 is an item
BINDING = {(0, 0): "tradable", (2, 1): "character", (2, 2): "roster"}
MONEY = {1: "Silver", 2: "Gold", 14: "Honor Shard", 18: "Destiny Shard"}  # moneytype
# Part 2 items, which have no English text yet
ENGLISH = {
    "생명의 파괴석": "Destruction Stone (Part 2)", "생명의 수호석": "Guardian Stone (Part 2)", "루멘테르 융화 재료": "Fusion Material (Part 2)",
    "위대한 불씨": "Great Ember", "위대한 바늘": "Great Needle", "운명의 성장 주화": "Growth Coin", "장신구 마력핵": "Accessory Core",
    "보구 마력핵": "Treasure Core", "조율석": "Tuning Stone", "고대 무기": "Ancient Weapon", "고대 방어구": "Ancient Armour",
    "고대 보구": "Ancient Treasure", "고대 장신구": "Ancient Accessory", "페이토 눈꽃 토큰": "Pheyto Snowflake Token", " 조각": " Fragment",
}


@cache
def table(client, name):
    db = history.table(CLIENTS[client], name)
    db.row_factory = sqlite3.Row
    return db


def rows(client, name, where="", args=()):
    return table(client, name).execute(f"select * from {name} {where}", args).fetchall()


@cache
def texts(client):
    language = "English" if client == "NA" else "Korean"
    names = [r[0] for r in table(client, "GameMsg").execute("select name from sqlite_master where type = 'table' and name like 'GameMsg%'")]
    name = f"GameMsg_{language}" if f"GameMsg_{language}" in names else names[0]
    return {key.lower(): re.sub(r"<[^>]+>", "", msg or "").strip() for key, msg in table(client, "GameMsg").execute(f"select KEY, MSG from {name}")}


def text(client, key):
    return texts(client).get(str(key).lower(), "")


# (English name where there is one, binding)
@cache
def item(client, item_id):
    row = rows(client, "Item", "where PrimaryKey = ?", (item_id,))
    if not row:
        return f"? {item_id}", ""
    english = rows("NA", "Item", "where PrimaryKey = ?", (item_id,))
    name = text("NA", english[0]["Name"]) if english else ""
    if not name:
        name = text(client, row[0]["Name"])
        for korean, word in ENGLISH.items():
            name = name.replace(korean, word)
    return name.removesuffix(" (Bound)"), BINDING.get((int(row[0]["BindType"]), int(row[0]["BindTarget"])), "")


@cache
def box_entities(client):
    out = {}
    for row in rows(client, "RandomBoxEntity"):
        out.setdefault(int(row["PrimaryKey"]), []).append(row)
    return out


# what a chest gives: "one of" is the player's pick, "random" one draw. Contents by class are only counted
def contents(client, item_id):
    base = rows(client, "RandomBoxBase", "where PrimaryKey = ?", (item_id,))
    if not base:
        return ""
    entities = [(row, 1) for row in box_entities(client).get(int(base[0]["RandomBoxEntityId"]), [])]
    for drop in rows(client, "DropBase", "where PrimaryKey = ?", (base[0]["DropIndex"],)):
        entities += [(row, int(drop["Repetition"]) or 1) for row in rows(client, "DropEntity", "where PrimaryKey = ?", (drop["EntityIndex"],))]
    kind = {2: "random: ", 3: "one of: "}.get(int(base[0]["Type"]), "")
    names = []
    for row, times in entities:
        amount = int(row["NormalMinCount"]) * times
        if int(row["NormalId"]):
            names.append(f"{amount} {item(client, row['NormalId'])[0]}")
        elif int(row["NormalMoneyType"]):
            names.append(f"{amount} {MONEY.get(int(row['NormalMoneyType']), '?')}")
    if not names:
        return f"{kind}by class"
    return kind + (" / " if kind else " + ").join(names if len(names) <= 10 else [*names[:3], f"... ({len(names)})"])


def limit(client, index):
    row = rows(client, "AcquireLimit", "where PrimaryKey = ?", (index,))
    if not row:
        return ["", "", ""]
    return [int(row[0]["LimitCount"]), PERIOD.get(int(row[0]["RefreshType"]), row[0]["RefreshType"]), "roster" if int(row[0]["ExpeditionLimit"]) else "character"]


def price(client, kind, item_id, amount):
    return f"{int(amount)} {item(client, item_id)[0] if int(kind) == 3 else BARTER.get(int(kind), 'barter ' + str(kind))}"


def offer(client, exchange, tab, item_id, amount, cost, gold, level, limits, dates=("", "")):
    name, binding = item(client, item_id)
    return [client, exchange, tab, int(item_id), name, int(amount), binding, contents(client, item_id), cost, gold or "", level or "", *limits, *dates]


def crafting(client):
    for pack, exchange in PACKS.items():
        for entry in rows(client, "ItemAssemblyPack", "where PrimaryKey = ? order by SecondaryKey", (pack,)):
            for row in rows(client, "ItemAssembly", "where PrimaryKey = ?", (entry["AssemblyId"],)):
                used = [(row[f"MaterialId_{k:02}"], row[f"MaterialCount_{k:02}"]) for k in range(10)]
                cost = " + ".join(f"{int(n)} {item(client, i)[0]}" for i, n in used if int(i or 0))
                yield offer(client, exchange, text(client, row["TypeName"]), row["NormalId"], row["StackQty"], cost, int(row["Cost"]), int(row["Level"]), limit(client, row["LimitIndex"]))


def npc_shops(client):
    for shop, exchange in NPC_SHOPS.items():
        # a shop no NPC sells is a leftover
        if not rows(client, "ShopNpc", "where ShopId = ?", (shop,)):
            continue
        for row in rows(client, "Shop", "where PrimaryKey = ? order by cast(BarterItemIndex as int), SecondaryKey", (shop,)):
            limits = [int(row["LimitCount"]), "once", ""] if int(row["LimitCount"]) else limit(client, row["ShopLimitIndex"])
            cost = price(client, row["BarterType"], row["BarterItemIndex"], row["BarterQuantity"])
            yield offer(client, exchange, "", row["ItemIndex"], row["BundleAmount"], cost, 0, int(row["ConditionValue1"]), limits)


def direct_shops(client):
    for meta in rows(client, "DirectShopMeta"):
        dates = (meta["StartDate"] or "", meta["EndDate"] or "")
        exchange = SHOPS.get(int(meta["PrimaryKey"])) or (dates[0] and f"Event: {text(client, meta['ShopName'])}")
        if not exchange:
            continue
        for row in rows(client, "DirectShop", "where ShopMetaId = ? order by ShopTabIndex, SortOrder", (meta["PrimaryKey"],)):
            limits = limit(client, row["ShopLimitIndex"])
            if int(row["PurchaseLimit"]):
                limits = [int(row["PurchaseLimit"]), "once", "roster"]  # over the event
            level = int(row["ConditionValue1_1"]) if int(row["ConditionType1"]) == 1 else 0
            cost = price(client, row["BarterType"], row["BarterItemIndex"], row["BarterQuantity"])
            yield offer(client, exchange, text(client, row["ShopTabName"]), row["ItemIndex"], row["BundleAmount"], cost, 0, level, limits, dates)


def main():
    out = [row for client in CLIENTS for source in (crafting, npc_shops, direct_shops) for row in source(client)]
    with OUT.open("w", encoding="utf-8", newline="") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(["client", "exchange", "tab", "item_id", "item", "amount", "binding", "contents", "cost", "gold", "item_level", "limit", "period", "per", "start", "end"])
        writer.writerows(out)
    print(f"{len(out)} offers to {OUT}")


if __name__ == "__main__":
    main()
