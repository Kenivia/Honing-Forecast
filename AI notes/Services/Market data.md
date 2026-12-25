# Market data (D1 `hf-market`)

Binding `MARKET`, schema `cloudflare/market_schema.sql`: price series from our own passes and the cron collector, the newest reads, Mari, the shop, and lostark.bible's population stats. Where the passes come from: `AI notes/ignored/`.

## Series format (`cloudflare/series.js`, shared with the Node scripts)

- A **record** is int32 little-endian `[time (s), tag, ...fields]`, fields ×10, -1 where missing (negative and non-finite too). `tag` bits 0-7: source (0 our passes, 1 loa-buddy, 2 KR API, 3 lostark.pro (RU), 4 loachart (KR days)); bit 8 (`DAY`): a whole day's record, its time the day's start in the source's timezone (UTC; KR: KST). All sources write the same layout per kind.
- **Kinds** by key prefix, fields after the header:
  - `material/<loa-buddy slug>` (16): 5 × (price, quantity) from the cheapest, available, recent, day avg, min, max, trades. KR items outside `KR_SLUGS` are `material/kr-<id>`.
  - `gem/lv-<level>-<type>` (31): 10 × (buy_now, min_bid, seconds left), listing count.
  - `exchange/crystal` (36): 5 × crystal purchase (price, quantity), 5 × royal sale (price, quantity), 8 × recent (price, crystals); a trade's gold is price × crystals / 100.
- **Tables**: `items` gives keys short ids. `today (job, region, day, body)` holds a UTC day's arriving records as `[item id, length, ...record]`. `series (region, item, month, packed, updated, body)` holds one item's UTC month. A month is **packed** about 15 days after it ends (sorted, deduped by time and tag, later wins, gzipped); records for a packed month are dropped. `updated` (ms) drives incremental pulls.
- Appends must be `CAST(body || ? AS BLOB)`: plain `||` makes text, which D1 cuts at the first zero byte.
- D1 hands a BLOB to JS as an array of numbers, so select `hex(body)` and decode with `unhex`.
- Size: gzip shrinks records 4-6x. Worst case about 160 MB a year of the 500 MB database; near 400 MB, finished years move to another D1.

## Writing

- **Our own passes** reach `handleScan` only over a service binding (class `Scans` in `worker.js`): no public route takes them. One batch: noted in `passes` (once per region and start, 30 days, so a resend counts once), records into the `scan` today row, `latest` (`prices`, `gems`, `exchange`), `mari`, `shop` (a row only when the products change). Sent oldest first, so later prices win.
- The collector appends to its own today rows; KR's lowest prices of the `KR_SLUGS` and `KR_PART2` items (`krPriceSlug`) and gems also go to `latest` `kr`.
- **D1 budget** (free plan: 50 queries an invocation, 100k row writes a day): `rollup` moves a finished day into series at most `ROLLUP_WRITES` appends a run, `close` packs two months a run. A few thousand row writes a day.

## Reading

| Route | Returns |
| --- | --- |
| `/prices/<region>?items=` | `Market prices.md` |
| `/series` | `{region: {key: first month}}` (items only in today rows are not listed yet) |
| `/series/<region>/<yyyy-mm>/<key>` | byte 1 + gzipped packed month (cached 30 days), else byte 0 + raw records, month row and today rows (unsorted, maybe repeated; cached 5 minutes) |
| `/latest/gems/<region>` | `{at, searches}` of the newest pass; KR is built from `latest` `kr` `prices` (`lv-<level>-brilliant`, 광휘의 보석, KR's only kind since Part 2) |
| `/mari` | `{start: [{name, crystals, contents}]}`, only periods that have contents |
| `/shop/<region>` | the newest products (the same in every region) and the region's exchange rate (shape above `handleShop`); gold per 100 Crystals is the highest purchase offer, 238 Royal Crystals = 100 Crystals' worth |

`frontend/Utils/Series.ts` (`load_series`) decodes and caches a whole series; nothing on the site draws it yet. `stats` has no route: `scripts/market/dataset.py` reads it.

## Collector

`cloudflare/collect.js`, on the `*/5` cron: the hour's first run does only the analytics follow-ups (their loopback calls would eat its fetches), the others `collect()`. It takes more CPU than the free plan's 10 ms and finishes anyway (CPU rollover between infrequent runs): kept by the user's choice.

- **Jobs** (`JOBS`): hourly `loa-latest` (NAE, EUC, `LOA_ITEMS`), `kr-market` (every category but avatars); daily `bible-stats`, `loa-history`, `kr-history`, `rollup`, `close`. A job's units are kept in `jobs` and worked off across runs; a failed unit goes first next run. At most `FETCHES` external fetches a run.
- **KR API traps**: a page can come back 200 with no items (a failure, retried); an unknown category code answers 400; an item with trades left is listed once per count at its own price (`kr-<id>-<n>t`); it redirects to HTML pages, so `kr()` follows none (`/maintenance` = 503, `/notfound` = removed endpoint, `/auctions/*` is one since Part 2); 100 requests a minute.
- **KR maintenance** (Wednesday from 06:00 KST): a 503 between 05:30 and 09:30 KST enters maintenance with one alert, and no more alerts for KR 503s until a request succeeds.
- **Alerts** go to a Discord channel through a bot (not a webhook: the user's choice). Without the token, only the log. Not covered: the cron not running at all.
- **Testing**: `wrangler dev --local --test-scheduled`, then `/__scheduled?cron=*/5+*+*+*+*`. Its `time` parameter is ignored, so test time-based paths by editing `jobs` / `meta` in the local D1 (`cloudflare/.wrangler/state/v3`; Node reaches it with wrangler's `getPlatformProxy`). `DISCORD_API` overrides the Discord URL for a stand-in. `bible-stats` fails locally (403). Local runs share the deployed collector's KR key and its 100/min: mark fetching jobs done when testing `rollup` / `close`.

## Pulling and the dataset

`scripts/market/dataset.py` copies series (incrementally by `updated`), today rows and `stats` into `research/income/market_dataset/series.sqlite` (`Forecasting/Market.md`). `pnpm pull-market` downloads our own raw passes (daily task). `scripts/pull-scans.mjs` pulls the whole passes that older rows of `passes` hold in `body`, and deletes them.

## KR history seed

`scripts/market/seed-loachart.mjs <file> [--dry]` writes loachart.com's daily candles as `loachart | DAY` records in `kr` (safe to rerun). Input `{item key: {name, last, rows}}` from `api.loachart.com/candle_chart?itemName=&timeFrame=1d&years=5`, fetched from a page of the site in a browser (plain requests get a bot check); the files used are in `ignored/market/`.

- Destruction and guardian stones were sold per 10 before 2025-06-11 in KR, per 100 after: older prices ×10, trades ÷10. The day itself keeps only its close.
- Volumes before 2023-02-20, and zeros on 2023-08-03..31, 2024-09-25..10-15 and 2024-12-19..25, are loachart's gaps, stored as missing.
- Foods share a name between the single and the 10-pack; ids of items gone from the catalog come from the Korean client's item table.

## RU seed

`scripts/market/seed-ru.mjs` wrote lostark.pro's RU table (11 materials, as read 2026-12-08, inside the script) into `latest` `ru` and series. **Never rerun or automate it**: lostark.pro is only watched locally (`ignored/loa-pro-pulls`) until its prices are trusted.
