# Analytics uploads

The budget snapshots (`Screen scanner/Manifest.md`, "Snapshots") are uploaded to study income and spending across players, with each character's recent raids and gear from lostark.bible. Opt-out: the saved `analytics` flag ("Share owned material anonymously", scanner page sidebar), on by default; its tooltip says what is sent.

## Path

- **Frontend** (`Utils/Analytics.ts`, `upload_snapshots`): only production and development builds, never tests or browser automation (`navigator.webdriver`). Dev uploads send version `"dev"`. Sends snapshots without `sent`, per roster, in batches (`POST /snapshots`), names included. A closed tab can send a batch twice: dedupe in analysis.
- **Worker** (`handleSnapshots`): looks up each character's raid logs and gear (`lookUp` in `character.js`, a cached loopback to `/bible/<NA|CE>/<name>`) and **deletes every name** before storing. A raid log is cut to boss, difficulty, bus flag, floored gear score, class and reset week: ids, names, exact times or dps would let anyone find the character again. A character with no logs gets a reason string instead.
- **lostark.bible's limits**: the logs page lists only the last 25, so history builds from overlapping uploads. There is no live equipment list, only the loadout per content kind last entered, so an upgrade shows after the next raid or chaos dungeon.
- **Follow-ups**: each export leaves a `pending` row per exporting character (name included), looked up again 24 h later by the cron (`followUp`, the first run of each hour) and stored as an upload with version `followup <version>` and no snapshots. Names exist only in `pending`, until then. Manual snapshots start none.
- **D1** `hf-analytics` (`cloudflare/schema.sql`): `uploads`, `pending`, `limits`, `moves`. No public route reads it. `uploads.id` is `AUTOINCREMENT`, so unique across pull files.

## Pulling

`pnpm pull-analytics` (`scripts/pull-analytics.mjs`, shared `d1-pull.mjs`) writes `research/income/scanner analytics/uploads-<time>.json` **and deletes what it pulled** (`--keep` skips that, `--local` reads `wrangler dev`'s database). The Task Scheduler task "Honing Forecast daily pulls" runs `scripts/pull-daily.cmd` at noon, log `ignored/pull-daily.log`. A first D1 call refused with 403 right after wrangler refreshes its token is normal; the script retries.

## Analysing

`scripts/analytics/` (Python), run from that folder after a pull. Findings: `Forecasting/HF analytics.md`. Raw data stays in the gitignored research folder.

- `load.py` (`load()`: DataFrames; drops `dev` uploads unless `--dev`), `check.py` (**run first on every pull**), `spend.py` (expected honing cost of a level change, from `research/forecasting/inputs/level_costs.csv`), `derive.py` (level gains, holding windows), `plot.py`, `app.py` (Streamlit). `pnpm analytics` pulls (so deletes) and serves it.
- Plots are aggregates whose size does not grow with users.
- Dedupe snapshots by content without `roster_id`: a save migrated in two places uploads the same snapshots under two roster ids.
- Users export character after character, so consecutive "After export" snapshots mostly show scan coverage growing, not income. Income needs differences across sessions.
- Filter typed placeholders first (Silver at the old cap, rosters full of 99,999 / 999,999). Amounts of 999,999,999 mean unknown.
- **Spending**: compare only one character's "After export" with a later "After export". "After" to the next "Before" is the app's own deductions and hand edits, and a FetchedDone flip can happen with no spending. Roster stock is shared, so no other character of the roster may have upgraded in the window. Per material, (decrease − unlock cost) / expected tap cost should give one factor (armour and weapon apart). Disabled materials (`disabled`; Shards by default) are not deducted.

## Testing

`wrangler dev --local` runs the upload route on a local D1 (apply the schema with `d1 execute --local --file`), but lostark.bible answers it 403, so raids come back as "error 403". A Playwright page uploads only with `navigator.webdriver` overridden in an init script.
