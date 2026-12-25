"""
Writes frontend/Data/shop_items.json ({item id: [title, "icon@rarity" or null]}) and public/Icons/Shop/<icon>.webp:
the English title and art of the items the Lost Ark Shop's products hold, for the Choices page's Shop tab to show what
is not a material (mounts, potions, tickets, random chests...) and each offer's art. The market scanner reads the
products and Mari's deals by packets, every entry with its id (currencies have Money ids, under 1000, and are left
out). Ids are taken from what was seen: the live /shop of each region and /mari, the passes kept in
ignored/market/passes, scans (passes before 2026-12-14) and the market crate's decoded capture. Run after scanner_setup/game_files/extract.py, and again when the shop lists new things.

    python scripts/game_files/shop_items.py
"""

import json
import sys
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "scanner_setup/game_files"))
from game import RARITIES, ROOT, icon_art, icon_info, table, text

OUT = ROOT / "public/Icons/Shop"
TABLE = ROOT / "frontend/Data/shop_items.json"
API = "https://api.honing-forecast.com"
REGIONS = ["nae", "euc"]
CAPTURE = ROOT / "crates/market/packets/captures/packet_products.json"


def walk(nodes, out):
    for node in nodes:
        if node.get("id", 0) >= 1000:
            out.add(node["id"])
        walk(node.get("contents") or [], out)


def shop_ids():
    ids = set()
    scans = [json.loads(p.read_text(encoding="utf-8")) for p in (ROOT / "ignored/market/passes").glob("*/*.json")]
    for path in (ROOT / "ignored/market/scans").glob("*.json"):
        for row in json.loads(path.read_text(encoding="utf-8")):
            scans.append(json.loads(row["scan"]) if isinstance(row["scan"], str) else row["scan"])
    for scan in scans:
        for product in ((scan.get("sections") or {}).get("shop") or {}).get("products") or []:
            walk(product["contents"], ids)
    get = lambda path: json.load(urllib.request.urlopen(urllib.request.Request(API + path, headers={"User-Agent": "shop-items"})))
    for region in REGIONS:
        for offer in get(f"/shop/{region}")["offers"]:
            walk(offer["contents"], ids)
    for deals in get("/mari").values():
        for deal in deals:
            walk(deal["contents"], ids)
    if CAPTURE.exists():
        for product in json.loads(CAPTURE.read_text(encoding="utf-8"))["products"]:
            walk(product["contents"], ids)
    return ids


def main():
    known = icon_info()
    items, unknown, missed = {}, [], []
    for id in sorted(shop_ids()):
        row = table("Item").execute("select Name, Icon, IconIndex, Grade from Item where PrimaryKey = ?", (id,)).fetchone()
        if not row:
            unknown.append(id)
            continue
        icon = f"{row['Icon']}_{row['IconIndex']}".lower()
        art = f"{icon}@{RARITIES[min(int(row['Grade']), 7)]}" if icon in known else None
        if not art:
            missed.append(id)
        items[str(id)] = [text(row["Name"]), art]
    OUT.mkdir(parents=True, exist_ok=True)
    icons = {art.split("@")[0] for _, art in items.values() if art}
    for icon in icons:
        icon_art(icon).save(OUT / f"{icon}.webp", "WEBP", quality=90)
    TABLE.write_text(json.dumps(items, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"{len(items)} items, {len(icons)} icons; without art: {missed}; not in the client: {unknown}")


if __name__ == "__main__":
    main()
