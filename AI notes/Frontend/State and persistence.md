# State and persistence

The shape of the frontend state and how it is saved.

## Pages and routes

- Roster setup (characters, rosters, imports; Cloud Sync tab for cloud saves), Market & mats (roster-owned and tradable materials, prices), Info (guide, overview, change logs), and one page per character with sub-pages: calculator (main), scanner, Income, Choices.
- **Income and Market Gems are dev only** (`import.meta.env.DEV`); snapshotting runs in every build.
- Character urls are `/chars/<region>/<key>/<sub-page>`, region `NA` / `EU` / `Custom`. The key is not the name (see "Names and labels"). The router encodes it. Old `/chars/<name>` and `/<name>` urls redirect to NA, and the guard moves a name missing there to where it is; redirects run before the save is loaded, so they must not look characters up.
- One global `router.beforeEach` (`Router/index.ts`) checks character names and change-log versions.
- `CharView` keys the calculator by profile id, so a character switch remounts it.
- Every page renders its own `Sidebar`; layout in `UI components.md`.

## Two stores

Split by lifetime:

- **`useRosterStore`** (`RosterConfig.ts`): one `roster_config`. Everything listed in `SavedConfig.ts` is persisted.
- **`useRuntimeStore`** (`RuntimeState.ts`): session only (worker bundles, scanner cropper and frame source, `budget_snapshots`, `adv_cache`, fetch flags). Never written.

| Scope | Examples |
| --- | --- |
| Per character | upgrade grids, keyed upgrades, bound budgets, free taps, chests, forbidden chest keys, tier, band values, optimizer settings, last Choices tab |
| Per roster | roster-owned and tradable materials, roster chests, region, name, scanner pages and currencies, budget snapshots, manual roster-bound and tradable income, custom choice |
| Per region | prices per bundle, chosen bundle, last market response, typed-price stamps (`manual_prices`) |
| Global | UI flags, active character index, the market page's roster (`market_roster`), last seen version, `analytics`, `shop_settings`, `ignored_equivalents` |

## Identity, names and labels

- Profiles and rosters are identified by **uuid** (`crypto.randomUUID()`), never by name or index. A roster id is unique across saves and browsers (analytics uploads key by it). A save without ids gets fresh ones on load.
- **Roster order is not stored**: `roster_ids` is the order of first appearance in `profiles`. `add_profile` inserts after the roster's last character so rosters stay grouped; `from_saved` groups on load.
- Change characters and rosters only through the store actions (`add_char`, `add_roster`, `duplicate_profile`, `move_profile`, `move_roster`, `rename_char`, `rename_roster`, `delete_profile`). They keep the active character by id. Deleting cleans up the per-roster records when the roster's last character goes; `sync_profiles` (from `App.vue`) is the only place runtime entries are created or dropped.
- **The stored name is what the user typed** (`char_name`, `roster_names[id]`), empty meaning unnamed. Displays go through `char_label` / `roster_label`, which fall back to a **stored** default (`Newchar`, `Roster N`), made only by `fill_default_names`, so moving or deleting never changes a label. `clean_char_name` normalises case but removes nothing.
- **Url keys** (`route_labels`): the first character of a label in a region gets the label, later ones `label-2`, ... Duplicate names are allowed, with a warning (Lost Ark forbids them, so it is a user mistake).
- Lookups and uploads use the raw name, and only game-legal ones (`name_problem`).

## Materials and inputs

