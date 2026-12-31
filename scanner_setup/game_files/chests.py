"""
Writes scanner_setup/templates/chests.json and the art in scanner_setup/templates/ChestIcons: every chest in the game that opens,
through any number of chests inside it, to something in scanner_setup/templates/items.json or to gold or silver,
and every other chest that is drawn like one of those, marked "irrelevant".
Run extract.py first, and this again after a game patch or a change to items.json.

    python scanner_setup/game_files/chests.py

A row is one chest as the game has it: id, title, icon (the art's name), rarity, kind, the item
level it asks for, contents as [title, amount, id if it is a chest of this table], and "extra", how
many more rows its tooltip has for things that differ by class. Items that only differ in how they
are bound are one row, and "binds" has the ways; "content_binds" is there when something inside is
not bound to a character, with how each content is bound instead. Gold always has its own there:
a bar's from its item category, any other chest's tradable. Bars whose gold is bound differently
are separate rows, and a bar has "descs", its descriptions, which its tooltip is told by.
"chances" is there when something inside only comes with a chance: each content's in %, null for a certain one.
"top" rows can sit in a slot: they have an English name, are
not past their expiry date and are not of tiers 1 to 3. The others are only there for being inside
one. Chests with "Cube" or "Engraving" in their title never count as opening to a material.
An irrelevant row is there so that a slot holding it can be told from the chest it looks like. Its
contents are what its tooltip lists; "by_class" says they differ by class, and then they are every
title any class has.
Afterwards: python scanner_setup/templates/make_msg_pack.py, then pnpm run wasm.
"""

import json
import shutil
from datetime import date

from PIL import Image

from game import TEMPLATES, box, icon_art, icon_info, load_index, table, text

ART = TEMPLATES / "ChestIcons"
MONEY = {1: "Silver", 2: "Gold"}  # Item.GainMoneyType
BOUND = {1: "CharBound", 2: "RosterBound"}  # Item.BindTarget, of an item whose BindType is not 0
LOOSER = ["RosterBound", "Tradable"]  # than bound to a character, the least so first
# How a bar's gold is bound, by Item.Category: plain, deposit (two kinds), roster, character. Any other chest's can be traded.
GOLD_BANDS = {34300: "Tradable", 34301: "Tradable", 34302: "Tradable", 34303: "RosterBound", 34304: "CharBound"}
UNWANTED = ("Cube", "Engraving")  # in a chest's title: it is irrelevant, and so is what only it leads to
UNWANTED_ICONS = ("all_quest_02_184", "all_quest_02_196", "all_quest_02_198", "all_quest_02_199", "all_quest_02_226", "use_11_161", "use_11_162", "use_11_163")  # likewise, by its art

bare = lambda title: title.replace(" (Bound)", "")


# how an item is bound, by its row of Item
def bind(row):
    return BOUND[int(row["BindTarget"])] if int(row["BindType"]) else "Tradable"


