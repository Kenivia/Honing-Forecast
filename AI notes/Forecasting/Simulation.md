# Player simulation

Simulated buying players at observed prices, to measure what simpler demand models miss before one is chosen for fitting (`Market model.md`). Demand side only: sellers and price formation come later. What the runs have shown is in `Further learnings/Simulation findings.md`.

## Rules (the user, 2026-12-05)

- A buying player decides to do a set of upgrades, commits, rolls the outcome and buys whatever it lacks (the `simple` rule's plans, as on the site). A player who gives up after bad luck is not modelled.
- **One-character rosters** only, for now.
- **Gear, not item-level brackets**: each character carries its gear (weapon and five armour pieces, each with tier, level and advanced level) and its item level follows as in the game (`Domain knowledge.md`, "Item level"; the vambrace counts for nothing). Upgrades follow the path order of `timeline.path`, one piece at a time within a level, weapon then armour. The fit is against lostark.bible's own 10-ilvl bins, not the path's steps (the user, 2026-12-05: item-level steps hide the vambrace and the transfer's jumps).
- **A commitment** is the next k upgrades (one level on one piece each, in path order) the gear lacks within its current path step (the item-level breakpoints of `timeline.path`), never past it: k = max(1, round(size × the step's upgrades)), e.g. 24 for +11 to +14, 6 for an advanced step. `size` is fixed per player by `commit` (the user, 2026-12-05: sweep the direction): `step` 1 (the first choice), `piece` 0, `q` its q (the cautious saver, who waits until it can afford bad luck, commits to whole breakpoints), `inverse` 1 − q, `uniform` uniform from 0 to 1 in steps of 0.05, independent of q (drawn once per player, not per commitment: redrawing would let a player that failed the check try a smaller one).
- **Commit rule**: a player commits when the q-th percentile of the commitment's gold cost, after what it owns, fits its tradable gold. q is fixed per player, drawn from a mix. The check only needs to be rough.
- **Income multiplier**: each player's income (materials and gold) is multiplied by a value from 0 to 1, fixed per player and drawn from its own mix, independently of q (default 1 for everyone). Income goes by the character's 10-ilvl bin.
- **Transfer to Serca** (the user, 2026-12-05; the rule as the frontend's `T4_TO_SERCA`): a T4 piece at +20 with advanced 40 moves to Serca +11, +21 → +12, +22 → +13, +23 → +14, +24 → +16, +25 → +18 (item level unchanged up to +23, +5 at +24, +10 at +25). It costs thorns, the Serca raid's crafting material, 50 a week from the launch: the weapon 40 first, each armour piece 15. So the weapon moves in week 1, four armour pieces in week 2, the last in week 3; later pieces move at once (other sources by then). A character honing T4 is blocked from a Serca commitment whose pieces have not moved. Parked characters never move.
- **Window**: Serca's launch (2026-04-15) to the day before the vambrace (2026-10-21), 27 weeks; one path in force throughout.
- **Start**: lostark.bible's last page before the launch (03-31) by 10-ilvl bin, 1640+. The site stopped at 1740, so 1750+ is `at(1740)² / at(1730)` (1.25% of 1640+) and nothing above the T4 cap (1755). Each bin's share is split evenly over the gear states of the pre-Serca T4 path in it (`T4_START + T4_END`, one piece at a time, 115 states). Two rules for stock and gold (`start_rule`):
  - `age` (time since the last commitment, the user 2026-12-05): A, the weeks the player's commit rule takes to pass on its first commitment (after its transfer) from nothing at the income of the week before Serca (`pre_income`, so T4 materials and gold only; capped at `age_cap`, 52), by starting state, q and income multiplier; the player's age is uniform from 0 to A and it owns that many weeks of its income, labels in `zero_labels` (default shards and both fusions, the bottlenecks then) left at 0. Arrivals use the same A.
  - `uniform` (the first guesses): red, blue and leaps of the first commitment's tier one uniform share (0 to 1, the same for all three) of its pity amount; gold uniform from 0 to `start_gold_weeks` (10) weeks of the player's own gold income.
  - Silver is ignored.
- **Parked characters** (dropped, or their player quit) never hone again, earn nothing and buy nothing, but stay in lostark.bible's counts at their item level:
  - parked at the start: `1 - scale × active`, `active` lostark.bible's active share of the state's 20-ilvl bracket at launch (`population.active`, below), the scale `active_scale` below 1730 and `active_top` from 1730 (mains: in the site's analytics most characters past 1730 hone within a month, most below do not; `HF analytics.md`). Without `active_scale`, the first stand-in: linear in item level from `park_1640` to `park_1730`, flat above.
  - drop-out: an active character parks with a constant weekly chance (`dropout`). Returning is not modelled.
- **Arrivals**: new characters at a fixed weekly rate (`arrivals`, a share of the starting characters). With `arrive_from` (an item level, 1680) a starting state from there up by the starting shares, parked like the starting characters; unset, at 1640 and never parked on arrival. lostark.bible's count at 1640–1679 stayed flat from 03-31 to 10-25 (+4k, −5k) while 1680+ grew 81k (12% of the 1640+ count at the start): new characters, or ones newly seen, appear at 1680+.
- **Roster gold** (`top_gold`): tradable gold income times this from 1730, a stand-in for a main spending its alts' gold (not needed in the fits so far).
- Raid item-level gate pressure: to be added after the first comparison.

## Models

All four share model c's commitments, so they differ only in who makes them and what they buy.

| Model | Who commits | What a commitment buys |
| --- | --- | --- |
| c | the q rule | its own rolled outcome less its own stock |
| b | as many upgrades per step and week (one level on one piece each, `Acc::upgrades`), in the commitments of players picked at random among the active players on the step (debt allowed) | the same |
| a | c's commitments | its share (by expected use, per label) of the whole step's expected shortfall at the mean stock of the active players on the step, so how the step is split does not matter |
| 0 | c's commitments | the expected use, nothing owned (what `step_costs` gives) |

b against a is the convexity of the shortfall in what is owned; c against b is who commits. Model a is a snapshot: the mean stock at the week of the commitment, not the income that arrives while a step is done piece by piece; with small commitments it overstates c (a/c 3.3 with `piece`). Before 2026-12-05 it bought each commitment's own shortfall at the mean stock, which with `piece` understated (0.52).

## Code

- `research/forecasting/sim_inputs.py` (`python -m forecasting.sim_inputs`, ~5 s): `inputs/sim_inputs.json` with the weeks, the path (each upgrade with its `timeline.scale` factors), weekly prices per region (`costs.prices`), one character's weekly income by 10-ilvl bin (1640 to 1800) and week (`income.table`, `[bound, tradable]` per label, roster scope in full, gems and special leaps dropped) and in the week before the window (`pre_income`), and the starting states (gear, item level, share, active share).
- `population.active(df, date)`: lostark.bible's combat power sample (recently active characters) over its stats page (every character seen), per 20-ilvl bracket: the archived character pages of the 21 days before `date` (`research/income/data_fetcher/wayback_cpd.jsonl`; the middle page per class, both combat power types, DPS and support) against the last stats page before, summed over the 21 classes in both. At Serca's launch: 1640–1659 0.001, 1660–1679 0.007, 1680–1699 0.84, 1700–1719 0.86, 1720–1739 0.82, 1740+ 0.79. What the site counts as recently active is not known; the cliff at 1680 may be its cut-off.
- `crates/simulation` (`hf-simulation`, `cargo build --release -p hf-simulation`; `hf-simulation <config.json>`):
  - `prep.rs`: per region and week, each upgrade solved alone by `simple::solve` (nothing owned, advanced full on grace, as `plan_costs`), then pools of `pool` sampled outcomes: one per path upgrade on a single piece (`Pools::unit`) and one per whole step (`Pools::step`, armour ×5), each with its mean and pity amount (every normal upgrade at its last tap; advanced the most of 1024 runs, label by label). A pool keeps only labels used and priced that week, and gold (unpriced ones, scrolls and Serca books, are never bought).
  - `sim.rs`: `Piece` / `Gear`, `World::next` (the next commitment: `Commit::Step` when a whole step is left, else `Commit::Pairs` of (unit, pieces); and whether a piece in it waits for its transfer), `apply`, `fill` (outcome i of a commitment: the step pool, or the unit pools summed, the pieces of one upgrade 7919 outcomes apart), `transfer`. Each character's arrival week and parking week are fixed when it is made (`init`), so every model sees the same active characters. `full` (model c; players in fixed chunks of 1000 in parallel, merged in order so a seed repeats exactly; each chunk caches the first `check` outcomes of every commitment it checks, by week and commitment) and `paired` (b, a and 0, sequential, on c's commitments by week, `Acc::made`). The commit check uses the first `check` outcomes; a roll is a random outcome, shared by all players. Bound gold pays tap gold first; purchases come out of tradable gold.
  - Outputs per character: `bought.csv`, `spent.csv`, `steps.csv` (characters on each step at the start of each week, parked ones among them, and commits), `ilvl.csv` (characters and parked ones per 10-ilvl bin, and the active ones and those of them that commit that week; models c and b), `pools.csv` (each step pool's mean use), `ages.csv` (the age rule's A by starting state), `timing.json`. Counts are divided by the starting characters, so arrivals push totals past 1.
- The roll helpers `normal_used` / `adv_used` live in `hf-core` (`honing_utils/used.rs`), shared with the arena's replays.
- `models/simulation.py`: `run(cfg)` builds the binary, keys the run by its config plus the inputs' hash and keeps it in `runs/simulation/<id>/`; `load`, `observed` (lostark.bible's share of 1640+ characters at or above each bin from 1650 to 1790, by week), `simulated` (the run's, as a share of the characters present) and `fit` (both regions averaged against observed; `d` = sim − obs). `DEFAULTS` hold a best fit (uniform sizes; progression does not choose among the size rules, `Further learnings/Simulation findings.md`).
- `sim_sweep.py` (`python -m forecasting.sim_sweep <name> <players> <grid.json>`): a grid over any config keys; per setting the fit's RMS and mean error (total and per bin), NAE's gold and model gaps, and the share of active character-weeks with a commitment at 1730+ and below, one row each in `runs/sweeps/<name>.csv`, resumable. About 4 s a setting at 20k players (pool building takes most).
- `gui/simulation_page.py` ("Player simulation"): new runs (only runs with `ilvl.csv` are listed), then purchases per week by model, window totals and ratios to c, progression against lostark.bible by bin with the fit's error, commits per step and week.

## Checks

- Step pool means match `step_costs.parquet` for every step and label (mean error under 1%, single weeks within a few percent).
- A seed repeats byte for byte. Window totals moved 1–2% between seeds at 100k players under the first start rules; single weeks of the small Serca stone purchases 20–30%.
- A run of 20k players per region takes about 4 s (pools 1.5 s, model c 0.1–0.4 s, models b, a, 0 about 0.4 s per region).
- Seed noise of the step-based progression error (before the gear rework): ±0.001 at 20k players, ±0.0004 at 100k; gold ±3% and ±0.5%.

## Open

- **The starting state is partly guessed**: the parked share is lostark.bible's active share times two fitted scales; the top of the start (1750+) is extrapolated; within a bin the states are spread evenly.
- **Progression does not pin the demand level**: drop-out, arrivals and the parked share trade off, and settings that fit equally well differ in gold spent (`Further learnings/Simulation findings.md`).
- **The vambrace** (from 2026-10-21) gives no item level: past the window, lostark.bible's bins cannot see it, so its share of honing must come from samples (the site's gear lookups, per slot) or prices.
- Surplus tradable materials are kept, not sold; one character's gold only (a real main gets its alts' gold).
