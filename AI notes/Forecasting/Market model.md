# Market model

Forecasting material prices with Bayesian models fitted by Metropolis–Hastings (PyMC), toward a method that is easy to explain and has parameters a user can tune. Only model 1 (the baseline) exists for materials (relic books have their own, `Relic books.md`); the user takes it a step at a time and decides each next step. The data is `Market.md`'s dataset.

## Direction (agreed, not built)

- Layers, fitted weekly: progression (characters per ilvl bracket from lostark.bible, an active-character scale per region) → material demand and supply (the calculator's expected mandatory materials per ilvl step, income per bracket from `frontend/Data/income_community.json`, a sold share) → price (target from log demand/supply with an elasticity, closed at a settling rate, plus patch shocks).
- Framed like the agricultural outlook models (OECD-FAO Aglink-Cosimo, USDA): a baseline plus user-set scenarios (patch dates, progression speed), not a pure day-to-day predictor.
- The cost side uses the calculator heavily, plans made by the `simple` (Maxroll) rule at each period's prices. Inputs and gaps: `Game/Domain knowledge.md`.
- Prototype on the mandatory materials (`MANDATORY` in `research/forecasting/data.py`) modelled together, later every honing material on the market page. Python for now; Rust later (the cost export is Rust already).
- Regions (the user, 2026-12-03): demand is the same in NAE and EUC (same progression and scale); supply differs (bots, far more on NA).
- Plans are recomputed weekly at that week's prices.
- Demand must come from purchases, not use: the player simulation (`Simulation.md`) shows that what players own, and who commits, change purchases severalfold.

## Code

`research/forecasting/` (package `forecasting`), GUI in `gui/` (Streamlit, `pnpm forecast`; `gui/app.py` lists the pages).

- `data.py`: paths, `MANDATORY`, `daily` (one value a day from the long dataset, gaps NaN), `spikes` (one-day moves that reverse).
- `kalman.py`: numba filter of a local level plus weekday effect, shared by fitting and inspection.
- `runs.py`: runs in `runs/<model>/<id>/` (`config.json`, `meta.json`, `draws.parquet` with a column per parameter plus chain and draw, `summary.csv`). The id hashes the config. Any backend writing this layout is read by the GUI.
- `models/<name>.py`: one module per model (`NAME`, `DEFAULTS`, `fit`), its page `gui/<name>_page.py`.
- `timeline.py`: the honing path per era (`path(date)`: T4 to +25 before Serca, the user's Serca order after, the vambrace from 2026-10-21) and the cost rules (`scale`: advanced 1-20 cut on 2025-12-17 against the JSON's April 2025 state, T4 +1 to +18 gold +25% before 2026-02-04, grace orbs doubled from 2026-09-16).
- `costs.py`: weekly unit prices per region, then `plan_costs` over every upgrade of the path, then expected materials per step (`inputs/upgrade_use.parquet`, `step_costs.parquet`; `python -m forecasting.costs`, ~20 s).
- `crates/arena/src/bin/plan_costs.rs`: stdin tier, unit prices, upgrades; stdout expected use of every label per upgrade, nothing owned, normal plans by the `simple` rule, advanced full juice and scroll on every grace tap. A label with no price is never bought (Serca books, which only our own passes list; silver is priced 0).
- `population.py`: lostark.bible shares at or above each bin by week (linear in time, log-linear across item levels), and the share completing each path step a week (`crossings`).
- `income.py`: one character's weekly income by item level and date, per label, band (`character` / `roster` / `tradable`, gold by kind; unknown binding counts as character-bound) and scope (`roster` = once-per-roster sources, left for later processing), from today's amounts rolled back by content dates and patch notes. Unknowns are `PARAMS`. Assumptions the comments don't all give:
  - **Rest bonus** (`rested`): x chaos days a week count as x + min(x, (7 - x) / 2) runs, which drives chaos rewards, embers and hourglass sand.
  - **Before the binding (2026-02-04):** Guardian Raid stones tradable, Kurzan / Chaos stones half of today's (`pre_bound_share`, checked against Nsbhyfr's sheets). From then on Sevek Atun, and Chaos Gate gold is character-bound.
  - **Fate Embers** (`EMBER_PERIODS`): one player's drop log (`discord_drops.csv`), split at 2025-07-23 and 2026-04-15, the first period used for all earlier dates. The log has no play counts: the user assumed 12 characters 5 days a week in 2025, 6 characters 6 days in 2026. Gold tradable, materials character-bound until 2026-02-04 and tradable after.
  - **Gems:** gcalc's cube count, not the wiki's double; character-bound, which is unchecked.
