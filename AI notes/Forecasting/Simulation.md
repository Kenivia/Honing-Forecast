# Player simulation

Simulated buying players at observed prices, to measure what simpler demand models miss before one is chosen for fitting (`Market model.md`). Demand side only: sellers and price formation come later. What the runs have shown: `research/forecasting/FINDINGS.md`.

## Rules (the user's)

- A player decides on a set of upgrades, commits, rolls the outcome and buys what it lacks (the `simple` rule's plans). Giving up after bad luck is not modelled. **One-character rosters** only, for now.
- **Gear, not item-level brackets**: each character carries weapon and five armour pieces (tier, level, advanced level); item level follows as in the game (the vambrace counts for nothing). Upgrades follow `timeline.path`, a piece at a time within a level, weapon then armour. The fit is against lostark.bible's own 10-ilvl bins: path steps hide the vambrace and the transfer's jumps.
- **A commitment** is the next k upgrades (one level on one piece each) the gear lacks within its current path step, never past it: k = max(1, round(size × the step's upgrades)). `size` is fixed per player by `commit`: `step` 1, `piece` 0, `q` its q, `inverse` 1 − q, `uniform` uniform 0 to 1 in steps of 0.05, independent of q. It is drawn once per player: redrawing would let a player that failed the check try a smaller one.
- **Commit rule**: commit when the q-th percentile of the commitment's gold cost, after what it owns, fits its tradable gold. q is fixed per player, drawn from a mix.
- **Income multiplier** 0 to 1 per player, drawn independently of q (default 1). Income goes by the 10-ilvl bin.
- **Transfer to Serca** (the frontend's `T4_TO_SERCA`): a T4 piece at +20 with advanced 40 moves to Serca +11, +21 → +12, +22 → +13, +23 → +14, +24 → +16, +25 → +18. It costs thorns (the Serca raid's crafting material), 50 a week from launch: weapon 40 first, each armour piece 15, so week 1 the weapon, week 2 four armour, week 3 the last; later pieces move at once. A T4 character is blocked from a Serca commitment whose pieces have not moved. Parked characters never move.
- **Window**: Serca's launch (2026-04-15) to the day before the vambrace (2026-10-21), 27 weeks, one path throughout.
- **Start**: lostark.bible's last page before launch (03-31) by 10-ilvl bin, 1640+. The site stopped at 1740, so 1750+ is `at(1740)² / at(1730)`, nothing above 1755. Each bin's share is split evenly over the gear states of the pre-Serca path in it. Stock and gold (`start_rule`):
  - `age` (default; the user's): A is the weeks the commit rule takes to pass on the first commitment from nothing at the pre-Serca income (`pre_income`, capped at `age_cap`), by starting state, q and multiplier; the player's age is uniform from 0 to A and it owns that many weeks of income, except `zero_labels` (shards and both fusions, then the bottlenecks). Arrivals use the same A.
  - `uniform`: red, blue, leaps of the first commitment's tier one shared uniform share of the pity amount; gold uniform up to `start_gold_weeks` of own income.
  - Silver is ignored.
- **Parked characters** never hone, earn or buy again but stay in lostark.bible's counts:
  - at the start: `1 - scale × active`, `active` = `population.active` for the state's 20-ilvl bracket at launch, scale `active_scale` below 1730 and `active_top` from 1730 (most characters past 1730 hone within a month, most below don't). Without `active_scale`, linear from `park_1640` to `park_1730`.
  - drop-out: a constant weekly chance (`dropout`). Returning is not modelled.
- **Arrivals**: `arrivals` a week (share of starting characters), in starting states from `arrive_from` (1680) up, parked like the others; unset, at 1640 and never parked. lostark.bible's 1640-1679 stayed flat (+4k, −5k) while 1680+ grew 81k, so new characters appear at 1680+.
- **Roster gold** (`top_gold`): a multiplier on tradable gold from 1730 for alts' gold; not needed in fits so far.
- Raid item-level gate pressure: to be added after the first comparison.

## Models

All share model c's commitments, so they differ only in who makes them and what they buy.

| Model | Who commits | What a commitment buys |
| --- | --- | --- |
| c | the q rule | its own rolled outcome less its own stock |
| b | as many upgrades per step and week (`Acc::upgrades`), in commitments of random active players on the step (debt allowed) | the same |
| a | c's commitments | its share (by expected use, per label) of the whole step's expected shortfall at the mean stock of the step's active players |
| 0 | c's commitments | the expected use, nothing owned (`step_costs`) |

b against a is the convexity of the shortfall in what is owned; c against b is who commits. a is a snapshot (mean stock at the commitment week, not the income arriving while a step is done piecemeal), so with small commitments it overstates c.

## Code

- `sim_inputs.py` (`python -m forecasting.sim_inputs`): `inputs/sim_inputs.json`: weeks, path (with `timeline.scale` factors), weekly prices per region, one character's weekly income by 10-ilvl bin and week (`[bound, tradable]` per label, roster scope in full, no gems or special leaps), `pre_income`, starting states.
- `population.active(df, date)`: lostark.bible's combat power sample (recently active characters) over its stats page (every character seen), per 20-ilvl bracket, from archived pages of the 21 days before. At launch about 0.8 from 1680 up and near 0 below; the cliff may be the site's own cut-off.
- `crates/simulation` (`hf-simulation <config.json>`):
  - `prep.rs`: each upgrade per region and week solved alone by `simple::solve` (nothing owned, advanced full on grace), then pools of `pool` sampled outcomes, per single upgrade (`Pools::unit`) and per whole step (`Pools::step`), with mean and pity amount. Unpriced labels (scrolls, Serca books) are never bought.
  - `sim.rs`: `World::next` (next commitment, and whether a piece waits for transfer), `apply`, `fill`, `transfer`. Arrival and parking weeks are fixed at creation (`init`), so every model sees the same active characters. `full` (c) runs players in fixed chunks of 1000 in parallel, merged in order, so a seed repeats exactly; `paired` (b, a, 0) replays c's commitments by week. Bound gold pays tap gold first; purchases come from tradable gold.
  - Outputs per starting character: `bought.csv`, `spent.csv`, `steps.csv`, `ilvl.csv`, `pools.csv`, `ages.csv`, `timing.json`, and for every `sample_every`-th c player `held.csv`, `hones.csv`. Arrivals push totals past 1.
  - Roll helpers `normal_used` / `adv_used` are in `hf-core` (`honing_utils/used.rs`), shared with the arena.
- `models/simulation.py`: `run(cfg)` builds the binary and keys the run by config plus inputs hash (`runs/simulation/<id>/`); `observed` / `simulated` / `fit` compare the share of 1640+ characters at or above each bin 1650-1790 by week (`d` = sim − obs). `DEFAULTS` hold the best fit: one piece at a time, q 70% 0.9 / 30% 0.5 (chosen by the analytics' holdings; progression cannot choose).
- `holdings.py`: `compare(rid)` sets the site's analytics (tradable gold of rosters past 1730 in weeks of income; share of gold a hone took, only where gold fell) against the simulation's `held.csv` / `hones.csv` for the window's last 8 weeks, with distances `d_gold` and `d_spent` over quantiles.
- `sim_sweep.py` (`python -m forecasting.sim_sweep <name> <players> <grid.json>`): a grid over config keys, one row a setting in `runs/sweeps/<name>.csv`, resumable; about 4 s a setting at 20k players.
- `gui/simulation_page.py`: runs, purchases by model, ratios to c, progression against lostark.bible, commits.

## Checks

- Step pool means match `step_costs.parquet` (mean error under 1%, single weeks within a few percent).
- A seed repeats byte for byte.
- Seed noise at 100k players: window totals 1-2% (measured under the first start rules), single weeks of small Serca stone purchases 20-30%.

## Open

- **The starting state is partly guessed**: parked share = active share × two fitted scales, 1750+ extrapolated, states spread evenly in a bin.
- **Progression does not pin the demand level**: drop-out, arrivals and parked share trade off, and equally good fits differ in gold spent. The analytics' holdings pin size rule and q mix, but from a small biased sample after the window, with roster gold against a one-character model.
- **The vambrace** gives no item level: past the window lostark.bible's bins can't see it, so its share of honing must come from samples (gear lookups, per slot) or prices.
- Surplus tradable materials are kept, not sold.
