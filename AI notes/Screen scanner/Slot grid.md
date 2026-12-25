# Slot grid

The scanner page's view of every slot of the three windows, coloured by how far the scanner got, with a dashboard to inspect and correct one. The scan is a snapshot: amounts are assumed not to change while it is taken.

Code: `ScanStore.ts`, `SlotGrid.vue`, `SlotCell.vue`, `SlotDashboard.vue`. The status is worked out in Rust (`slot_status` in `scan_result.rs`, tests in `scan_result_tests.rs`), with a reason sentence for the user and a value (the tooltip's amount, else the icon's number).

## Status

| Status | When |
| --- | --- |
| not in the result (`?`) | page not looked at yet |
| Pending | recognised, number not read |
| Good | a material showing under 9999; a tooltip resolved to it; an accounted-for chest |
| NeedHover | a material at 9999+ with no tooltip; a chest not accounted for; a shared icon (books) with no tooltip |
| NeedTradability | would be good, but no tooltip gave tradability and the game's table does not settle it |
| Error | a tooltip resolved to it gave no amount |
| Irrelevant | matches no icon, or a chest opening to nothing counted |
| edited | set by hand |

- **Every slot needs its tradability**, which only a tooltip gives, so every material needs a hover even when its number reads.
- The tooltip is trusted over the icon number; a disagreement is not an error. A number with no digits is 1.
- A slot is only good on a tooltip once the title is read, which says which slot it belongs to.
- The number's spinner comes from the result's `reading`; a re-read keeps the old amount and status meanwhile.
- **Priors: what the last export saved is taken on trust** (`Prior`, `set_priors` in `scanner_state.rs`; `scan_priors` in `Manifest.ts`), given once when the state is reserved. While a slot shows the icon it had at that place, it takes the prior's tradability, book label, chests (narrowing what its art can be) and hand-set item. A tooltip always wins, the amount is always the number now, and a prior of chests that count for nothing makes the slot irrelevant. Such slots are `assumed` (only the manifest says so). An export mid-capture does not update them. Accepted: a stack swapped with one of the same icon is taken as the other. Matching by icon window-wide is an idea only.

## Chests

- **A chest is a slot whose icon is a chest's template** (`<icon>@<rarity>`, a top row of `chests.json`); any other shows as irrelevant. It can be the chests of every icon it may be drawn with (`variants`), filtered by whether an item level is written across it.
- **One that can only open one way needs no hover** for its contents, only for tradability.
- **Matched per column**, since a pushed-up tooltip only tells the column. A chest read there counts when its icon is one the slot may be; the slot is good when the amounts match, the chest was read or a tooltip resolved on that slot, or (misread number) as many such chests were read in the column as slots show it. So stacks alike in a column go green from one hover.
- **An irrelevant chest makes its slot irrelevant** by the same rules, **but never without a hover**, since a look-alike would otherwise drop a counted chest unseen.
- A chest the client has no contents for is not in the table: set it to Irrelevant by hand.
- The chest's title plays no part.

## The page and edits

- A window shows the page the game shows, until a tab is clicked. A page not open this capture but saved by an export is covered, saying the previous scan is used. Currencies are selected into the dashboard like slots (`Currency.md`).
- **Bound option values flicker an open dropdown:** Vue re-sets every `:value` on each render and Chrome redraws an open `<select>` on any option write. The page re-renders during capture, so option loops carry `v-memo`; any new one there needs it too.
- **The item dropdown** has one entry per material for a shared icon and, for an icon drawn for chests opening differently, one per group (`CHEST_GROUPS`, `choices` in `Manifest.ts`). The bare icon blocks saving until a group is picked.
- **Save edit and Okay** need both amount and tradability (not for Irrelevant). Okay keeps what was read; Retry forgets the slot, edit included.
- **The page owns the edits** (`edits` in `ScanStore.ts`). An edit keeps the icon matched then (the prior goes by it) and a chest's `variants` (ignored by Rust). They go to Rust with the next scan (`apply_edits`), which leaves those slots alone: no matching, no tooltip writes, not counted in the column, not in the result.
- Addresses are copied out of reactive state: a proxy cannot be posted to the worker.
- After Stop the grid and edits still work. Starting a capture, applying a settings change, Reset scan or switching character without moving the scan calls `reset_scan`.
- "Show debug options" (sidebar, on by default on dev builds) shows the upload input and debug-capture controls.

## Don't try

- Don't make a slot that can only be irrelevant chests irrelevant without a hover: a fusion material chest scoring 0.950 as look-alike art was dropped unseen.
- Don't settle a template shared with an irrelevant chest without a hover: the daily chests are drawn like a "Romantic Tent Set", and the fusion material chest like the same chest of older tiers.
