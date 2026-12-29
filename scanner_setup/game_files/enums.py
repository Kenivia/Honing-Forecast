"""
What the numbers in the client's tables mean: the game's own enums (EFGameMsg_Enums.xml), and which column uses which.

    python scanner_setup/game_files/enums.py AcquireLimit DirectShop      a table's columns, each value with its name and count
    python scanner_setup/game_files/enums.py --find refresh               enums by a part of their name or of a value's
    python scanner_setup/game_files/enums.py --client kr-2026-12-23 Item

From a script: enums.enum("moneytype")[2] == "trade_gold". A pairing marked "?" is a guess by name.
"""

import argparse
import re
from functools import cache

import history

# columns whose enum has another name, "Table.Column" or a column of any table; found by comparing the values
KNOWN = {
    "ClassifyType": "contentsmasktype",
    "NormalType": "dropentitytype",
    "NormalMoneyType": "moneytype",
    "CostType": "moneytype",
    "GainMoneyType": "moneytype",
    "RewardMoneyType": "moneytype",
    "CostMoneyType": "moneytype",
    "LowRankContentType": "zonelevelcontenttype",
    "CheckTargetType": "barterchecktargettype",
    "ZoneEpicGate.SecondaryKey": "zonelevel",
    "ZoneEpicGateCompanion.SecondaryKey": "zonelevel",
    "TrinityInfernoLucky.SecondaryKey": "trinityinfernoluckytype",
}


# enum name -> {number: value's name}
@cache
def enums(client="latest"):
    out = {}
    for name, value, index in re.findall(r'Type="([^"]*)" Name="([^"]*)" Index="(-?\d+)"', history.file(client, "EFGameMsg_Enums.xml").read_text(encoding="utf-8")):
        out.setdefault(name, {}).setdefault(int(index), value)
    return out


def enum(name, client="latest"):
    return enums(client)[name]


# the enum of a column and whether that is sure, by the client's habit of naming it <table><column> or <column>
def of_column(table, column, client="latest"):
    base = re.sub(r"\d$", "", column)
    known = KNOWN.get(f"{table}.{column}") or KNOWN.get(base)
    if known in enums(client):
        return known, True
    exact = (table + base).lower()
    if exact in enums(client):
        return exact, True
    if base.lower() in enums(client) and base not in ("Type", "Grade"):
        return base.lower(), False
    near = [name for name in enums(client) if name.endswith(base.lower()) and len(name) > len(base) and table.lower().startswith(name[: -len(base)])]
    return (max(near, key=len), False) if near and base != "SecondaryKey" else (None, False)


def describe(table, client):
    db = history.table(client, table)
    print(f"## {table}, {db.execute(f'select count(*) from {table}').fetchone()[0]} rows")
    for column in [row[1] for row in db.execute(f"pragma table_info({table})")]:
        name, sure = of_column(table, column, client)
        if not name:
            continue
        counts = db.execute(f"select [{column}], count(*) from {table} group by 1 order by 2 desc").fetchall()
        names = enum(name, client)
        # a guess that leaves values without a name is wrong
        if not sure and any(value not in names for value, _ in counts):
            continue
        print(f"{column}: {name}{'' if sure else ' ?'}  " + ", ".join(f"{value} {names.get(value, '-')} ({count})" for value, count in counts[:25]))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("tables", nargs="*")
    parser.add_argument("--find")
    parser.add_argument("--client", default="latest")
    args = parser.parse_args()
    client = history.resolve(args.client)
    for table in args.tables:
        describe(table, client)
    if args.find:
        for name, values in enums(client).items():
            if args.find.lower() in name or any(args.find.lower() in value for value in values.values()):
                print(name, values)


if __name__ == "__main__":
    main()
