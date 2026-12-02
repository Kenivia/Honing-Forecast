# One-off: the old local fetcher's files (ignored/data_fetcher) into the Worker's collected rows (D1 hf-market), filling only
# what the collector has not. Run: python scripts/market/backfill_collected.py [--local]
import json
import re
import sys
import time
from collections import defaultdict
from datetime import datetime, timezone

import requests

from dataset import ROOT, SRC, obj

LOCAL = "--local" in sys.argv
UPLOAD = json.load(open(ROOT / "ignored" / "market" / "upload.json"))
URL = ("http://127.0.0.1:8787" if LOCAL else UPLOAD["url"].rstrip("/")) + "/collected/import"
# rows[(table, source, region, grp, period)][key][index] = value
rows = defaultdict(lambda: defaultdict(dict))


def lines(name):
    with open(SRC / name, encoding="utf-8") as f:
        for line in f:
            yield json.loads(line)


# loa-buddy latest prices: the hour each fetch ran (local time on the old machine); untagged lines (before 2026-04-04) are NAE
for e in lines("market_data.jsonl"):
    t = datetime.fromisoformat(e["timestamp"]).astimezone(timezone.utc)
    row = rows[("hourly", "loa", e.get("region") or "nae", "all", t.strftime("%Y-%m-%d"))]
    for d in e["data"] or []:
        if d["price"] is not None:
            row[d["item_slug"]][t.hour] = d["price"]

# loa-buddy daily min / max / average; a later fetch of a day wins
for e in lines("history.jsonl"):
    for d in e["data"] or []:
        row = rows[("daily", "loa", e["region"], "all", d["day"][:7])]
        for m in ("min", "max", "avg"):
            if d[f"{m}_price"] is not None:
                row[f"{e['material']}/{m}"][int(d["day"][8:]) - 1] = d[f"{m}_price"]

# lostark.bible stats pages, keyed as collect.js parseBible
for e in lines("uwuowo.jsonl"):
    s = e["data"]
    at = re.search(r"generic:\{lastUpdate:new Date\((\d+)\)", s)
    if not at:
        continue
    day = datetime.fromtimestamp(int(at.group(1)) / 1000, timezone.utc).strftime("%Y-%m-%d")
    row = rows[("daily", "bible", "na+ce", "stats", day[:7])]
    i = int(day[8:]) - 1
    for unit, key in [("characters", "ilvlCounts"), ("rosters", "rosterIlvlCounts")]:
        m = re.search(key + r":(\[\[.*?\]\])", s)
        for b, n in json.loads(m.group(1)) if m else []:
            row[f"{unit}/{b}"][i] = n
    for b, per in obj(s, "classCounts").items():
        for c, n in per.items():
            row[f"class/{c}/{b}"][i] = n

headers = {"Authorization": f"Bearer {UPLOAD['token']}", "Content-Type": "application/json"}
with requests.Session() as http:
    for n, ((table, *keys), body) in enumerate(sorted(rows.items())):
        data = json.dumps({"table": table, "keys": keys, "set": body})
        r = http.post(URL, headers=headers, data=data, timeout=60)
        # the zone's WAF rate limit (10 s window) answers before the Worker
        while r.status_code == 429:
            time.sleep(12)
            r = http.post(URL, headers=headers, data=data, timeout=60)
        if r.status_code != 200:
            sys.exit(f"{table} {keys}: {r.status_code} {r.text[:200]}")
        if n % 100 == 0:
            print(n, "/", len(rows), table, *keys, flush=True)
print("done:", len(rows), "rows to", URL.split("/collected")[0])
