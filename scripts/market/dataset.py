# Every price and population source as one long table: ignored/market_dataset/market.parquet. Run: pnpm market-dataset
# Rebuilt from the raw files each run; the scanner's passes are pulled from D1 incrementally into scans.jsonl.
import json
import re
import subprocess
import sys
import time
from pathlib import Path

import pandas as pd
import requests

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "ignored" / "data_fetcher"
OUT = ROOT / "ignored" / "market_dataset"
WORKER = "https://api.honing-forecast.com"
SCANS_START = "2026-11"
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


# ---- loa-buddy


def parse_prices():
    rows = []
    with open(SRC / "history.jsonl") as f:
        for line in f:
            e = json.loads(line)
            for d in e["data"] or []:
                rows.append((e["region"], e["material"], pd.Timestamp(d["day"]), d["avg_price"]))
    df = pd.DataFrame(rows, columns=["region", "item", "time", "price"])
    # Fetches overlap by a day; the later fetch of a day is the complete one
    return df.drop_duplicates(["region", "item", "time"], keep="last").sort_values("time").reset_index(drop=True)


def loa_daily():
    rows = []
    with open(SRC / "history.jsonl") as f:
        for line in f:
            e = json.loads(line)
            for d in e["data"] or []:
                t = pd.Timestamp(d["day"])
                rows += [(t, e["region"], e["material"], m, None, d[f"{m}_price"]) for m in ("min", "max", "avg")]
    df = frame(rows, source="loa-buddy daily")
    return df.drop_duplicates(["region", "item", "metric", "time"], keep="last")


def loa_listing():
    # Lowest listing per item at the time loa-buddy last saw it; untagged lines (before 2026-04-04) are NAE
    rows = set()
    with open(SRC / "market_data.jsonl") as f:
        for line in f:
            e = json.loads(line)
            for d in e["data"] or []:
                rows.add((d["timestamp"], e.get("region") or "nae", d["item_slug"], d["price"]))
    df = pd.DataFrame(sorted(rows), columns=["time", "region", "item", "value"])
    df["time"] = pd.to_datetime(df["time"], unit="s")
    df["metric"], df["ilvl"], df["source"] = "lowest", None, "loa-buddy listing"
    return df.drop_duplicates(["region", "item", "time"], keep="last")[COLUMNS]


# ---- own scanner


def d1(sql):
    cmd = ["node", "node_modules/wrangler/bin/wrangler.js", "d1", "execute", "hf-analytics", "--remote", "--json", "--config", "cloudflare/wrangler.toml", "--command", sql]
    for attempt in range(3):
        r = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, encoding="utf-8", shell=sys.platform == "win32")
        if r.returncode == 0:
            return json.loads(r.stdout)[0]["results"]
        time.sleep(3)  # a freshly refreshed OAuth token is sometimes refused once
    raise RuntimeError(r.stderr)


def pull_scans():
    # Appends passes not pulled yet: id, region, started, machine, material and gem sections
    path = OUT / "scans.jsonl"
    last = 0
    if path.exists():
        with open(path, encoding="utf-8") as f:
            for line in f:
                last = max(last, json.loads(line)["id"])
    n = 0
    while True:
        page = d1(
            "SELECT id, region, started, json_extract(body,'$.machine') machine, json_extract(body,'$.sections.material') material, "
            f"json_extract(body,'$.sections.gem') gem FROM market_scans WHERE id > {last} ORDER BY id LIMIT 25"
        )
        if not page:
            break
        with open(path, "a", encoding="utf-8", newline="\n") as f:
            for r in page:
                r["material"], r["gem"] = json.loads(r["material"] or "[]"), json.loads(r["gem"] or "[]")
                f.write(json.dumps(r) + "\n")
        last, n = page[-1]["id"], n + len(page)
    print(f"scanner: {n} new passes")


def gem_key(s):
    # As the scanner's points name a search
    if s["gem_level"] is not None:
        return f"Lv. {s['gem_level']} {s['item']}"
    if s["level_a"] is not None and s["level_b"] is not None:
        return f"{s['item']} {s['category']} {s['level_a']}/{s['level_b']}"
    return s["item"]


def scanner_pass():
    rows = []
    with open(OUT / "scans.jsonl", encoding="utf-8") as f:
        for line in f:
            p = json.loads(line)
            for m in p["material"]:
                t, item = pd.Timestamp(m["at"]).tz_localize(None), slug(m["name"])
                if m["depth"]:
                    rows += [(t, p["region"], item, "lowest", m["depth"][0][0]), (t, p["region"], item, "lowest_qty", m["depth"][0][1])]
                rows += [(t, p["region"], item, k, m[k]) for k in ("recent", "available", "avg_day") if m.get(k) is not None]
            for s in p["gem"]:
                b = [r["buy_now"] for r in s["rows"] if r["buy_now"] is not None]
                if b:
                    rows.append((pd.Timestamp(s["at"]).tz_localize(None), p["region"], f"{s['kind']}/{slug(gem_key(s))}", "lowest", min(b)))
    df = pd.DataFrame(rows, columns=["time", "region", "item", "metric", "value"])
    df["ilvl"], df["source"] = None, "scanner pass"
    return df[COLUMNS]


def scanner_daily():
    # The game's own daily averages and each day's last lowest / recent read, as the Worker merged the passes' points
    rows = []
    for region in ("nae", "euc"):
        for month in pd.period_range(SCANS_START, pd.Timestamp.now('UTC').strftime("%Y-%m"), freq="M"):
            body = requests.get(f"{WORKER}/scans/history/{region}/{month}", timeout=30).json()
            for key, days in body.items():
                kind, rest = key.split("/", 1)
                if kind == "exchange":
                    item, metric = "exchange", rest
                else:
                    name, metric = rest.rsplit("/", 1)
                    item = slug(name) if kind == "material" else f"{kind}/{slug(name)}"
                rows += [(pd.Timestamp(d), region, item, metric, v) for d, v in days.items()]
    df = pd.DataFrame(rows, columns=["time", "region", "item", "metric", "value"])
    df["ilvl"], df["source"] = None, "scanner daily"
    return df[COLUMNS]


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
    # lostark.bible /stats/generic pages, NA + CE together: (time, {unit: {ilvl: count at or above}}, total per unit, classCounts)
    pages = {}
    with open(SRC / "uwuowo.jsonl") as f:
        for line in f:
            s = json.loads(line)["data"]
            t = pd.to_datetime(int(re.search(r"generic:\{lastUpdate:new Date\((\d+)\)", s).group(1)), unit="ms")
            at_least, totals = {}, {}
            for unit, key in [("characters", "ilvlCounts"), ("rosters", "rosterIlvlCounts")]:
                # 10-ilvl brackets [start, count], start 0 = below the lowest
                counts = json.loads(re.search(key + r":(\[\[.*?\]\])", s).group(1))
                totals[unit] = sum(c for _, c in counts)
                at_least[unit] = {b: sum(c for x, c in counts if x >= b) for b, _ in counts if b > 0}
            # classCounts is cumulative per class and reaches higher than the top bracket
            classes = obj(s, "classCounts")
            for b, per in classes.items():
                if int(b) > 0:
                    at_least["characters"].setdefault(int(b), sum(per.values()))
            pages[t] = (at_least, totals, classes)
    return [(t, *pages[t]) for t in sorted(pages)]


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
    pull_scans()
    parts = [loa_daily(), loa_listing(), scanner_pass(), scanner_daily(), bible_stats(), bible_estimate()]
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