- **`MATERIAL_TABLE`** (`Constants.ts`) describes each material once; `ALL_LABELS`, bundle keys, icons and fallback prices derive from it. Never add a parallel array indexed by row.
- **Its order is a contract**: filtered by tier it must match that tier's Rust cost arrays (`Wasm contract.md`).
- Materials are keyed by label everywhere. A label in several `tiers` is one stored value.
- Cross-tier relations are only `CONVERTS_FROM` (made from a lower tier's at a fixed rate; the two share their trade tick) and `PART2_SOURCES`. A new tier is new table rows, not new branches.
- Prices are per bundle (`bundle_key`); everything else per unit (`unit_prices`, `effective_unit_prices`).
- Numeric inputs are `InputColumn`s. Inputs take simple arithmetic, clamped to 0..upper bound (`MAX_AMOUNT`), unparseable is 0.
- Tiers: 0 T4, 1 Serca, 2 Part 2 (`PART2`).
- Worker bundles are `shallowReactive`, so large wasm results are never deep-wrapped.

## Persistence

`SavedConfig.ts` defines the saved shape (`to_saved` / `from_saved`, explicit: an unlisted field is not saved). `ConfigStorage.ts` owns localStorage and migrations.

- One key `HF_CONFIG_V<n>_COMPRESSED` (lz-string JSON), the version also inside. The key carries the version so older code never reads a newer save. Newest key wins on load, legacy keys are deleted, `MIGRATIONS` run in sequence. V3 and V4 are not migrated.
- Nothing derivable from `Constants.ts` is stored; values are keyed by label, so adding or reordering a material needs no migration.
- Written debounced (500 ms) and on `pagehide`. The trigger is a deep watch on `save_watch_source`, which skips the insides of `snapshots` and `choice_results` for speed: an edit inside a snapshot saves with the next change or on `pagehide`. Compression runs in a worker; stale results are dropped by sequence number.
- A save that fails to load is copied to `<key>_BROKEN` before defaults are used; a banner offers Download and Discard. If the copy does not fit the quota, writing is paused until Discard.
- `scan_pages` and `snapshots` only grow and are rewritten on every change: move them to their own key first if saving gets slow.
- Saved optimizer results (`optimizer_cache`, `choice_results`): `Wasm contract.md`, "Saved results".
- Every tab saves the whole config, so the last one wins; a banner warns while another tab is open.
- The lostark.bible token is in its own key `bible_auth`, outside the config, so it is never exported or uploaded.
- Export / import (roster setup sidebar) runs the same migrations. Cloud saves: `Services/Cloud saves.md`.

### Changing the saved shape

1. **Check what production runs**: `git fetch origin Production`, then `git show origin/Production:frontend/Stores/ConfigStorage.ts | grep STORAGE_VERSION`. If production is below the repo's version, nobody has a save in it: fold the change into the latest migration. (Checked 2026-12-25: production at 14, repo at 15.)
2. Otherwise bump `STORAGE_VERSION`, move the old key to the top of `LEGACY_KEYS`, add one `MIGRATIONS` entry.
3. **A new saved field gets its value from the migration**, not from the `??` fallbacks in `from_saved` (those are for hand-edited saves). The live tests (`tests/live_v*.test.ts`, on real saves) fail when a migrated save takes anything from a fallback. Add a live test and the real save for the new version (also used by `domain_move.spec.ts`).
4. The Part 2 transfer is `migrate_15_to_16`, run only with `PART2_LIVE`. A change released before that deploy goes in front of it: it takes 16, the transfer 17.

Old-save traps the migrations handle:

- **Do not trust a pre-V8 column's `keys` array**: it drifted from `data`, which is positional against `ALL_LABELS`. Columns can also be shorter than the labels.
- `migrate_8_to_9` repairs Serca book prices zeroed by the V7 migration (exactly 0 only).
- `migrate_13_to_14` is the only thing that ever unnames a character (old stored `Newchar` names).
- Tests use roster ids `"0"`, `"1"`; the default config's roster is a uuid.

## Tier switch and cross-tier stock

- `change_tier` converts no budgets. It remaps the upgrade grids (`PLUS_TIER_CONVERSION`, two tiers only; a level with no equal takes the one below). Levels fetched in the old tier, and the new tier's floor, stay FetchedDone; hand ticks stay Done, or a round trip would leave them untickable. Whether Serca may revert is checked on the character being switched, not the active one.
- A Serca character's T4 stock stays under T4 labels and is counted as Serca where used: `merge_lower_tier` in the payload, "+c (T4)" in the costs table, and auto-deduction (`compute_remaining_materials` spends bound, then roster-bound, then tradable, T4 remainders written back).
- A disabled material counts as unlimited bound stock and its cells are never written.
- "Show all mats (+ convertible)" is the calc page's only place to edit a Serca character's T4 stock.

## Part 2

The site before and after the West's Part 2 update, one build flag: `VITE_PART2_LIVE` (`PART2_LIVE`, `Constants.ts`). Game rules and the steps for the day: `Game/Part 2 update.md`.

**The user's decisions:** honing only (no combat power); the transfer is triggered by a deploy, not a date; all regions at once, except that KR, where Part 2 is out, is always in it; released together with cloud saves. The preview is on `main`, not yet released (checked 2026-12-25).

- **Off: a preview per character** ("Preview Part 2"). `enter_preview` (`Utils/Part2.ts`) turns the gear into slot levels and puts the real tier and grids aside in the profile's `part1`. So `part1 != null` means "in the preview", and **anything asking about real gear (snapshots, imports) must read `part1` first**. Leaving restores it. Only wanted levels are shared, both ways: written to the old gear on leaving (`gear_wants`), read from it on entering (`slot_wants`). `part2_wants` keeps what the old gear can't express (belt, T4 vambrace, sidereal weapon, slots past T4's 16). Artisan and done levels never go back; a level only marked done in the preview comes back wanted.
  - The grid's column buttons include the vambrace and belt only in Part 2.
  - Stock is never converted in the store: the payload counts T4 and Serca by `PART2_SOURCES`. Progress can't be updated in it (`in_preview`; the instructions say so). An import applies to the real gear, then previews again.
  - **KR** (`PART2_REGIONS`) is always in Part 2, with no way back: `enter_where_out` puts its characters in on load, on a change of region, and when added or reset, so they have a `part1` that nothing uses. Imports write the slots directly (`apply_slots`, not through `part1`: Serca's +11 floor would raise low slots), progress is deducted, prices are real and the market page lists only the new materials. Old stock is turned into new on load and when a roster changes to KR (`convert_where_out`), as the game deleted it; the amounts from before are kept for the session (`stock_before`) and come back when the region is changed away. So no "(old)" amounts or rows exist outside the preview. A character moved from KR to another region stays in the preview, which can then be left.
  - Only the calculator exists at tier 2: the router sends the other sub-pages there.
- **On: the transfer.** Each save goes through `transfer_save` once: gear to slots, materials converted keeping their binding, the rest zeroed. New materials typed before it are dropped as made up, except on KR, where they are real and the converted ones are added; KR's slots are kept too. The save from before is kept in `hf_before_part2` and offered for download. It cannot be undone. An import of gear from before the update never lowers a slot.
- **Growth Coins** (I), what old leapstones, shards, books, scrolls and special leaps turn into, are a chest: one stack (key `coins`) of 10 coins each, opened as 3 red, 30 blue or 0.5 fusion (`COIN_SHOP`), so the optimizer splits them and Rust knows nothing of coins.
  - It holds the old stock's (`old_coins`, by `COIN_RATES`, unticked materials too), those of chests without a choice, and those typed in. A choice's coin option becomes what the coins can buy, which makes that stack character bound (so it can be forbidden only under "Edit chests").
  - Typed coins are stored as ordinary chests, `coin_chest`: one per character, one per roster, listed under "Edit chests" in Part 2 only. An inventory export keeps them. Tradable ones go with the roster's.
  - The transfer adds the old stock's coins to them; those typed in a preview are dropped. **A roster changed to KR gets none** for the old stock it loses (accepted by the user).
  - `CoinTip.vue`, the chest card's question mark in Part 2, lists the coins by source. Each source is rounded by itself, so they add up to the total.
  - Loose shards give a bound pouch's 3 per 1,000: not published, but it fits a Korean character (`Game/Part 2 update.md`, "What transfers"). Not counted: selling tradable coins for 10 gold, cores, coins from karma.
  - Don't count special leaps in the material bands: an export writes them there as well as to the free taps.
- **New gear** is `part2_ilevels` in the profile (null outside Part 2); `ilevel` averages it. Honing gives no item level there.
- `VITE_PART2_LIVE=true npx vite` runs the live version. Tests: `part2.test.ts`, `part2_live.test.ts`, `tests/e2e/part2.spec.ts`.

## Progress and auto-deduction

With `auto_deduct_costs`, the instructions' progress inputs (`NormalDetails.vue`, `SuccessUtils.ts`) deduct what the taps since the last optimizer run cost. Budgets written = `budget_snapshots[profile id]` minus each upgrade's `used_materials`, so sliding back returns materials.

- The snapshot is taken at the first deduction, and retaken whenever nothing is outstanding. It is dropped when the optimizer starts, on Confirm, and on a budget edit with auto start off: deductions are then final.
- **Leaving the calculator settles** (`settle_deductions` on unmount): otherwise an old snapshot reverts another character's use of roster-bound stock, or a market-page or Choices edit. The old page unmounts after the new one starts, so it settles only its own character.
- Succeed folds that upgrade's cost into the snapshot.
- The unlock is charged by Rust's rule: only once artisan or failed taps are above 0.
- Advanced honing is never deducted.

## Styling

Tailwind, plus shared classes in `shared.css` and colour variables in `theme.css` (dark only). Long-form text uses `.prose-card`. PascalCase files, snake_case functions and variables, non-strict TypeScript.

- Class emblems are single-colour SVGs in `public/Icons/Classes/`, drawn as a CSS mask. A new class: rerun `node scripts/class_icons.mjs` and add its name to `ClassIcon.vue` (`CLASS_KEYS`).
- Gear icons follow the class (`get_piece_icon`) on a rarity background (`get_piece_bg`); art: `Game/Generated data.md`.
- Free-tap graph: always stepped, the bar over [k, k+1] is k pieces tapped.

## Don't try

- Don't splice or swap `profiles` from a component, or keep the active character as an index across a delete or move: it silently switches character.
- Don't derive roster ids from the highest existing one (a new roster inherits a deleted one's data), nor add a second id or a stored roster order.
- Don't derive default labels from position: reordering renamed things.
- Don't strip or suffix what the user typed to make it url-safe: route by the derived key.
- Don't check the character or log version in `beforeEnter`: param-only changes skip it. Don't switch the active character on a computed of `profile_index_by_route`: after a rename the page jumped to another character before the url followed.
- Don't replace a save that fails to load with defaults silently, load a `_BROKEN` copy back by itself, or swallow a failed copy: each loses the only save. A string that decompresses to `null` is broken, not "no save".
- Don't rely on the debounced write alone: the last 500 ms are lost without `pagehide`.
- Don't save locale-formatted number strings.
- Don't zero both cells after a market-page convert: the leftover below one ratio is lost. Don't hand-write its list of conversions: derive from `CONVERTS_FROM`.
- Don't hold the chance dropdown's state or graph lines in refs or the store: they showed the previous character's. Derive from `chance_band`.
- Don't charge the unlock whenever `starting_num_taps` is 0: it charges twice after artisan is typed by hand.
- Don't reuse instruction rows across characters keyed only by piece and level: a row keeps the other's slider value.
