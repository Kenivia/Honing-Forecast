# Player simulation

Simulated buying players at observed prices, to measure what simpler demand models miss before one is chosen for fitting (`Market model.md`). Demand side only: sellers and price formation come later. What the runs have shown is in `Further learnings/Simulation findings.md`.

## Rules (the user, 2026-12-05)

- A buying player decides to do a set of upgrades, commits, rolls the outcome and buys whatever it lacks (the `simple` rule's plans, as on the site). A player who gives up after bad luck is not modelled.
- **One-character rosters** only, for now.
- **A commitment is one whole path step**: the item-level breakpoints of `timeline.path` (the table in `Domain knowledge.md`).
- **Commit rule**: a player commits to its next step when the q-th percentile of the step's gold cost, after what it owns, fits its tradable gold. q is fixed per player, drawn from a mix. The check only needs to be rough.
- **Income multiplier**: each player's income (materials and gold) is multiplied by a value from 0 to 1, fixed per player and drawn from its own mix, independently of q (default 1 for everyone).
- **Window**: Serca's launch (2026-04-15) to the day before the vambrace (2026-10-21), 27 weeks; one path in force throughout.
- **Start**: players spread over the path by lostark.bible's shares at Serca's launch (1640+; T4 past +20 counts as on the Serca +12 step). Red, blue and leaps of the step's tier: one uniform share (0 to 1, the same for all three) of the step's pity amount; no shards, fusion, juice or books (the bottlenecks then); silver ignored. Gold: uniform from 0 to 10 weeks of the player's own gold income (multiplier included), by band.
- **Parked characters** (dropped, or their player quit) never hone again, earn nothing and buy nothing, but stay in lostark.bible's counts at their item level:
  - parked at the start: a share by step, linear in item level from `park_1640` to `park_1730` and flat above. A stand-in: the real starting state is unknown and is the next thing to resolve.
  - drop-out: an active character parks with a constant weekly chance (`dropout`). Returning is not modelled.
- **Arrivals**: new characters appear at 1640 at a fixed weekly rate (`arrivals`, a share of the starting characters), with the same starting rules as a player on that step; they can drop out, not start parked.
- Raid item-level gate pressure: to be added after the first comparison.

## Models

All four share model c's commit counts per step and week, so they differ only in what a commitment buys.

| Model | Who commits | What a commitment buys |
| --- | --- | --- |
| c | the q rule | its own rolled outcome less its own stock |
| b | the same number per step, picked at random among the players on it (debt allowed) | the same |
| a | as c's counts | the expected shortfall at the mean stock of the players on the step |
| 0 | as c's counts | the expected use, nothing owned (what `step_costs` gives) |

b against a is the convexity of the shortfall in what is owned; c against b is who commits.

## Code

- `research/forecasting/sim_inputs.py` (`python -m forecasting.sim_inputs`, ~5 s): `inputs/sim_inputs.json` with the weeks, the path (each upgrade with its `timeline.scale` factors), weekly prices per region (`costs.prices`), one character's weekly income by step and week (`income.table`, `[bound, tradable]` per label, roster scope in full, gems and special leaps dropped) and the starting shares.
- `crates/simulation` (`hf-simulation`, `cargo build --release -p hf-simulation`; `hf-simulation <config.json>`):
  - `prep.rs`: per region and week, each upgrade solved alone by `simple::solve` (nothing owned, advanced full on grace, as `plan_costs`), then per step a pool of `pool` sampled outcomes (armour ×5), its mean and its pity amount (every normal upgrade at its last tap; advanced the most of 1024 runs, label by label).
  - `sim.rs`: each character's arrival week and parking week are fixed when it is made (`init`), so every model sees the same active characters. `full` (model c; players in fixed chunks of 1000 in parallel, merged in order so a seed repeats exactly) and `paired` (b, a and 0, sequential). The commit check uses the pool's first `check` outcomes; a roll is a random outcome of the pool, shared by all players. Bound gold pays tap gold first; purchases come out of tradable gold. A label without a price is never bought and counts as owned (advanced scrolls, Serca books).
  - Outputs per character: `bought.csv`, `spent.csv`, `steps.csv` (characters on each step at the start of each week, parked ones among them, and commits; divided by the starting characters, so arrivals push totals past 1), `pools.csv` (each pool's mean use), `timing.json`.
- The roll helpers `normal_used` / `adv_used` live in `hf-core` (`honing_utils/used.rs`), shared with the arena's replays.
- `models/simulation.py`: `run(cfg)` builds the binary, keys the run by its config plus the inputs' hash and keeps it in `runs/simulation/<id>/`; `load`, `observed` (lostark.bible's share past each step) and `simulated` (the run's, as a share of the characters present).
- `sim_sweep.py` (`python -m forecasting.sim_sweep <name> <players> <grid.json>`): a grid over any config keys; per setting the progression error against lostark.bible (share past steps 0–7, both regions averaged; total and per step) and NAE's gold and model gaps, one row each in `runs/sweeps/<name>.csv`, resumable. About 2.3 s a setting at 20k players.
- `gui/simulation_page.py` ("Player simulation"): new runs, then purchases per week by model, window totals and ratios to c, progression against lostark.bible, commits per step and week.

## Checks

- Pool means match `step_costs.parquet` for every step and label (mean error under 1%, single weeks within a few percent).
- A seed repeats byte for byte. Window totals moved 1–2% between seeds at 100k players under the first start rules (same gold for everyone); single weeks of the small Serca stone purchases 20–30%.
- A run of 100k players per region takes about 7 s (setup 0.5 s, model c 2.3 s, models b, a, 0 0.6 s per region).
- Seed noise of the progression error: ±0.001 at 20k players, ±0.0004 at 100k; gold ±3% and ±0.5%. Settings within 0.002 of each other at 20k are a tie.

## Open

- **The starting state is unknown** (the next thing to resolve, the user). The parked share at the start is a stand-in, linear in item level; with it progression fits lostark.bible to about 0.015 (share past a step), but the share past 1750 stays about 2.5 points low, which the linear shape cannot fix.
- **Progression does not pin the demand level**: drop-out, arrivals and the parked share at 1730 trade off, and settings that fit equally well differ 1.6× in gold spent (`Further learnings/Simulation findings.md`).
- Surplus tradable materials are kept, not sold; one character's gold only (a real main gets its alts' gold).
