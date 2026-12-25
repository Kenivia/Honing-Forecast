# Domain model

How `crates/core` represents the problem. Layout of `crates/core/src`: `payload.rs` and `parser.rs` (the input), `upgrade.rs`, `tuning.rs`, `probe.rs`, `helpers.rs` (`my_dbg!`); `honing_utils/` (materials, chests, supports, `StateBundle`, an upgrade's distributions, `used.rs` roll helpers shared with the arena and simulation), `advanced_honing/`, `constants/`, `eval/` (the evaluator), `optimizer/` (with `state.rs`, the lab in `lab/`), `ui/` (what only the page asks for: histogram, gold distribution, marginal prices). Field names on these structs are effectively API: the frontend reads the serialised structs directly.

## Structs

- **`Payload`** (`payload.rs`): what JS sends, hand-mirrored in `frontend/WasmInterface/PayloadBuilder.ts` (no generated binding).
- **`PreparationOutput`** (`parser.rs`): everything derived once: the `MaterialTable`, materials in row order, valuation plans and precomputed bands, chests, free-tap budget, event-adjusted `JuiceInfo`.
- **`MaterialTable`** (labels, label to row), **`OneMaterial`** (owned amounts and prices), **`ValuationPlan`** (what a leftover unit of each band is worth): `honing_utils/materials.rs`.
- **`Upgrade`** (`upgrade.rs`): one +N to +N+1 step on one piece: probability distribution, per-material cost supports (`cost_dist`), `State`, and a `Spare` of the previous state's distributions.
- **`State`** (`optimizer/state.rs`): the decision for one upgrade, what the optimizer mutates. Normal honing: the set of juice/book ids on each tap. Advanced: two strategy indices (juice, scroll), each "use it on the first N grace or non-grace taps".
- **`Support`** (`honing_utils/support.rs`): for one upgrade and material, the amount consumed at each outcome with its probability.
- **`Tuning`** (`tuning.rs`): every evaluator and optimizer knob, overridable by name from the arena. The default is production; `Tuning::reference()` is the accurate evaluator for reported numbers.
- **`StateBundle`** (`honing_utils/state_bundle.rs`): one complete candidate solution: upgrades, free-tap order (`special_state`), chest openings (`chest_states`), prepared inputs, caches (`special_cache`, `adv_cache`, `gold_memo`) and the last metric. `StateEssence` is the hashable subset (states, order, chest states), also what the arena stores. `evaluate` is the metric; `choice_stacks` and `upgrades_of` are the common filters.
- **`Chest`** (`honing_utils/chest.rs`): "Chests" below.

## Index conventions

Shared with the frontend and the constants JSON; nothing enforces them at compile time.

- **Pieces**: 0-4 armour, 5 weapon, 6 vambrace, 7 belt (Part 2 only, costs as armour); `NUM_PIECES` is 8. Piece *type* is a separate index: armour, weapon, vambrace. The T4 JSON is "Vambrace padded": T4 has vambrace rows, with free-tap cost 9999999.
- **Upgrade index**: target level minus one (normal); block number (advanced).
- **Materials** (`support_index`): `NUM_BASE_MATS` base materials in fixed order (Red, Blue, Leapstones, Shards, Fusion, Gold, Silver), then one row per juice id (`table.juice_row(k)`). The order comes from the payload's `material_labels`; the base prefix must match the cost tables, which carry no labels. Ask `MaterialTable`, don't compare an index with a literal.
- **Juice ids**: row order in the tier's constants JSON. The first two are the juices, higher ids books and scrolls; several places rely on the split.
- **Tier**: 0 T4, 1 Serca, 2 Part 2 slot honing (`Game/Part 2 update.md`). Part 2 is normal honing only, with no failure bonus, unlocks, advanced, books, leapstones, shards or free taps: their rows are kept, all 0, so every tier has one layout. **Its book pools are empty**, and an empty pool has the stride of the one after it, so code finding a pool by stride must skip empty ones.

## Materials and prices

A material is owned in three **bands**: character-bound, roster-bound, tradable. A `ValuationPlan` says what one *leftover* unit of each is worth (nothing, the taxed sell price, or the buy price), and the three must not decrease across the bands (`bands()` asserts).

`ValuationPlan::bands` gives the cumulative `(threshold, marginal value above it)` list the evaluator integrates against: entry `i`'s price applies to `(threshold_i, threshold_{i+1}]`, and the **last** entry's price is what a unit costs to buy above the total owned.

**The list length is the cost**: a leftover evaluation per entry past the first, even where the price gap is zero (multiplied by zero after), and no work at one entry. Three collapses keep it minimal (`every_plan_produces_a_minimal_list` locks them in):

- a zero-width band's entry drops out;
- consecutive equal prices are one band;
- an all-zero list becomes `(0, 0)` (a disabled material).

The first two must **not** remove the final entry: it is a buy price, not a credit, so dropping it shifts the whole function by a constant, silently erasing a band's credit where sell equals buy price (the frontend's `sell_tax` leaves a bundle price of 1 gold or less untaxed). Where the final entry repeats the price under it, it costs nothing (`one_dimension_average_gold` skips it) but still carries the base term. So a fully market-valued plan is free to evaluate.

