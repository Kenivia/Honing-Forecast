# Every price and population source as one long table: research/income/market_dataset/market.parquet. Run: pnpm market-dataset [--full]
# Rebuilt each run from a local copy of D1 hf-market's series (series.sqlite: the scanner's passes and the collector's
# sources), pulled incrementally; --full pulls it again from the start.
import gzip
import json
import re
import sqlite3
import subprocess
import sys
import time
from pathlib import Path

import numpy as np
import pandas as pd

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "research" / "income" / "data_fetcher"  # only the gap estimate's frozen files are still read from here
OUT = ROOT / "research" / "income" / "market_dataset"
LOCAL = OUT / "series.sqlite"
PAGE_BYTES = 5_000_000
PATCH = pd.Timestamp("2026-10-21 07:00")  # Belgardin; lostark.bible rebuilt its combat power samples after it
COLUMNS = ["time", "source", "region", "item", "metric", "ilvl", "value"]


def slug(name):
    # loa-buddy's slug of an in-game name, as the Worker makes it
    return re.sub(r"^-|-$", "", re.sub(r"[^a-z0-9]+", "-", name.lower().replace("'", "")))


def frame(rows, **const):
    df = pd.DataFrame(rows, columns=[c for c in COLUMNS if c not in const])
    for k, v in const.items():
        df[k] = v
    return df[COLUMNS]


# ---- the series (D1 hf-market, cloudflare/series.js), copied into series.sqlite


def d1(sql, db="hf-market"):
    cmd = ["node", "node_modules/wrangler/bin/wrangler.js", "d1", "execute", db, "--remote", "--json", "--config", "cloudflare/wrangler.toml", "--command", sql]
    for attempt in range(3):
        r = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, encoding="utf-8", shell=sys.platform == "win32")
        if r.returncode == 0:
            return json.loads(r.stdout)[0]["results"]
        time.sleep(3)  # a freshly refreshed OAuth token is sometimes refused once
    raise RuntimeError(r.stderr)


def local_db():
    c = sqlite3.connect(LOCAL)
    c.execute("CREATE TABLE IF NOT EXISTS series (region TEXT, key TEXT, month TEXT, packed INTEGER, updated INTEGER, body BLOB, PRIMARY KEY (region, key, month))")
    c.execute("CREATE TABLE IF NOT EXISTS today (job TEXT, region TEXT, day TEXT, key TEXT, body BLOB)")
    c.execute("CREATE TABLE IF NOT EXISTS stats (day TEXT PRIMARY KEY, body TEXT)")
    return c


