# Manifest

What the scan amounts to: materials per ownership band plus unopened chests, merged with pages saved by earlier exports and with the roster's other characters. Nothing in it is opened: every chest is passed on whole, and how a stack is opened is a state the core decides (`Calculator core/Domain model.md`, "Chests"). It reaches the calculator only through the export button and is read-only: corrections are made on slots before, or on budgets and chests after.

Code: `Manifest.ts` and `Manifest.vue` in `InventoryScanner`; what slots and chests add up to in `Utils/ChestContents.ts` (`content_of` for slots, `add_up` for materials and chests by id; free of stores and wasm, keep it so); saved pages, merging and snapshots in `Utils/Scans.ts`; chest types, `merge`, `to_serca`, `process_chests` in `Utils/Chest.ts`; `Common/ChestPanels.vue` is shared with the calculator, `Common/MaterialBands.vue` is the table of materials.

## Building it

- **Per page, slot by slot.** `live` keeps each page's slots (`SavedSlot`, keyed `"<window> <page>"`), and `content_of` adds up a page, live or saved. A page is seen once open in game in this capture (`seen_pages`) or anything on it counts.
- **Counts come from slots, not the chest list** (one chest entry can stand for several stacks). Only Good or hand-edited slots count. Irrelevant slots with an icon are saved too, so a later scan knows them. Every other recognised slot goes to `missing`.
- **An edited slot is never missing.** No amount is 1; without a tradability it is left out. An edited chest is the chest read for it, else the edit's `variants`; one that does not settle goes under "Not included".
- **A chest slot** takes the read chest (`chests_for`, preferring the slot's amount), else whatever its icon can only be.
- **Several chests must open alike** (`settle`): same contents all the way down, gold bound the same (`opens_to`; `same_as` also takes a chest holding only one obtain-all chest as that one). Else "Not included".
- **Contents take the chest's band, or their own where looser** (`content_binds`): a tradable material from a character-bound chest is tradable; a character-bound one from a roster-bound chest is roster bound, since the user picks who opens it. Gold too. Anything the table does not say takes the chest's. An inner chest hands its band on.
- **An obtain-all chest is listed once per band it gives into** ("Raid: Argeos": a tradable stones row and a character-bound leapstones row). A select-one's options all take the chest's band (no table option is looser).
- **An obtain-all chest is a chest with one option**, the bag of its contents, in the same list as select-ones; its contents are **not** added to the material cells. An inner obtain-all joins the bag, any other inner chest is opened in turn.
- **Select-one:** each option is a bag `label -> amount`, inner chests flattened into it (or into options). An option that is neither material nor table chest (Solar Grace) or is chance is not offered, the others go through. Stacks of one band and kind giving the same are one (`add_stack`); options are kept sorted.
- A select-one with one option left stays a select-one (`obtain_all: false`); the user deletes it if they would take what was not offered.
- **No chest holds a chest.** The one hole: an obtain-all option holding a select-one with a real choice would lose it; no chest is like that.
- **What a chest gives only with a chance is not counted**, as if it held the rest alone (`chances` in `chests.json`, dropped where `OPENS` is made): the jackpots of the "Lucky ... Random Chest"s, the extra bars of Small Safe, Hefty Gold Sack and Large Gold Chest. So each counts at its worst case.
  - **Gap, left until Part 2 is out (user): they are really random chests** and should be treated like the ones below, listed apart and not counted until opened. Today the scanner accepts them. Don't change it before then, as Part 2 shakes up the chests anyway. Not the average either: it would make stacks of 1.15 select-one chests.
  - `chances` alone doesn't pick them: the 17 Primal Island bundles have it too, for an island soul that is no material, and are rightly counted. The ones to move are the 12 where what has the chance is a material, gold or a chest.
- **Random** chests are listed apart and go no further, like "Not included".
- **Currencies** come from the scan result with hand edits (`shown_currency`, `Currency.md`), not from slots. One not good yet is listed missing and counts 0: a currency is never taken from an earlier export, so a forced export writes 0.
- **Irrelevant chests are nothing**, including a hand-set chest whose chests are all irrelevant.

## Names

- `items.json` rows carry `label`, the material label of `Constants.ts`. Slots map by `icon`, chest contents by `title`. An icon shared by rows of different labels (books) maps to nothing: the slot counts under its own `label` or the material it was set to (`SHARED_ICONS`). Gold and Silver come only from chest contents and currencies, never slots.
- Chest contents come from `chests.json` by id (`Game/Generated data.md`), inner chests by id, never by title. Rust reads both files, so a change needs `pnpm run wasm`.

## Saved pages and other characters

Pages persist slot by slot (`scan_pages` in the roster config): place, icon, item, label, tradability, amount, chests read. An export replaces every page it saw (same roster, owner, window, page). Roster storage belongs to the roster (`char_id` null), the rest to the character (`ROSTER_WINDOWS`); `by` is who scanned.

- **A page not open in game is taken as unchanged since its last export** (`own_pages`), whatever happened to budgets since. Once opened, the live page replaces it, complete or not. A page never saved counts as empty.
- The same saves are the scanner's priors (`scan_priors`, `Slot grid.md`).
- Other characters' saved pages (`other_pages`) add their roster-bound and tradable materials and chests; their char-bound stay theirs.
- **Accepted:** an item moved to a page not shown again, or to another character, counts twice; a stack that swapped places with one of the same icon is taken as that one.
- Deleted characters' pages are dropped. Currencies are saved apart (`scan_currencies`), for analytics only.

## Export

`export_manifest`, in this order:

1. Manifest and live slots are read first, so the slots set irrelevant next are **not** saved (saved, they would be irrelevant on the next scan).
2. Every missing slot is set irrelevant by an edit.
3. "Before export" snapshot.
4. The character's bound budget is overwritten with its char-bound band; the roster's roster-owned and tradable columns with the merged bands; free taps with the sum of the three; a cell nothing holds is 0. **Nothing is converted:** a Serca character's T4 materials go under T4 labels and the calculator counts them as Serca (`Frontend/Wasm contract.md`). Char-bound chests go to `profile.chests`, the rest to `roster_chests[roster_id]`.
5. The pages and currencies are saved, then an "After export" snapshot.

## Snapshots

`snapshots` in the roster config: the whole roster's budgets, chests, tiers, upgrade grids, disabled labels, prices and cached optimizer results at a time (`Snapshot` in `Scans.ts`), taken before and after each export and by hand on the Income page (`Frontend/Income.md`).

- One whose names, materials and chests equal the latest is not added (`budgets_of`), so a grid, tier or price change alone never adds one.
- Every amount is the typed value, a disabled one too, never `MAX_AMOUNT`.
- They are of budgets, not the scan, so edits and auto-deductions between exports show as the difference from one's "after" to the next's "before".
- They are uploaded unless opted out, and an export's `by` starts a lostark.bible follow-up (`Services/Analytics.md`).

## The page

- Hidden behind a warning while any slot is missing; opened anyway, those slots are not in it. "Some information from the previous scan was used" lists slots taken on a prior (`assumed`) and saved pages not opened (`saved`).
- Material tabs per tier default to Serca once any Serca-only material is found. A T4 character with Serca-only materials of its own gets the tier-convert button.
- Amounts are read-only, what the export writes. "+c from T4" and "+m from chests" (one-option chests only) are shown, never exported.

## On the calculator page

`process_chests(chests, tier, coins)` turns the character's and roster's chests (`active_chests`) into what is shown and sent (store getter `processed_chests`); none of it is stored.

- Lower tiers' materials become the character's tier's, unrounded; on Serca a converted chest is roster bound at best, all of it (a stack has one band). Labels of other tiers, dominated options (label for label, missing = 0) and empty chests are dropped. Tradable gold is kept. Alike stacks merge. In Part 2 what gives Growth Coins is handled too (`Frontend/State and persistence.md`, "Growth Coins").
- **The key is band + options**, `chest_states` is keyed by it, and a state is indexed in the key's sorted option order, not the scanned one.
- `chest_gains` mirrors Rust's `resolve_chests` / `apply_chest_state` (a missing or unfitting state puts the stack on its first option, each band floored). Keep them the same.
- **"Edit chests"** (`ChestEditor.vue`) edits the stored, unprocessed chests. Forbidding one puts its stored key in the profile's `forbidden_chests` (per character, also for roster chests; keys come from contents, so it survives a re-export). Forbidding from the calculator's view forbids every stored chest whose processed key matches.

Tests: `tests/chests.test.ts`, `tests/scans.test.ts`.

## Don't try

- Don't convert T4 to Serca on export or in `change_tier`: it bakes a choice into budgets and loses the T4 remainder; converting in `change_tier` as well counted it twice.
- Don't spend T4 before Serca in the deduction: the user should see what the game shows.
- Don't add manifest overrides (editable cells or chest counts): an override per label and band has no page, so it can't be told what to replace when only some pages are seen again.
- Don't write a scan straight into the roster's columns: a second character replaced the first one's finds. Save pages per owner and merge.
- Don't merge or cover saved pages per window: an unopened page would count as empty, and one opened page uncovered the whole window.