**Gold's tradable band is worth face value in every plan** (`all_bands` forces `Market`, price 1). So every metric is gold spent past char-bound and roster-bound gold *minus* tradable gold owned (stock and chests), and can be positive; that is what lets the optimizer value a chest option of tradable gold. The UI adds it back to show gross spend (histogram output `tradable_gold`: Gold's settled tradable band, floored at 0). `prep_output.materials` keeps the real stock, so Gold's graph and `chance_within` count it.

A payload carries several plans: the optimizer uses `plans[optimizer_plan]`, the histogram reports a metric per plan.

## Chests

A `Chest` is a count, the band it is owned in and its options, each a `label -> amount` map of what **one** chest gives. An obtain-all chest is a chest with one option, and no chest holds a chest (the frontend flattens them, `Screen scanner/Manifest.md`). The keys of `Chests` are the frontend's (from band and options); Rust never reads into them.

- A **`ChestState`** is how one stack is opened: one number per option, summing to the count, under the chest's key, so a state from an earlier run still finds its chest. A state that does not fit (count changed) or is missing falls back to everything on the first option.
- **`resolve_chests`** turns states into amounts per row and band, plus special leaps, fractional (a T4 material converted to Serca is a fifth) and unrounded. Every label must be a row of the tier or `special_label` (the free-tap budget): the frontend converts tiers and drops the rest (`process_chests`), anything else panics.
- **`apply_chest_state(update_materials)`** floors the gains, adds them to `base_materials` and `base_special_budget`, rebuilds `bands` and `special_budget`. **So `prep_output.bands` and `special_budget` are always those of the current chest states; `prep_output.materials` is not** (only the histogram reads it and passes `true`). Anything changing `chest_states` must call it; `set_chest_state` does.
- **An amount may be negative** (an option that costs gold, `Frontend/Choices.md`). `OneMaterial::settled` takes a negative band from the looser bands above (char, roster, then tradable). Only tradable can stay negative (owing): `bands` makes a negative total the single entry `(total, buy price)`, exact because the metric is linear there.
- `special_cache` is keyed by the free-tap budget and then the order.

## Probability model

- **Normal honing**: "succeeds on exactly tap i", up to pity. Slot 0 is reserved for the free-tap outcome, otherwise zero.
- **Advanced honing**: a memoised recursion over the XP / grace state giving three distributions (paid taps, juices, scrolls). The memo (`adv_cache`) is expensive, so it round-trips through JS.
- **Free taps**: `special_state` is a permutation of upgrade indices; free taps are tried on one upgrade until it succeeds or the budget runs out, then the next. The restriction is deliberate: one outcome per prefix of the order keeps the evaluation linear in upgrades.

## Game data

JSON in `crates/core/src/constants/` embedded in the binary, one file per tier wired in (`constants.rs`; the other files there are older):

- `T4 Nov 2026.json`: rates from the game, the rest from a Google Sheet (`T4 July 2026 (Vambrace padded).json`).
- `Serca Oct 2026.json`: normal honing from the game, the rest the sheet's. Juice ids: Glacier's 0, Lava's 1, Tremor books 2-5 (12-15 armour, 12-15 weapon, 16-19 armour, 16-19 weapon), the order of the frontend's `MATERIAL_TABLE` (`Utils/Constants.ts`).
- `Part 2 Dec 2026.json`: `python scripts/game_files/honing_part2.py`, from the Korean client's numbers.

Vambrace support is partial: normal honing only, absent from the advanced tables.

### Normal taps are the game's integers

Every normal chance and the artisan are integers out of `RATE_SCALE` (100,000, the juice's scale); the rule is `Tap` in `honing_utils/update_normal.rs` (`get_tap`), certain once the artisan reaches the threshold (215,000). Floats appear only as `rate / RATE_SCALE` where a probability is needed (`chance`). The JSON keeps the game's units: `NORMAL_CHANCES`, `NORMAL_FAIL_BONUS`, `NORMAL_FAIL_BONUS_MAX`, `ARTISAN_THRESHOLD` and `EVENT_NORMAL_EXTRA_CHANCE` out of 10,000 (scaled by 10 on load), `EVENT_ARTISAN_MULTIPLIER` in percent, and the normal juice column of `JUICE_BOOKS_AVAIL` out of 100,000 (books written times 10).

- The payload's `starting_artisan` stays a fraction of the threshold; `Upgrade::start_artisan` is it rounded to the integer.
- For the UI a normal `Upgrade` carries `tap_artisan` (artisan before each tap, a fraction) and `fail_chances` (chance with nothing used, by failed taps). The frontend only indexes them (`HoningUtil.ts`); the Introduction demo (`demo.ts`) is the one JS copy of the rule.

### The generator

**`python scripts/game_files/honing.py`** writes both tiers from the game's tables (its header says how). Serca's normal honing comes wholly from the game; T4 takes only the four rate fields, since its costs in the game are undiscounted and the discount layer is not understood. Where each number is in the tables, and the open discount question: `Game/Honing data in the game files.md`.