def pull_series(full=False):
    # series rows written since the newest kept (all with --full), every today row (split per item), stats, the KR catalog
    if full:
        LOCAL.unlink(missing_ok=True)
    c = local_db()
    since = c.execute("SELECT COALESCE(MAX(updated), 0) FROM series").fetchone()[0]
    # pages of up to PAGE_BYTES of blobs (at least one row), after the last row taken
    n, after = 0, f"s.updated > {since}"
    while True:
        page = d1(
            "SELECT * FROM (SELECT s.region, s.item, i.key, s.month, s.packed, s.updated, hex(s.body) AS h, "
            "SUM(length(s.body)) OVER (ORDER BY s.updated, s.region, s.item, s.month) - length(s.body) AS before "
            f"FROM series s JOIN items i ON i.id = s.item WHERE {after}) WHERE before < {PAGE_BYTES} OR before = 0 "
            "ORDER BY updated, region, item, month"
        )
        if not page:
            break
        c.executemany("INSERT OR REPLACE INTO series VALUES (?, ?, ?, ?, ?, ?)", [(r["region"], r["key"], r["month"], r["packed"], r["updated"], bytes.fromhex(r["h"])) for r in page])
        n += len(page)
        r = page[-1]
        after = f"(s.updated, s.region, s.item, s.month) > ({r['updated']}, '{r['region']}', {r['item']}, '{r['month']}')"
    keys = {r["id"]: r["key"] for r in d1("SELECT id, key FROM items")}
    c.execute("DELETE FROM today")
    for r in d1("SELECT job, region, day, hex(body) AS h FROM today"):
        v = np.frombuffer(bytes.fromhex(r["h"]), dtype="<i4")
        by = {}
        o = 0
        while o < len(v):
            by.setdefault(int(v[o]), []).append(v[o + 2 : o + 2 + v[o + 1]])
            o += 2 + int(v[o + 1])
        c.executemany("INSERT INTO today VALUES (?, ?, ?, ?, ?)", [(r["job"], r["region"], r["day"], keys[i], np.concatenate(recs).tobytes()) for i, recs in by.items()])
    c.executemany("INSERT OR REPLACE INTO stats VALUES (?, ?)", [(r["day"], r["body"]) for r in d1("SELECT day, body FROM stats")])
    c.commit()
    print(f"hf-market: {n} series rows since {since}")
    catalog = json.loads(d1("SELECT body FROM catalog WHERE source = 'kr'")[0]["body"])
    slugs = kr_slugs()
    df = pd.DataFrame([(i, slugs.get(i, f"kr/{i}"), e["name"], e["grade"], e["bundle"], e["cat"]) for i, e in catalog.items()], columns=["id", "item", "name", "grade", "bundle", "category"])
    df.to_parquet(OUT / "kr_catalog.parquet", index=False)


def kr_slugs():
    # The site's items by KR market id, as the Worker's KR_SLUGS
    js = (ROOT / "cloudflare" / "kr.js").read_text(encoding="utf-8")
    block = js[js.index("KR_SLUGS = {") :]
    return dict(re.findall(r'(\d+): "([a-z0-9-]+)"', block[: block.index("};")]))


def metrics(kind):
    # each field's metric name, in series.js order
    if kind == "material":
        depth = [m for i in range(5) for m in ((f"price_{i + 1}", f"qty_{i + 1}") if i else ("lowest", "lowest_qty"))]
        return depth + ["available", "recent", "avg", "min", "max", "count"]
    if kind == "gem":
        rows = [m for i in range(10) for m in ("lowest" if i == 0 else f"buy_now_{i + 1}", f"min_bid_{i + 1}", f"left_{i + 1}")]
        return rows + ["listings"]
    return [f"{side}/{m}_{i + 1}" for side, n, ms in (("crystal_purchase", 5, ("price", "qty")), ("royal_sale", 5, ("price", "qty")), ("recent", 8, ("price", "crystals"))) for i in range(n) for m in ms]


def item_name(key):
    # the dataset's item names: the slug, KR items outside the site kr/<id>, gems gem/<slug>, the exchange "exchange"
    kind, rest = key.split("/", 1)
    if kind == "material":
        return f"kr/{rest[3:]}" if rest.startswith("kr-") else rest
    return "exchange" if kind == "exchange" else key


SOURCES = {(0, False): "scanner pass", (0, True): "scanner daily", (1, False): "loa-buddy hourly", (1, True): "loa-buddy daily", (2, False): "kr market", (2, True): "kr daily", (3, False): "lostark.pro", (4, True): "loachart daily"}


