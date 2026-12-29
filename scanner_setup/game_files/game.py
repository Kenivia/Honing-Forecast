"""
What the scripts here share: the tables and icon sheets extract.py pulls out of the installed game.
check.py points them at a folder of its own with GAME_FILES (what extract.py writes) and TEMPLATES (what the
generators write). CLIENT=<tag> reads a client of the history instead ("latest": its newest NA one). Without it this
is the client the scanner's files were last made from, which can be older than the installed one.
"""

import os
import re
import sqlite3
import struct
from functools import cache, lru_cache
from html import unescape
from pathlib import Path

import history
from PIL import Image

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
CLIENT = history.resolve(os.environ["CLIENT"]) if "CLIENT" in os.environ else None
FILES = history.SNAPSHOTS / CLIENT if CLIENT else Path(os.environ.get("GAME_FILES", HERE))
TEMPLATES = Path(os.environ.get("TEMPLATES", ROOT / "scanner_setup/templates"))
TABLES = FILES / "tables"  # EFTable_<name>.db and IconInfo.loa
ATLAS = FILES / "atlas"  # the icon sheets, as umodel exports them
FONTS = FILES / "fonts"  # Binaries/Fonts of font.lpk: the fonts and a FontMap.xml per language
RARITIES = ["common", "uncommon", "rare", "epic", "legendary", "relic", "ancient", "sidereal"]
KINDS = {2: "Random", 3: "SelectOne"}  # RandomBoxBase.Type; the others obtain all


def table_file(name):
    return history.file(CLIENT, f"TableData/EFTable_{name}.db") if CLIENT else TABLES / f"EFTable_{name}.db"


@cache
def table(name):
    connection = sqlite3.connect(f"file:{table_file(name).as_posix()}?immutable=1", uri=True)
    connection.row_factory = sqlite3.Row
    return connection


# RandomBoxEntity by PrimaryKey: unlike the other tables it has no index, and a query for each box takes minutes
@cache
def box_entities():
    out = {}
    for row in table("RandomBoxEntity").execute("select * from RandomBoxEntity"):
        out.setdefault(int(row["PrimaryKey"]), []).append(row)
    return out


# the English text behind a key, without its markup
@cache
def text(key):
    row = table("GameMsg").execute("select MSG from GameMsg_English where KEY = ?", (key,)).fetchone()
    return unescape(re.sub(r"<[^>]+>", "", row[0])).strip() if row else ""


# every item as (id, title, rarity, icon name)
@cache
def load_index():
    items = table("Item")
    items.execute(f"attach 'file:{table_file('GameMsg').as_posix()}?immutable=1' as msg")
    rows = items.execute(
        "select i.PrimaryKey, m.MSG, i.Grade, lower(i.Icon || '_' || i.IconIndex) "
        "from Item i join msg.GameMsg_English m on m.KEY = i.Name"
    )
    return [(item_id, title.strip(), RARITIES[min(int(grade), 7)], icon) for item_id, title, grade, icon in rows]


# icon name -> the items drawn with it
@cache
def by_icon():
    out = {}
    for item in load_index():
        out.setdefault(item[3], []).append(item)
    return out


CARDS = 32000  # Item.Category; a tooltip lists a card without the "Card" its title ends in


# an item's title as a chest's tooltip lists it
def listed(item_id):
    row = table("Item").execute("select Name, Category from Item where PrimaryKey = ?", (item_id,)).fetchone()
    # some contents name an item the client does not have
    if not row:
        return ""
    return text(row[0]).removesuffix(" Card") if int(row[1]) == CARDS else text(row[0])


# the columns of a contents row that hold one item id per class
@cache
def class_columns(name):
    columns = [row[1] for row in table(name).execute(f"pragma table_info({name})")]
    return [column for column in columns if column.endswith("Id") and column != "NormalId"]


# How a chest opens, what it holds as (id, title, amount), its rows that differ by class, each
# as (the titles it has for one class or another, amount), and the chance of each thing it holds in %,
# None for what is certain. A currency has no id.
def box(item_id):
    base = table("RandomBoxBase").execute("select * from RandomBoxBase where PrimaryKey = ?", (item_id,)).fetchone()
    if not base:
        return None, [], [], []
    rows = []
    if int(base["RandomBoxEntityId"]):
        rows += [(row, 1, None, "RandomBoxEntity") for row in box_entities().get(int(base["RandomBoxEntityId"]), [])]
    if int(base["DropIndex"]):
        for drop in table("DropBase").execute("select * from DropBase where PrimaryKey = ?", (base["DropIndex"],)):
            query = "select * from DropEntity where PrimaryKey = ?"
            # a drop is given Repetition times over
            chance = float(drop["Ratio"]) if float(drop["Ratio"]) < 100 else None
            rows += [(row, int(drop["Repetition"]) or 1, chance, "DropEntity") for row in table("DropEntity").execute(query, (drop["EntityIndex"],))]
    contents, by_class, chances = [], [], []
    for row, times, chance, source in rows:
        amount = int(row["NormalMinCount"]) * times
        if int(row["NormalId"]):
            contents.append((int(row["NormalId"]), listed(row["NormalId"]), amount))
        elif int(row["NormalMoneyType"]):
            name = table("Money").execute("select Name from Money where PrimaryKey = ?", (row["NormalMoneyType"],)).fetchone()
            contents.append((None, text(name[0]), amount))
        else:
            titles = {listed(row[column]) for column in class_columns(source) if int(row[column] or 0)}
            by_class.append((sorted(titles - {""}), amount))
            continue
        chances.append(chance)
    return KINDS.get(int(base["Type"]), "ObtainAll"), contents, by_class, chances


# icon name -> (sheet, x, y, width, height), from the game's own list, and the names of the icons it keeps
# encrypted: art of what is not released yet, on sheets that are not in the client's packages
@cache
def icon_list():
    data = (history.file(CLIENT, "XmlData/IconInfo.loa") if CLIENT else TABLES / "IconInfo.loa").read_bytes()
    offset = 16

    def string():
        nonlocal offset
        length = struct.unpack_from("<i", data, offset)[0]
        offset += 4 + length
        return data[offset - length : offset - 1].decode("latin1").lower()

    out, encrypted = {}, []
    for _ in range(struct.unpack_from("<i", data, 12)[0]):
        name, sheet = string(), string()
        rect = struct.unpack_from("<4i", data, offset)
        offset += 16
        string()  # the language, which the name ends with too
        key = string()
        offset += 4
        if key:
            encrypted.append(name.removesuffix(".png"))
        else:
            out[name.removesuffix(".png")] = (sheet, *rect)
    return out, encrypted


def icon_info():
    return icon_list()[0]


@cache
def sheets():
    return {path.stem.lower(): path for path in (history.atlas(CLIENT) if CLIENT else ATLAS).rglob("*.png")}


@lru_cache(maxsize=8)
def sheet(name):
    return Image.open(sheets()[name]).convert("RGBA")


# the art of an icon, as the English client draws it
def icon_art(name):
    info = icon_info()
    where, x, y, width, height = info.get(f"{name}_usa_english") or info[name]
    return sheet(where).crop((x, y, x + width, y + height))
