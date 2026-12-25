# Character import

Code: `frontend/Components/Common/Uwuowo/` (the name is historical: the main source is lostark.bible), `Utils/BibleSync.ts`, `Utils/BibleAuth.ts`. The API: `Services/lostark.bible OAuth API.md`.

## Four sources (`fetch_char` / `fetch_roster`, `UwuowoUtils.ts`)

- **OAuth API**: signed in and the character is in one of the user's linked rosters (same region, `norm_name`: transliterated, lower case; an exact name wins first). A character is its newest loadout (`loadouts_to_result`); tier from the item id (Serca `13462xxxx`). No per-piece item level.
- **Scrape**: everyone else, and any API error. The Worker returns lostark.bible's HTML and the frontend reads it **by DOM position** (the first 12 equipment cells; the vambrace is found by its label). Assume it breaks when their markup changes.
- **KR** (`cloudflare/kr.js`): the Korean official API, never lostark.bible or OAuth. `honing` is the slot's `EnhanceLevel` (belt included), `kind` always `serca`. Its pieces are marked `part2` and applied as they are, also when lower than what was typed. The roster is the named character's server only. KR's name rules are unknown, so the API decides. Esther weapons are untested since Part 2. Fixtures `tests/unit/market-import/fixtures/kr_*.json`.
- **RU** (`cloudflare/ru.js`): the official armory's public page (лостарк.рф/Оружейная/name, any case), read by the Worker since it sends no CORS header. Gear is the page's `$.Profile` JSON: honing from the title (`Ур. 14: ...`), advanced honing from `[Высшая закалка] Ур. N`, sidereal by grade 7, Serca when `ilvl - 5 × honing >= 1675`; honing of gear before T4 counts as none. The class is the emblem's file name, lostark.bible's ids. The roster is the named character's server only. It breaks if the page changes, and **must be redone when RU gets Part 2** (`ru_to_result` marks its gear as from before it). mokitoki.ru/ratings/characters lists high characters to test with (1805: sidereal). Only +10 sidereal weapons were seen. Fixtures `ru_*.html`: real pages cut down, names made up.

The Custom region has no import. Only names Lost Ark allows are looked up (`name_problem`, `Helpers.ts`).

## Rules for what an import sets

- **Tier on a manual fetch** (no choice offered): Serca only when all six pieces are ready to transfer (T4 +20 with advanced +40, Serca, or a sidereal weapon); otherwise T4, Serca pieces counting as fully honed T4.
- The vambrace never decides the tier and is applied only when the import ends up Serca.
- **Refresh, auto-refresh and sync** use `keep_tier`: switch to Serca only when all six pieces are Serca.
- **Sidereal weapons** (item ids `11351xxxx`, or a `T0` tag in the scrape): `honing` is the sidereal level (1-10; `advancedHoning` 40 means nothing). Counted as a +25 weapon with full advanced honing, T4 up to +9, Serca from +10. Its item level also depends on Ella: `sidereal_stage` (`Constants.ts`) has the pairs; one that fits none counts as Ella 2 (3 at +10).
- Advanced progress is `adv_progress[0] = (level % 10) * 10`.

## Signed in

- A linked character's name and region are locked, as is a linked roster's region; signing out unlocks. Unlinking deletes nothing: those characters go back to scraping.
- The linked roster list is cached (`bible_rosters`): refetched by Sync and after a failed API fetch, otherwise on page reload (no focus or interval refetch, by choice).
- **Auto-refresh**, once per launch: linked characters fetched before, with "Lock upgrades fetched from lostark.bible" on (unlocking pauses it, so hand edits stay). It never adds or renames.
- **Sync** (`sync_rosters`: after sign-in and by button): each bible roster goes to the local roster of its region with most name matches; matches are renamed to the bible name; no merges between local rosters; leftovers are paired by the user (`BibleSyncPopup.vue`). A lone unnamed character is replaced only while untouched (`fresh_profile_id`, `RosterConfig.ts`). Nothing about a match is saved: the renames make the next sync match. Names: `Frontend/State and persistence.md`, "Names and labels".

## Don't try

- Don't seed advanced progress as `adv - floor(adv / 10)` (+25 gave 23): use `(adv % 10) * 10`.
- Don't fetch with the Custom region (`/character/null/...`), and don't write a result that lands after the name or region changed.
- Don't add a delay to the roster import: `fetch_uwuowo` already limits to 60 requests a rolling minute.