def series_frame():
    # Every record as long rows; a later record of the same item, time and source replaces an earlier one. Day records are
    # dated as their source does (KR: KST), other times naive UTC.
    c = local_db()
    blobs = {}
    for region, key, packed, body in c.execute("SELECT region, key, packed, body FROM series ORDER BY month"):
        blobs.setdefault((region, key), []).append(gzip.decompress(body) if packed else body)
    for region, key, body in c.execute("SELECT region, key, body FROM today ORDER BY day"):
        blobs.setdefault((region, key), []).append(body)
    parts = []
    for (region, key), bodies in blobs.items():
        kind = key.split("/")[0]
        names = metrics(kind)
        a = np.frombuffer(b"".join(bodies), dtype="<i4").reshape(-1, 2 + len(names))
        a = pd.DataFrame(a).drop_duplicates([0, 1], keep="last").to_numpy()
        src, day = a[:, 1] & 255, (a[:, 1] & 256) > 0
        t = pd.to_datetime(a[:, 0] + np.where(day & np.isin(src, (2, 4)), 9 * 3600, 0), unit="s")
        t = t.where(~day, t.normalize())
        source = pd.Series([SOURCES[(s, d)] for s, d in zip(src, day)])
        for f, name in enumerate(names):
            keep = a[:, 2 + f] != -1
            if keep.any():
                parts.append(pd.DataFrame({"time": t[keep], "source": source[keep].values, "region": region, "item": item_name(key), "metric": name, "value": a[keep, 2 + f] / 10}))
    df = pd.concat(parts, ignore_index=True)
    df["ilvl"] = None
    return df[COLUMNS]


def parse_prices():
    df = series_frame()
    df = df[(df["source"] == "loa-buddy daily") & (df["metric"] == "avg")].rename(columns={"value": "price"})
    return df[["region", "item", "time", "price"]].sort_values("time").reset_index(drop=True)


# ---- lostark.bible population


def obj(s, key):
    # A JS object literal from SvelteKit SSR data, as a dict
    c = s.find(key + ":")
    i = s.index("{", c)
    d = 0
    for k in range(i, len(s)):
        d += s[k] == "{"
        d -= s[k] == "}"
        if d == 0:
            break
    return json.loads(re.sub(r'([{,])([A-Za-z_]\w*):', r'\1"\2":', s[i : k + 1]))


def stats_pages():
    # lostark.bible /stats/generic, NA + CE together, a page a day: (day, {unit: {ilvl: count at or above}}, total per unit, classCounts)
    days = {pd.Timestamp(day): json.loads(body) for day, body in local_db().execute("SELECT day, body FROM stats")}
    pages = []
    for t in sorted(days):
        at_least, totals, classes = {}, {}, {}
        for unit in ("characters", "rosters"):
            # 10-ilvl brackets, 0 = below the lowest
            counts = [(int(k.split("/")[1]), n) for k, n in days[t].items() if k.startswith(unit + "/")]
            totals[unit] = sum(c for _, c in counts)
            at_least[unit] = {b: sum(c for x, c in counts if x >= b) for b, _ in counts if b > 0}
        # classCounts is cumulative per class and reaches higher than the top bracket
        for k, n in days[t].items():
            if k.startswith("class/"):
                c, b = k[6:].rsplit("/", 1)
                classes.setdefault(b, {})[c] = n
        for b, per in classes.items():
            if int(b) > 0:
                at_least["characters"].setdefault(int(b), sum(per.values()))
        pages.append((t, at_least, totals, classes))
    return pages


def parse_population():
    rows = [(t, unit, b, 100 * n / totals[unit]) for t, at_least, totals, _ in stats_pages() for unit in at_least for b, n in at_least[unit].items()]
    return pd.DataFrame(rows, columns=["time", "unit", "ilvl", "share"])


def bible_stats():
    rows = []
    for t, at_least, totals, classes in stats_pages():
        for unit in at_least:
            rows.append((t, unit, "total", None, totals[unit]))
            for b, n in at_least[unit].items():
                rows += [(t, unit, "at_least", b, n), (t, unit, "share_at_least", b, 100 * n / totals[unit])]
        for b, per in classes.items():
            if int(b) > 0:
                rows += [(t, f"class/{c}", "at_least", int(b), n) for c, n in per.items()]
    return frame(rows, source="bible stats", region="na+ce")


def cpd_at_least(dist):
    # Both combat power types of one class over 10-ilvl brackets, as count at or above each bracket
    per = {}
    for k, v in dist.items():
        _, b = k.split("-")
        if b != "all":
            per[int(b)] = per.get(int(b), 0) + v["count"]
    return {b: sum(c for x, c in per.items() if x >= b) for b in per}


