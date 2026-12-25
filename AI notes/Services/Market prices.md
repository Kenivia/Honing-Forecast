# Market prices on the site

`frontend/Utils/MarketDataFetcher.ts`, Worker side `handlePrices` (`cloudflare/market.js`).

## Sources

- `GET /prices/<region>?items=<slugs>` returns per item the newer of loa-buddy (live upstream) and `latest` `prices` in hf-market (`source` `"hf"`: our own passes, `AI notes/ignored/`). Either failing leaves the other; both failing is a 502.
- NAE and EUC use live loa-buddy, not the collector's hourly copy (that is for analysis).
- KR: only the collector's hourly lowest listings (`KR_SLUGS`, `cloudflare/kr.js`; bundles as in the west). None of those items is on the KR market since Part 2, so they are frozen at 2026-12-22. The five new materials (`KR_PART2`) are asked for as `kr-<id>`, the name their series have: a new slug would split the series.
- **Part 2 materials** have their own price only where they are sold (`sells_part2`: the regions in `PART2_REGIONS`, now KR, and every region once `PART2_LIVE`). Elsewhere `unit_prices` takes the cheapest old material that turns into each. Where they are sold, the market page lists only the new materials.
- RU: lostark.pro's hand-entered table, seeded once (`Market data.md`, "RU seed"). No gems or shop for RU.

## Rules

- Regions in `FETCHABLE_REGIONS` (NAE, EUC, KR, RU) are fetched on load; Custom never. There is no auto-fetch switch: typed prices are protected by stamps.
- The raw response is kept in the store (so in localStorage) with its time, reused for a minute across reloads. A failed fetch applies the saved response, however old.
- A fetch writes only the bundles the response lists. Silver, Gold, special leaps and unlisted books keep what the user typed.
- **Typed prices** go through `set_price`, which stamps `manual_prices[region][bundle key]`. A fetch replaces a stamped price only when the source's scan time (`at`, not the fetch time) is newer and `overwrite_manual_prices` is on (default on). Typing the market price, or emptying the box, drops the stamp. Custom never stamps.
- **Custom to RU** (`CopyCustomPopup.vue`; RU was once only possible as Custom): offered when a roster goes from Custom to RU, and by a button on the market page. It copies what was typed under Custom (0 until typed) through `set_price`, stamped now, skipping prices already typed for RU. Custom has no stamps, so how old its prices are is unknown: hence asking.
- The label under a price (age and source, "Manual", "Default fallback") is decided by value: the price is compared with the saved response's, then the region default.
- Shards come in several bag sizes; each fetch selects the cheapest per shard, skipping bags at 0 (RU lists only the 3,000 one; 0 is no price).
- Serca prices are not synced with T4: only an effective price, the cheaper of buying and converting (`effective_unit_prices`).

## Don't try

- Don't pass the cached `[timestamp, response]` tuple to the parser on a failed fetch: prices fall back to the hard-coded table.
- Don't start `market_fetch_failed` as `true` and require it false for a cache hit: the saved response never applies and every reload fetches.
- Don't write every bundle key on a fetch, fallbacks included: it resets typed prices of unlisted items.
- Don't parse the response outside the `try`: a 200 that is not a list leaves `is_fetching` true for the session.
- Don't keep one global `is_fetching` / `market_fetch_failed`: regions fetch in parallel.
