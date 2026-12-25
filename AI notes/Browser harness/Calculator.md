# Driving the calculator

Read `Overview.md` first. The character calc page plus the market and roster pages that feed it.

Pages: `/chars/<region>/<char>/calc`, `/market-mats`, `/roster-setup` (and `/saves`), `/info/...`. A fresh profile has one unnamed character shown as `Newchar`, ilevel 1640, nothing selected, zero gold.

## Accessible names

- **Upgrade grids**: groups `Normal honing` and `Advanced honing`. Column headers are buttons `+15`; both have `+20`, so scope to the group. Cells are buttons `<Piece> +<level>: <status>` (`NotYet`, `Want`, `Done`, `FetchedDone`). Clicking `NotYet` sets it and all below to `Want`; `Want` marks it and below `Done`; `Done` clears it and above. A header does the same for all six pieces.
- **Material tables**: one group per material (`Red`, `11-14 Armor`). Calc: a `Bound owned` textbox and `<name> enabled` checkbox, then chance, average amount, average gold as read-only values (read by position). Market: rows inside `T4 materials` / `Serca materials` (scope to the tier: shared labels appear in both), textboxes `Roster bound owned`, `Tradable owned`, `Market price`. Inputs commit on blur and take arithmetic.
- The `Chance column` select changes the owned textbox to `Bound owned`, `Roster bound owned` or `Tradable owned`; options read `Bound mats`, `Roster mats`, `Tradable`.
- **Results** have no labels: read the text `Pending ilevel:`, `Achieved ilevel:`, `... gold spent:`, `Optimizer progress:`.
- **Instruction rows**: groups named by upgrade (`Helmet +16`, `Helmet Advanced +10 - 20`). Only the first shows details; others need "Show input anyway". Lists collapse to 10: click `Show all N upgrades` after every reload.
- `Main` / `Alt` carry `aria-pressed` and appear twice (groups `Treat as` and `Treating as`). `getByText("Custom")` also hits the Region option.
- Override columns: groups `Juice Usage`, `Book Usage`, `Adv Juice Usage`, `Adv Scroll Usage`, `Special Usage`. `Special leaps owned` has no row group.
- Roster page: card groups `Roster N`; `Go to character <name>`, `Make a copy of <name>`, `Delete <name>`. Sync pairing dialog `Match your characters`. Cloud Sync: groups `Overwritten save from Device N` with `Load` (match exactly: it is inside "Download"), `Download`, `Delete`; dialogs `Confirm load`, `Confirm delete`, `Choose a save`.
- A second tab of the site shows an "open in another tab" banner.

## The optimizer

- It restarts on any grid or material change while `Auto start optimizer` is on. Read gold only after it finishes, and **wait for it before the next click**: results re-lay out the page and clicks get lost.
- Progress reads 100% while idle, so use `hf.wait_for_optimizer` (waits to leave 100% first).
- With MCP, don't wait for the text `100.00%`: chance cells contain it.

## Helpers

`tests/e2e/helpers.ts` (`hf` in `pnpm browse`): `open`, `reload` (waits for the debounced save), `toggle_column(page, "normal"|"adv", level)`, `cell`, `cell_status`, `wait_for_optimizer`, `read_gold`, `read_pending_ilevel`, `material_row`, `set_material`, `upgrade_row`, `char_card`, `open_char`, `store_eval`, `stub_market` (call before `open`), `watch_errors`. Add to it when an interaction is needed twice.

`bible_helpers.ts`: `stub_bible`, `sign_in_as`, `stub_character`, `seed`, `with_store`, `roster_names`. **Route lostark.bible in every signed-in test**: an unstubbed call with a fake token 401s for real and wipes the sign-in.

## Rigorous testing

Add a spec under `tests/e2e/`, following `smoke.spec.ts`: `watch_errors` and `stub_market` in `beforeEach`, no errors in `afterEach`, role-based locators only. Assert ilevel and statuses exactly, gold by relation or a generous range. **Check the effect (store, page, gold) and that it survives a reload**, not that a control fired.

- The price fixture `tests/e2e/fixtures/market.json` is in the `GET /prices` response shape; change both together. Stub Worker routes through `worker_route(path)`, which also matches a local `VITE_WORKER_URL`.
- Specs: `calc`, `roster`, `part2`, `scanner`, `smoke`; `bible` / `cloud` (mocked), `bible_live` / `cloud_live` (need `BIBLE_TOKEN` in `.env.local`, else skipped); `domain_move` (`Frontend/Domain move.md`).
- To get a token: sign in on localhost, `JSON.parse(localStorage.bible_auth).token`.

## Quirks

- Firefox needs 120 s timeouts; more than ~3 workers make its page loads time out. Leaving mid-run errors its workers (`hf.open` / `hf.reload` wait for idle).
- Chromium logs a stubbed 4xx/5xx as a console error (`ignore_http`).
- Drag reorder works in Chromium only (native HTML5 drag), not through an open popup overlay.
- Typing a char name signed out opens the scrape popup: close it on the overlay.