def parse_estimate():
    # Characters' share at or above X through the stats gap, from per-class combat power samples:
    #  estimate: own daily bard sample, scaled to the stats page's bards (at the last page before), bards -> all classes and 1700+ share interpolated between the stats pages around the gap
    #  check: archived character pages of nearly every class on one day, summed, same bard scaling
    # Both run ~1-2 points low unscaled at 1720+; verified against stats pages and each other (within ~0.5 points)
    pages = stats_pages()
    own = []
    with open(SRC / "uwuowo2.jsonl", encoding="utf-8") as f:
        for line in f:
            e = json.loads(line)
            t = pd.Timestamp(e["timestamp"])
            if t < PATCH:
                own.append((t, cpd_at_least(obj(e["data"], "combatPowerDistribution")["bard"])))
    before = max((p for p in pages if p[0] <= own[0][0]), key=lambda p: p[0])
    after = min((p for p in pages if p[0] >= PATCH), key=lambda p: p[0])
    xs = [x for x in range(1720, 1820, 20) if str(x) in before[3] and str(x) in after[3]]

    def cond(at_least, x):
        return at_least.get(x, 0) / at_least[1700]

    def stat(page, x, cls=None):
        per = page[3]
        return per[str(x)].get(cls, 0) / per["1700"][cls] if cls else sum(per[str(x)].values()) / sum(per["1700"].values())

    def interp(t, f):
        w = (t - before[0]) / (after[0] - before[0])
        return f(before) * (1 - w) + f(after) * w

    scale = {x: stat(before, x, "bard") / cond(own[0][1], x) for x in xs}

    def share(t, c, x, bard=True):
        to_all = interp(t, lambda p: stat(p, x) / stat(p, x, "bard")) if bard else 1
        base = interp(t, lambda p: p[1]["characters"][1700] / p[2]["characters"])
        return 100 * c * scale[x] * to_all * base

    rows = [(t, x, share(t, cond(a, x), x), "estimate") for t, a in own for x in xs]
    days = {}
    with open(SRC / "wayback_cpd.jsonl", encoding="utf-8") as f:
        for line in f:
            e = json.loads(line)
            for cls, dist in (e["cpd"] or {}).items():
                days.setdefault(pd.Timestamp(e["timestamp"][:8]), {})[cls] = cpd_at_least(dist)
    for day, classes in days.items():
        if len(classes) < 20 or not before[0] <= day < PATCH:
            continue
        total = {b: sum(a.get(b, 0) for a in classes.values()) for b in [1700] + xs}
        rows += [(day, x, share(day, cond(total, x), x, bard=False), "check") for x in xs]
    return pd.DataFrame(rows, columns=["time", "ilvl", "share", "kind"])


def bible_estimate():
    e = parse_estimate()
    rows = [(r.time, "characters", f"share_at_least_{r.kind}", r.ilvl, r.share) for r in e.itertuples()]
    return frame(rows, source="bible estimate", region="na+ce")


def build():
    OUT.mkdir(parents=True, exist_ok=True)
    pull_series("--full" in sys.argv)
    parts = [series_frame(), bible_stats(), bible_estimate()]
    df = pd.concat(parts, ignore_index=True)
    df["time"] = pd.to_datetime(df["time"]).astype("datetime64[ns]")
    df["ilvl"] = df["ilvl"].astype("Int16")
    df["value"] = df["value"].astype(float)
    for c in ("source", "region", "item", "metric"):
        df[c] = df[c].astype("category")
    df = df.sort_values(["source", "region", "item", "metric", "time"]).reset_index(drop=True)
    df.to_parquet(OUT / "market.parquet", index=False)
    print(df.groupby("source", observed=True).agg(rows=("value", "size"), items=("item", "nunique"), start=("time", "min"), end=("time", "max")).to_string())


if __name__ == "__main__":
    build()
