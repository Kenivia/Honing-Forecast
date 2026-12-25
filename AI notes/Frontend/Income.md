# Income

The character's Income sub-page (**dev only until released**): the roster's budget snapshots (`Screen scanner/Manifest.md`, "Snapshots") as one character has them, an income estimate per week, and a graph from now on of what the selected upgrades cost against what will pay for them. It is also the only snapshot explorer. Nothing outside the page reads its settings.

Code: `Components/Character/Income/` (`Income.vue`, `IncomeGraph.vue`, `IncomeJobs.ts`, `IncomeSources.vue`), `Utils/Income.ts` (pure), `Utils/IncomeSources.ts` (Auto). Tests: `tests/income.test.ts`, `tests/unit/income-choices/`. `tests/income-fixture.json` (made-up snapshots on a real save, also loadable by Backup → Import) is rebuilt by `node "scripts/mock income/run.mjs"`.

## Values and runs

- `owned_at`: the character's **current** tier, with T4 merged into Serca and what the chests give. Free taps are the special leap row, all char bound.
- A snapshot keeps no chest states, so each is run through optimizer and histogram under the **current** upgrades and settings with its own budgets and prices (`snapshot_payload`), and the result kept in the snapshot by payload hash. Until then chests use their first option.
- Runs are **one chain** (`chain_of`, `next_in_chain`): snapshots oldest first, then now, then the weeks, each starting from the state before it. The hash leaves that state out.
- **Now is pinned in time** (`income_now`): the time its budgets were first seen, not the clock. Results for now and the weeks are saved (`income_results`).

## The estimate

- Uses "After export" and "Manual" snapshots not ignored, plus now if it differs from the latest.
- A least squares slope per material over runs of points, each with its own intercept. A run starts only where the user marks "Start a new line here" (before a spend). A negative slope is used as 0.
- Three modes: **Measured** (the fit), **Auto** (sources), **Manual** (typed; pre-filled only in cells never typed). Char-bound income is per character (`bound_income`), roster bound and tradable per roster (`roster_income`).
- Cells that do not exist in game are hidden (`has_band`): Silver only roster bound, free taps only char bound.
- Weeks ahead are now plus k weeks of that income plus dated grants; chests and prices as now. By default weeks are added until the cost is crossed, within `MIN_WEEKS`..`MAX_WEEKS`.

## Graphs

- Cost graph: average tradable gold spent, value of leftovers, and leftovers plus tradable gold owned; where that last line meets the cost is about when the upgrades are affordable.
- Chance graph below, same x range: `chance_within` per enabled base material, up to a chosen band.

## Auto income

Semi-functional: there to see how it is used, **numbers still to be checked**. From `Data/income.json` (client, `scripts/game_files/income.py`) and the hand-kept `Data/income_community.json` (`Game/Community.md`). Settings per character in `income_sources` (only what was edited).

- Sources: raids (gold only for a gold earner; a ticked bonus chest adds materials and pays its gold), chaos and guardian runs, cube and hourglass, Crucible (dated), playtime, weekly mission, guild shop, Clear Medal shop, event shop, gems and hell keys behind their toggles (`Frontend/Choices.md`, "Equivalents"). Not counted: the login track.
- Materials char bound, silver roster bound, raid gold in the client's band.
- The Hell key count and other rates are constants in `IncomeSources.ts`. A new live event shop must be added to the generator (`Game/Generated data.md`).

## Don't try

- Don't break the fit at decreases automatically: a chest opened another way looks the same.
- Don't allow negative income (the user's ruling; -74.6 a week was fitted across an unmarked spend).
- Don't place now at the clock's time, or keep results for the session only: every week's hash moved and all weeks re-ran.
- Don't store optimizer chest states in a snapshot, or run snapshots cold in priority order: they belong to other upgrades and budgets; run each in the chain.
- Don't pre-fill every manual cell on each switch: it overwrites typed values. Don't parse typed values with `Number()` ("1,000" saved as 0).
- Don't draw past snapshots on the graphs: their metrics are under the current upgrades. Storing each snapshot's upgrades was tried and dropped as too complicated. Nor one material's amounts with fitted lines: redundant.
- Don't plot "chance of running out" over every material: with juices it said nothing.
