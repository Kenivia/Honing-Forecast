"""
Writes frontend/Data/shop_chests.json: the chests of chests.json that open to a material of items.json or gold, for
the Choices page's Shop tab to turn the shop's offers into materials. Run after chests.py.

    python scanner_setup/game_files/shop_chests.py

{id: [title, select_one, [[what, amount, title]], "icon@rarity" or null]}: titles without spaces (as the market scanner reads them), what is
a label, a chest id or null (anything else); the art is in scanner_setup/templates/ChestIcons/.
"""

import json

from game import ROOT

OUT = ROOT / "frontend/Data/shop_chests.json"
CHESTS = ROOT / "scanner_setup/templates/chests.json"
ITEMS = ROOT / "scanner_setup/templates/items.json"


def bare(title):
    return title.replace(" ", "")


def main():
    labels = {row["title"]: row["label"] for row in json.loads(ITEMS.read_text(encoding="utf-8"))}
    labels["Gold"] = "Gold"
    chests = {row["id"]: row for row in json.loads(CHESTS.read_text(encoding="utf-8"))}

    # whether a chest opens to a label, through the chests in it
    reach = {}

    def reaches(id):
        if id not in reach:
            reach[id] = False
            reach[id] = any(
                title.removesuffix(" (Bound)") in labels or (child in chests and reaches(child))
                for title, _, child in chests[id]["contents"]
            )
        return reach[id]

    out = {}
    for id, row in chests.items():
        if row.get("irrelevant") or not reaches(id):
            continue
        contents = []
        for title, amount, child in row["contents"]:
            label = labels.get(title.removesuffix(" (Bound)"))
            what = label or (child if child in chests and reaches(child) else None)
            contents.append([what, amount, bare(title)])
        art = f"{row['icon']}@{row.get('rarity', '')}" if row.get("icon") else None
        out[id] = [bare(row["title"]), row["kind"] == "SelectOne", contents, art]
    OUT.write_text(json.dumps(out, separators=(",", ":"), ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(out)} chests to {OUT}")


if __name__ == "__main__":
    main()
