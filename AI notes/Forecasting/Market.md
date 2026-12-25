# Market

The data for forecasting material prices. The models are in `Market model.md`, what the data has shown in `research/forecasting/FINDINGS.md`.

The Worker's market collector (`Services/Market data.md`, "Collector") gathers loa-buddy, lostark.bible stats and the Korean API into D1 `hf-market`, beside our own passes. `scripts/market/dataset.py` copies it locally; the forecasting GUI's data page plots it.

## Sources

- **Prices (NAE, EUC)**: loa-buddy, the third-party API the site's Worker proxies: hourly latest and daily min/max/average per item, from 2025-07-09 (Serca materials from 2026-04-15; Tremor books not listed). It skips some days for all items, and thin consumables lag by days.
- **Stone prices before 2025-07-23 are ×10 in D1**: sold per 10 until then and per 100 after, and loa-buddy reports the bundle price, so the old rows were scaled (originals in `research/income/market_dataset/backup_loa_daily_2025-07.json`). loa-buddy still serves the old units: a fresh backfill needs the same fix. Values at the 1 gold floor become 10, an upper bound.
- **Prices (KR)**: the official Open API. Key in `ignored/market/kr_api.json` (scripts) and Worker secret / `cloudflare/.dev.vars` `LOSTARK_KR_KEY`; header `authorization: bearer <key>`, 100 requests/minute. `POST /markets/items` searches by category (50010 honing, 50020 extra materials/books) and tier, 10 a page: lowest, yesterday's average, last trade. `GET /markets/items/{id}` gives 14 days of daily average and trade count (KST), so **history must be pulled at least every two weeks**. Gems: `POST /auctions/items` (category 210000). Terms forbid storing content; the user accepts that risk. API traps: `Services/Market data.md`.
- **Older KR history (loachart.com)**: daily candles of the lowest price with official trade counts (`Services/Market data.md`, "KR history seed"). In D1: the site's 33 materials (from 2024-07-10 or release, to 2026-12-22) and, to 2026-12-23, relic engravings, astrogems, foods, battle items (from 2021-12-06), Part 2 gems (first day only) and a few older auction gems (price only). Trade counts start 2023-02-20.
  - Counts equal the official ones but thin items are undercounted on some days (24 of 1,166 item-days) and have no row on days without a listing. Lows and highs keep misreads and stray listings (a low of 1 gold): use the close or clip.
- **Tier 3 materials** are only local: `ignored/market/loachart-tier3.json`, `{Korean name: {ids, rows: [{t, o, h, l, c, v}]}}`, 64 old honing materials, 2021-12-06 to 2026-12-23, raw: `t` × 100 s is the KST date's midnight as if UTC; `v` is 0 before 2023-02-20 and in loachart's gaps (missing, not zero); destruction and guardian stones per 10 before 2025-06-11, per 100 after. `ids` is empty for 10 no longer in the catalog.
- **KR relic engravings and astrogems**: the official API sent zero trades and averages up to 2026-12-10 (`kr daily`); loachart has the real counts (`loachart daily`).
- **Our own passes** (from 2026-11-20; private notes: `AI notes/ignored/`): series records in D1, raw files in `ignored/market/`. Rare misreads in a pass's lowest: filter before modelling.
- **RU (lostark.pro)**: a one-time seed (`Services/Market data.md`, "RU seed").
- **Population**: lostark.bible's `/stats/generic`: characters and rosters per 10-ilvl bracket (NA and CE together), per-class counts at or above each 20-ilvl step to 1800. Counts are characters the site has seen, so its growing coverage inflates them: **compare shares, not counts**. Pages exist for 2026-03-31 (Wayback), 05-19 to 06-29 and from 10-25.
- **The population gap** (06-29 to 10-20) is estimated from lostark.bible's per-class combat power samples (a bard page a day and archived pages of other classes): the bard share at or above X among 1700+ is scaled to the stats page's bards at the last page before, and bards to all classes and the 1700+ share are interpolated. Held out, within 0.4 points of every May-June page and 0.2 of the all-class check on 10-09 and 10-10. Frozen inputs (`uwuowo2.jsonl`, `wayback_cpd.jsonl`) and the old local fetcher's files (backfilled into D1) are in `research/income/data_fetcher/`. The page after the gap (10-25) comes after Vambraces (10-21): if they raised item levels, the end of the estimate is off.
- **Events**: `scripts/market/events.csv`, every dated change since 2024-10-09 with a source link (`Game/Domain knowledge.md`).

## Dataset

`pnpm market-dataset [--full]` (`scripts/market/dataset.py`) rebuilds `research/income/market_dataset/market.parquet`.

- Copies `hf-market`'s `series` rows (binary records, `Services/Market data.md`, "Series format") through wrangler (the user's login) into `series.sqlite` beside it, only those `updated` since the last (`--full` for all), plus today rows and `stats`, and the KR catalog into `kr_catalog.parquet`. Not through `/series`: its per-IP limit.
- Long format: `time` (naive UTC), `source`, `region` (nae, euc, kr, na+ce), `item` (Worker slug; gems `gem/<slug>`, `exchange`, `characters`, `rosters`, `class/<name>`; KR items outside the site's 33 `kr/<id>`), `metric`, `ilvl` (population only), `value`.
- `source`: `loa-buddy daily` (min/max/avg), `loa-buddy hourly` (lowest), `kr market` (hourly lowest, recent; gem lowest, listings), `kr daily` (avg, count; KST dates), `loachart daily` (lowest = the close, min, max, count; KST), `scanner pass` and `scanner daily` (our own passes: cheapest prices with quantities; `scanner daily` is the game's daily average per complete UTC day), `lostark.pro`, `bible stats` (total, at_least, share_at_least; a page a day), `bible estimate` (the gap). A later record of the same item, time and source replaces an earlier one. Values have one decimal (stored ×10).

## Don't try

- Don't look for more lostark.bible stats pages from the gap: the Wayback Machine has `/stats/generic` only for 03-31, 04-08 (no data), 05-20 and 06-23; archive.today and Common Crawl have none.
- Don't compare counts across lostark.bible's samples, only shares: the combat power sample shrank while the stats page grew (bards 1760+ in it 0.74 of the page's on 06-29, 0.42 on 10-25). Shares at or above X among 1700+ agree within 2 points.
- Don't use the combat power samples across a big patch: after 2026-10-21 the bard 1760 bracket halved (601 to 293) in four days while the site rebuilt it.
- Don't take an archived day with few classes as all classes: days with 1-6 classes swing by up to 3 points; only days with 20 or more are used.
- Don't rebuild past spreads from character pages: they keep a combat power history, not an item level one.
- Don't use raid logs or lostark.bible's raid stats for population (only characters that raid and log), or HF analytics gear (starts 2026-10-24, HF users only).