# the table, the art its slots are drawn with, how many of it are irrelevant, and item -> the row it is part of
def build():
    materials = {row["title"] for row in json.loads((TEMPLATES / "items.json").read_text(encoding="utf-8"))}
    index = {item[0]: item for item in load_index()}
    items = {int(row["PrimaryKey"]): row for row in table("Item").execute("select * from Item")}

    # kind and contents of everything that opens; a bar of gold opens to its gold
    opens, unwanted, chances = {}, {}, {}
    for (item_id,) in table("RandomBoxBase").execute("select PrimaryKey from RandomBoxBase"):
        # some boxes are of no item
        if int(item_id) not in items:
            continue
        if index.get(int(item_id), (0, "", "", ""))[3] in UNWANTED_ICONS:
            continue
        kind, contents, by_class, chances[int(item_id)] = box(int(item_id))
        chest = (kind, [(content_id, bare(title), amount) for content_id, title, amount in contents], by_class)
        named = any(word in index.get(int(item_id), (0, ""))[1] for word in UNWANTED)
        (unwanted if named else opens)[int(item_id)] = chest
    bars = set()
    for item_id, row in items.items():
        if item_id not in opens and int(row["GainMoneyType"]) in MONEY and int(row["UseGainCount"]):
            bars.add(item_id)
            opens[item_id] =("ObtainAll", [(None, MONEY[int(row["GainMoneyType"])], int(row["UseGainCount"]))], [])

    # every title a chest opens to, all the way down
    leaves = {}

    def reach(item_id):
        if item_id not in leaves:
            leaves[item_id] = set()
            for content_id, title, _ in opens[item_id][1]:
                leaves[item_id] |= reach(content_id) if content_id in opens else {title}
        return leaves[item_id]

    # a chest with no material is only wanted when it is gold alone or silver alone
    wanted = {
        item_id
        for item_id, (_, _, by_class) in opens.items()
        if reach(item_id) & materials or (not by_class and reach(item_id) in ({"Gold"}, {"Silver"}))
    }

    today = date.today().isoformat()
    info = icon_info()

    def live(item_id):
        row = items[item_id]
        named = item_id in index and index[item_id][1] and not index[item_id][1].startswith("ZZZ")
        expired = row["ExpireDeadline"] and row["ExpireDeadline"][:10] < today
        return bool(named and not expired and index[item_id][3] in info)

    def top(item_id):
        return live(item_id) and int(items[item_id]["Tier"]) in (0, 4)

    # Items that read the same are one row, under the smallest id. What a chest holds is compared
    # after the chests inside it were merged, so this goes round until nothing merges.
    merged = {item_id: item_id for item_id in wanted}
    while True:
        rows, now = {}, {}
        for item_id in sorted(wanted):
            kind, contents, by_class = opens[item_id]
            extra = len(by_class)
            _, title, rarity, icon = index.get(item_id, (item_id, "", "common", ""))
            level = int(items[item_id]["ReUseBalanceLevel"])
            inside = [[name, amount, merged[content_id] if content_id in wanted else None] for content_id, name, amount in contents]
            bar = item_id in bars
            gold = GOLD_BANDS.get(int(items[item_id]["Category"]), "Tradable") if bar else "Tradable"
            key = json.dumps([bare(title), icon, rarity, kind, level, inside, extra, gold, chances.get(item_id)])
            row = rows.setdefault(key, {"id": item_id, "title": bare(title), "icon": icon, "rarity": rarity, "kind": kind})
            if level:
                row["level"] = level
            if extra:
                row["extra"] = extra
            row["top"] = row.get("top", False) or top(item_id)
            row["contents"] = inside
            if any(chances.get(item_id, [])):
                row["chances"] = chances[item_id]
            if bar:
                row["descs"] = sorted(set(row.get("descs", [])) | {text(items[item_id]["Desc"])})
            inside_binds = [bind(items[content_id]) if content_id in items else None for content_id, _, _ in contents]
            inside_binds = [gold if name == "Gold" else kind for kind, (_, name, _) in zip(inside_binds, contents)]
            row.setdefault("binds", []).append((top(item_id), bind(items[item_id]), inside_binds))
            now[item_id] = row["id"]
        if now == merged:
            break
        merged = now

    # only what a top row can reach is kept
    by_id = {row["id"]: row for row in rows.values()}
    kept, queue = set(), [row["id"] for row in by_id.values() if row["top"]]
    while queue:
        item_id = queue.pop()
        if item_id not in kept:
            kept.add(item_id)
            queue += [content[2] for content in by_id[item_id]["contents"] if content[2]]
    out = [by_id[item_id] for item_id in sorted(kept)]
    for row in out:
        # how the items that can sit in a slot are bound, or all of them when none can
        bound = [(kind, inside) for is_top, kind, inside in row["binds"] if is_top or not row["top"]]
        row["binds"] = sorted({kind for kind, _ in bound})
        # the tightest any of them has it; bound to a character is no looser than the chest
        loosest = [min((LOOSER.index(kind) if kind in LOOSER else -1 for kind in column)) for column in zip(*(inside for _, inside in bound))]
        golds = [name == "Gold" for name, _, _ in row["contents"]]
        if max(loosest, default=-1) >= 0 or any(golds):
            row["content_binds"] = [LOOSER[at] if at >= 0 else "CharBound" if gold else None for at, gold in zip(loosest, golds)]
        if not row["top"]:
            del row["top"]
            # no template is made for it
            del row["icon"], row["rarity"]

    # Whatever else is drawn like one of them, with what its tooltip lists. A row that differs by
    # class is there once for each title it has.
    templates = {(row["icon"], row["rarity"]) for row in out if row.get("top")}
    others = {}
    for item_id, (kind, contents, by_class) in sorted({**opens, **unwanted}.items()):
        if item_id in wanted or not live(item_id):
            continue
        _, title, rarity, icon = index[item_id]
        if (icon, rarity) not in templates:
            continue
        listed = [[name, amount, None] for _, name, amount in contents if name]
        listed += [[name, amount, None] for names, amount in by_class for name in names]
        # with nothing listed there is nothing to tell it by
        if not listed:
            continue
        row = {"id": item_id, "title": bare(title), "icon": icon, "rarity": rarity, "kind": kind}
        if int(items[item_id]["ReUseBalanceLevel"]):
            row["level"] = int(items[item_id]["ReUseBalanceLevel"])
        row["top"] = row["irrelevant"] = True
        if by_class:
            row["by_class"] = True
        row["contents"] = listed
        others.setdefault(json.dumps({**row, "id": 0}), row)
    out = sorted(out + list(others.values()), key=lambda row: row["id"])
    return out, templates, len(others), merged


def main():
    out, templates, others, _ = build()
    lines = ["  " + json.dumps(row, ensure_ascii=False) for row in out]
    (TEMPLATES / "chests.json").write_text("[\n" + ",\n".join(lines) + "\n]\n", encoding="utf-8", newline="\n")

    shutil.rmtree(ART, ignore_errors=True)
    ART.mkdir()
    icons = {icon for icon, _ in templates}
    for icon in icons:
        icon_art(icon).resize((64, 64), Image.Resampling.LANCZOS).save(ART / f"{icon}.png")
    tops = [row for row in out if row.get("top") and not row.get("irrelevant")]
    print(f"{len(out)} chests, {len(tops)} of them for slots and {others} irrelevant, {len(icons)} icons, {len(templates)} templates")


if __name__ == "__main__":
    main()
