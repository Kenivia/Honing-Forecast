"""Korean market prices of everything the gate problem buys: python prices.py -> prices.json

Reads what the site's collector stored in D1 hf-market today and yesterday (UTC); read only. A price is the median of the last 6 hourly lowest
listings, low and high the extremes of all hours read. A scroll with trades left counts at the cheapest of its variants.
"""
import json
import sys
from pathlib import Path
from statistics import median

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "scripts/market"))
from dataset import d1  # noqa: E402

MATERIALS = {66420011: "weapon stone", 66420012: "armour stone", 66420015: "fusion", 66420013: "ember", 66420014: "needle",
             66420001: "accessory core", 66420003: "treasure core"}
SLOTS = {6611273: "necklace", 6611274: "earring", 6611275: "ring"}
# gold for 100 crystals, bought at once: LOSPI on https://loatool.taeu.kr by hand, 2026-12-24 (the API has none)
CRYSTALS = 23800
GRADES = {"고급": "uncommon", "희귀": "rare", "영웅": "epic"}

catalog = {int(k): v for k, v in json.loads(d1("SELECT body FROM catalog WHERE source = 'kr'")[0]["body"]).items()}
keys = {r["id"]: r["key"] for r in d1("SELECT id, key FROM items")}
seen = {}  # id -> hour -> lowest price of any variant
for r in d1("SELECT hex(body) AS h FROM today WHERE region = 'kr' AND job = 'kr-market' ORDER BY day DESC LIMIT 2"):
    v, o = np.frombuffer(bytes.fromhex(r["h"]), dtype="<i4"), 0
    while o < len(v):
        key = keys[int(v[o])]
        if key.startswith("material/kr-"):
            hours = seen.setdefault(int(key[12:].split("-")[0]), {})
            for rec in v[o + 2 : o + 2 + v[o + 1]].reshape(-1, 18):
                if rec[2] > 0:
                    h = int(rec[0]) // 3600
                    hours[h] = min(hours.get(h, 1 << 40), int(rec[2]))
        o += 2 + int(v[o + 1])


def price(i):
    p = [x / 10 / catalog[i]["bundle"] for _, x in sorted(seen[i].items())]
    return {"price": median(p[-6:]), "low": min(p), "high": max(p)}


out = {"at": max(max(h) for h in seen.values()) * 3600, "region": "KR", "crystals": CRYSTALS, "materials": {n: price(i) for i, n in MATERIALS.items()},
       "gems": [price(65043000 + 10 * level) for level in range(1, 13)],
       "scrolls": {s: [price(10 * k + g) for g in range(6)] for k, s in SLOTS.items()}, "books": {}, "astrogems": {}}
for i, e in catalog.items():
    if i in seen and e["name"].startswith("유물 ") and e["name"].endswith(" 각인서"):
        out["books"][e["name"][3:-4]] = price(i)
    if i in seen and "의 젬 : " in e["name"]:
        out["astrogems"][f"{e['name']} {GRADES.get(e['grade'], e['grade'])}"] = price(i)
(HERE / "prices.json").write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf8", newline="\n")
print({k: len(v) for k, v in out.items() if isinstance(v, (dict, list))})