- `event_shops.csv`: event shop rows with honing materials (TjallingOtter's sheets, 2024-10 to 2027-01), spread evenly over the event, roster-bound once per roster; contents from the client's box tables (`SHOP_BAG`).
- `raid_gold_changes.csv`: raid totals before and after each gold change since 2025-07; `gate_gold` walks today's gold back through them.
- `hell.py` + `crates/arena/src/bin/hell_picks.rs`: Hell income (`Game/Paradise Hell.md`), no prices, so the same in every region.
- `sim_inputs.py`, `models/simulation.py`, `gui/simulation_page.py`: the player simulation (`Simulation.md`). `gui/inputs_page.py`, `income_page.py`: the three inputs, and income by source.

## Model 1: baseline

log price = level + weekday effect + noise; the level is a random walk. Parameters: `sigma_level` (daily step of the level), `sigma_obs` (noise), `weekday` (zero-sum, 7). Priors half-normal / zero-sum normal, scales in the GUI. Likelihood by the Kalman filter through a black-box PyTensor Op (no gradients, which Metropolis does not need); PyMC gives each variable its own Metropolis step. Fitted on days up to a cutoff; after it parameters stay fixed and the filter keeps updating the level. Backtest: forecasts from every day after the cutoff, 1 to H days ahead, against the naive last price, with 50%/90% coverage (from the mixture's PIT) and log score.

- A fit (4 chains × 3000 + 3000 tuning, ~400 days) takes about 10 s; ess_bulk is only 300–700. Metropolis mixes slowly, so keep draws high.
- Destruction stones from 2025-07-09, cutoff 2026-09-01: EUC level 4.0%/day, noise 2.3%, Tuesday −3%, Thursday/Friday +1.8%; NAE level 4.3%, noise 0.7%, Tuesday −3.8%. Out of sample both tie naive at every horizon, and the 90% band covers only ~65% at 14–28 days (the post-overhaul trend).

## Open

- Gaussian noise only (the Kalman filter needs it): heavy tails need latent states sampled or a particle filter; spikes are filtered out instead.
- Pure Metropolis or also NUTS as a check: asked, not answered.
- Serca has no advanced honing; Serca shards are the destiny shard pouches (`Shards` is one material in both tiers).
- The data page shows the daily mean, which mixes hours unevenly for hourly sources.
- Inputs, not yet a model:
  - Population starts 2026-03-31, prices 2025-07-09: no progression data before April 2026, and the June-October gap below 1720 is a straight line.
  - Income lacks Chaos Gate gold below 1720, Sevek Atun before 2026-02-04 and below 1700, cube dates, and bots. Roster-scope income is not yet shared over a roster's characters. The support chest is split half Lava, half Glacier.
  - Gems only from guardians, cube and hourglass (none for chaos, hell, raids, event shops; binding unchecked). Event shop books and hell key tickets are not counted.
  - Fate Embers: one player's period averages, no variance, play counts assumed; 2025-11-19 to 12-31 left out (the player did almost no chaos, the user); 1720+ chests are Harvest x1.5, a guess.
  - The path assumes the Serca vambrace from +1, and does not model T4 characters past +20 at Serca's launch.
