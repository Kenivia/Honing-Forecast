# Market

The data for forecasting material prices; the models are in `Market model.md`, what the data has shown in `Further learnings/Market findings.md`, sources ruled out in `Further learnings/Market tried.md`.

The Worker's market collector (`Frontend/External services.md`, "Market collector") gathers loa-buddy, lostark.bible stats and the Korean API into D1 `hf-market`. `scripts/market/dataset.py` copies it locally; the forecasting GUI's data page plots it (`Market model.md`).

## Sources

- **Prices (NAE, EUC)**: loa-buddy, the third-party market API the site's Worker proxies: hourly latest prices and daily min/max/average per item, from 2025-07-09 (the Serca materials from 2026-04-15; Tremor books not listed). The API skips some days for all items, and thinly traded consumables lag by days.
- **Stone prices before 2025-07-23 are ×10 in D1**: stones were sold per 10 until then and per 100 after, and loa-buddy reports the bundle price, so the old rows were scaled to per 100 (originals in `research/income/market_dataset/backup_loa_daily_2025-07.json`). loa-buddy itself still serves the old units: a fresh backfill needs the same fix. Values at the 1 gold floor become 10, an upper bound.
- **Prices (KR)**: the official Open API. Key in `ignored/market/kr_api.json` (scripts) and Worker secret / `cloudflare/.dev.vars` `LOSTARK_KR_KEY`; header `authorization: bearer <key>`, 100 requests/minute. `POST /markets/items` searches by category (50010 honing materials, 50020 extra materials/books) and tier, 10 per page: current lowest, yesterday's average, last trade. `GET /markets/items/{id}` gives 14 days of daily average and trade count (dates KST), so history must be pulled at least every two weeks. Gems: `POST /auctions/items` (category 210000). Terms forbid storing content; the user accepts that risk.
- **Our scanner**: its passes (`crates/market/notes/Overview.md`) as series records in D1 `hf-market` (from 2026-11-20; the passes are archived in `ignored/market/passes/`, `pnpm pull-market`, before 2026-12-14 in `ignored/market/scans/`). Rare misreads in the per-pass lowest: filter before modelling.
- **Population**: lostark.bible's `/stats/generic`: characters and rosters per 10-ilvl bracket, NA and CE together, and per-class counts at or above each 20-ilvl step up to 1800. Counts are characters the site has seen, so its growing coverage inflates them: compare shares, not counts. Pages exist for 2026-03-31 (Wayback), 05-19 to 06-29 and from 10-25.
- **The population gap** (06-29 to 10-20) is estimated from lostark.bible's per-class combat power samples: one bard page a day and archived pages of other classes. The bard share at or above X among 1700+ is scaled to the stats page's bards at the last page before; bards to all classes and the 1700+ share are interpolated across the gap. Held out, within 0.4 points of every May–June page and 0.2 points of the archived all-class check on 10-09 and 10-10. Its frozen inputs (`uwuowo2.jsonl`, `wayback_cpd.jsonl`) are in `research/income/data_fetcher/`, with the old local fetcher's files (backfilled into D1).
- **Events**: `scripts/market/events.csv`, every dated change since 2024-10-09 with a source link (`Domain knowledge.md`).

## Dataset

`scripts/market/dataset.py` (`pnpm market-dataset [--full]`) rebuilds `research/income/market_dataset/market.parquet` on every run.

- It copies `hf-market`'s `series` rows (`Frontend/External services.md`, "Market data": binary records, every source in one layout) through wrangler (the user's login) into `research/income/market_dataset/series.sqlite`, those `updated` since the newest kept (`--full` from the start, ~25 s; incremental ~10 s), plus every today row (split per item) and `stats`, and the KR catalog into `kr_catalog.parquet`. Not through `/series`: its per-IP limit.
- Long format: `time` (naive UTC), `source`, `region` (nae, euc, kr, na+ce), `item` (Worker slug; gems `gem/<slug>`, `exchange`, `characters`, `rosters`, `class/<name>`; KR items outside the site's 33 `kr/<id>`), `metric`, `ilvl` (population only), `value`.
- Sources, from each record's source and day flag: `loa-buddy daily` (min/max/avg), `loa-buddy hourly` (lowest, at loa-buddy's timestamp; before the series, the hour fetched; from 2026-03-06), `kr market` (hourly lowest, recent; gem lowest, listings), `kr daily` (avg, count; KST dates), `scanner pass` (lowest, lowest_qty, price_2..5, qty_2..5, recent, available; gems lowest = the cheapest row's buy-now, buy_now_2..10, min_bid_1..10, left_1..10 in seconds; `exchange` crystal_purchase/price_1..5 and qty, royal_sale/price and qty, recent/price_1..8 and crystals), `scanner daily` (avg: the game's daily average per complete UTC day), `bible stats` (total, at_least, share_at_least; a page a day), `bible estimate` (the gap). A later record of the same item, time and source replaces an earlier one. Values have one decimal (stored ×10). Checked 2026-12-07: equal to the previous build on every shared row (its scanner `avg_day` is now `scanner daily` avg).

## Open

- The page after the population gap (10-25) comes after Vambraces (10-21); if they raised item levels, the end of the estimate is off.
