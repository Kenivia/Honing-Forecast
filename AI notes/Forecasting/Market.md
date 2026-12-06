# Market

The data for forecasting material prices; the models are in `Market model.md`, what the data has shown in `Further learnings/Market findings.md`, sources ruled out in `Further learnings/Market tried.md`.

The Worker's market collector (`Frontend/External services.md`, "Market collector") gathers loa-buddy, lostark.bible stats and the Korean API into D1 `hf-market`. `scripts/market/dataset.py` copies it locally; the forecasting GUI's data page plots it (`Market model.md`).

## Sources

- **Prices (NAE, EUC)**: loa-buddy, the third-party market API the site's Worker proxies: hourly latest prices and daily min/max/average per item, from 2025-07-09 (the Serca materials from 2026-04-15; Tremor books not listed). The API skips some days for all items, and thinly traded consumables lag by days.
- **Stone prices before 2025-07-23 are ×10 in D1**: stones were sold per 10 until then and per 100 after, and loa-buddy reports the bundle price, so the old rows were scaled to per 100 (originals in `research/income/market_dataset/backup_loa_daily_2025-07.json`). loa-buddy itself still serves the old units: a fresh backfill needs the same fix. Values at the 1 gold floor become 10, an upper bound.
- **Prices (KR)**: the official Open API. Key in `ignored/market/kr_api.json` (scripts) and Worker secret / `cloudflare/.dev.vars` `LOSTARK_KR_KEY`; header `authorization: bearer <key>`, 100 requests/minute. `POST /markets/items` searches by category (50010 honing materials, 50020 extra materials/books) and tier, 10 per page: current lowest, yesterday's average, last trade. `GET /markets/items/{id}` gives 14 days of daily average and trade count (dates KST), so history must be pulled at least every two weeks. Gems: `POST /auctions/items` (category 210000). Terms forbid storing content; the user accepts that risk.
- **Our scanner**: its passes (`crates/market/notes/Overview.md`) from `ignored/market/scans/` (pulled out of D1 `market_scans`, `pnpm pull-scans`) and the Worker's daily rollups (`/scans/history/<region>/<month>`, from 2026-11). Rare misreads in the per-pass lowest: filter before modelling.
- **Population**: lostark.bible's `/stats/generic`: characters and rosters per 10-ilvl bracket, NA and CE together, and per-class counts at or above each 20-ilvl step up to 1800. Counts are characters the site has seen, so its growing coverage inflates them: compare shares, not counts. Pages exist for 2026-03-31 (Wayback), 05-19 to 06-29 and from 10-25.
- **The population gap** (06-29 to 10-20) is estimated from lostark.bible's per-class combat power samples: one bard page a day and archived pages of other classes. The bard share at or above X among 1700+ is scaled to the stats page's bards at the last page before; bards to all classes and the 1700+ share are interpolated across the gap. Held out, within 0.4 points of every May–June page and 0.2 points of the archived all-class check on 10-09 and 10-10. Its frozen inputs (`uwuowo2.jsonl`, `wayback_cpd.jsonl`) are in `research/income/data_fetcher/`, with the old local fetcher's files (backfilled into D1).
- **Events**: `scripts/market/events.csv`, every dated change since 2024-10-09 with a source link (`Domain knowledge.md`).

## Dataset

`scripts/market/dataset.py` (`pnpm market-dataset [--full]`) rebuilds `research/income/market_dataset/market.parquet` on every run.

- It pulls `hf-market`'s `hourly` and `daily` rows through wrangler (the user's login) into `hf_market.jsonl`, from the period before the newest kept (`--full` from the start, about a minute; incremental about 20 s), the KR catalog into `kr_catalog.parquet`, and our scanner's passes into `scans.jsonl` (it runs `pull-scans`, which deletes them from D1, then rewrites the file from every `ignored/market/scans/` pull file, deduped by id). Not through `/history`: its per-IP limit makes the ~560 rows take half an hour.
- Long format: `time` (naive UTC), `source`, `region` (nae, euc, kr, na+ce), `item` (Worker slug; gems `gem/<slug>`, `exchange`, `characters`, `rosters`, `class/<name>`; KR items outside the site's 33 `kr/<id>`), `metric`, `ilvl` (population only), `value`.
- Sources: `loa-buddy daily` (min/max/avg), `loa-buddy hourly` (lowest at the hour fetched, from 2026-03-06), `kr market` (hourly lowest, recent; gem lowest, listings), `kr daily` (avg, count; KST dates), `scanner pass` (lowest, lowest_qty, recent, available, avg_day), `scanner daily`, `bible stats` (total, at_least, share_at_least; a page a day), `bible estimate` (the gap).

## Open

- The page after the population gap (10-25) comes after Vambraces (10-21); if they raised item levels, the end of the estimate is off.
