# Market model

Forecasting material prices with Bayesian models fitted by Metropolis–Hastings (PyMC), toward a method that is easy to explain and has parameters a user can tune. Only model 1 (the baseline) exists; the user takes it a step at a time and decides each next step. The data is `Market.md`'s dataset.

## Direction (agreed, not built)

- Layers, fitted weekly: progression (characters per ilvl bracket from lostark.bible, an active-character scale per region) → material demand and supply (the calculator's expected mandatory materials per ilvl step, income per bracket from `frontend/Data/income_community.json`, a sold share) → price (target from log demand/supply with an elasticity, closed at a settling rate, plus patch shocks).
- Framed like the agricultural outlook models (OECD-FAO Aglink-Cosimo, USDA): a baseline plus user-set scenarios (patch dates, progression speed), not a pure day-to-day predictor.
- The cost side uses the calculator heavily, plans made by the `simple` (Maxroll) rule at each period's prices. Inputs and gaps: `Domain knowledge.md`.
- Prototype on the mandatory materials (`MANDATORY` in `research/forecasting/data.py`) modelled together, later every honing material on the market page. Python for now; Rust later (the cost export is Rust already).
- Regions (the user, 2026-12-03): demand is the same in NAE and EUC (same progression and scale); supply differs (bots, far more on NA).
- Plans are recomputed weekly at that week's prices.
- Demand must come from purchases, not use: the player simulation (`Simulation.md`) shows that what players own, and who commits, change purchases severalfold.

## Code

`research/forecasting/` (Python package `forecasting`), GUI in `gui/` (Streamlit, `pnpm forecast`).

- `data.py`: paths, `MANDATORY`, `daily` (one value a day from the long dataset, gaps NaN), `spikes` (one-day moves that reverse).
- `kalman.py`: numba filter of a local level plus weekday effect; log likelihood and filtered states. Shared by fitting and inspection.
- `runs.py`: runs on disk, `research/forecasting/runs/<model>/<id>/` with `config.json`, `meta.json`, `draws.parquet` (one column per parameter, plus chain, draw), `summary.csv` (ArviZ). The id hashes the config, so the same settings are the same run. Any backend can write this layout and the GUI reads it.
- `models/<name>.py`: one module per model (`NAME`, `DEFAULTS`, `fit`, and what its page needs). `gui/<name>_page.py` is its page; `gui/app.py` lists the pages.
- `gui/data_page.py`: any series of the dataset, spikes marked, source coverage.
- `timeline.py`: what changed when: the honing path per era (`path(date)`: T4 to +25 before Serca, the user's Serca order after, the vambrace from 2026-10-21) and the cost rules (`scale`: advanced 1–20 cut on 2025-12-17 against the JSON's April 2025 state, T4 +1 to +18 gold +25% before 2026-02-04, grace orbs doubled from 2026-09-16).
- `costs.py`: weekly unit prices per region (loa-buddy daily averages, bundle sizes from the site's mapping), then `plan_costs` per week and region over every upgrade of the path, then expected materials per step (`research/forecasting/inputs/upgrade_use.parquet`, `step_costs.parquet`; `python -m forecasting.costs`, ~20 s).
- `crates/arena/src/bin/plan_costs.rs` (`cargo build --release -p hf-arena --bin plan_costs`): stdin tier, unit prices and upgrades; stdout the expected use of every label per upgrade, nothing owned, normal plans by the `simple` rule (`optimizer/lab/simple.rs`), advanced full on grace (juice and scroll on every grace tap). A label with no price is never bought (Serca books, which only our scanner lists; silver is priced 0).
- `population.py`: lostark.bible shares at or above each bin by week (linear in time, log-linear across item levels), and the share completing each path step a week (`crossings`).
- `income.py`: one character's weekly income by item level and date, per label, band (`character` / `roster` / `tradable`, gold kept apart by kind; materials of unknown binding count as character-bound) and scope (`roster` marks once-per-roster sources, field boss and event shops, shown in full and left for later processing), from today's community and client amounts rolled back by the content dates and the patch notes; unknowns are `PARAMS` (chaos days a week, turned into runs by `rested`: x days count x + min(x, (7 − x)/2) runs, a skipped day adding half a rest bonus that doubles a run; drives every chaos reward, embers and hourglass sand; pre-binding share 0.5 (checked against Nsbhyfr's sheets), ember high-bracket scale, gate runs and breath, cube runs, raids, guardian runs, field boss kills). Adds Guardian Raid stones before 2026-02-04 (tradable), Sevek Atun and Chaos Gate character-bound gold from then. Fate Embers (`EMBER_PERIODS`) from one player's Discord log (`discord_drops.csv`): embers a run, gold an ember and the L / M / S chest mix in three periods split at 2025-07-23 (more embers) and 2026-04-15 (rift embers), the first from 2025's drops to 07-23 and used for all earlier dates; play per period as the user assumed it (2025 12 characters 5 days, 2026 6 characters 6 days); gold tradable, materials character-bound until 2026-02-04 and tradable after. Gems (`Gems`, lv 1 equivalents, a lvl-n gem = 3^(n-1)) from the community rows' gem text for guardians, cube (gcalc's count, not the wiki's 2×) and hourglass, character-bound (binding unchecked).
- `event_shops.csv`: event shop rows with honing materials (TjallingOtter's sheets, 2024-10 to 2027-01; Expert shop for Mokoko Bootcamp): `qty` purchases a week (`weekly`) or an event (`once`), `pack` the ×N. `income.py` spreads them evenly over the event, roster-bound and once per roster, contents from the client's box tables (`SHOP_BAG`; a chest offering T4 or Serca gives the Serca pick at 1730+ after Serca; cube tickets as cube runs; books, karma items and hell key tickets recorded, not used).
- `hell.py` + `crates/arena/src/bin/hell_picks.rs`: hell income, see `Paradise Hell.md`. No prices: income is the same in every region.
- `raid_gold_changes.csv`: raid totals before and after each gold change since 2025-07 and the tradable share before; `gate_gold` walks today's gold back through them.
- `gui/inputs_page.py`: the three inputs (progression, step costs by region and material, income by material, all sources stacked).
- `sim_inputs.py`, `models/simulation.py`, `gui/simulation_page.py`: the player simulation, see `Simulation.md`.
- `gui/income_page.py`: one income source at a time from the first market price, each material in a fixed colour (`COLORS`): character-bound shaded, roster-bound dotted and tradable solid stacked on it; log scale by default; the source pick survives item level changes. The income parameters sidebar is `common.income_params`.

## Model 1: baseline

log price = level + weekday effect + noise; the level is a random walk. Parameters: `sigma_level` (daily step of the level), `sigma_obs` (noise), `weekday` (zero-sum, 7). Priors half-normal / zero-sum normal, scales in the GUI. Likelihood by the Kalman filter through a black-box PyTensor Op (no gradients, which Metropolis does not need); PyMC gives each variable its own Metropolis step. Fitted on days up to a cutoff; after it parameters stay fixed and the filter keeps updating the level. Backtest: forecasts from every day after the cutoff, 1 to H days ahead, against the naive last price, with 50%/90% coverage (from the mixture's PIT) and log score.

- A fit (4 chains × 3000 + 3000 tuning, ~400 days) takes about 10 s; ess_bulk is only 300–700. Metropolis mixes slowly, so keep draws high.
- Destruction stones from 2025-07-09, cutoff 2026-09-01: EUC level 4.0%/day, noise 2.3%, Tuesday −3%, Thursday/Friday +1.8%; NAE level 4.3%, noise 0.7%, Tuesday −3.8%. Out of sample both tie naive at every horizon, and the 90% band covers only ~65% at 14–28 days (the post-overhaul trend).

## Open

- Gaussian noise only: the Kalman filter needs it. Heavy tails (Student-t) need latent states sampled or a particle filter; spikes are left out by the filter rule instead.
- Pure Metropolis or also NUTS as a check: asked, not answered.
- Serca shards are the destiny shard pouches (`Shards` is one material in both tiers, `MATERIAL_TABLE`); Serca has no advanced honing (the user).
- The data page shows the daily mean; for hourly sources that mixes hours unevenly.
- Inputs, not yet a model:
  - Population starts 2026-03-31 (lostark.bible pages); prices start 2025-07-09. Before April 2026 there is no progression data, and in the June–October gap steps below 1720 are a straight line.
  - Income lacks Chaos Gate gold below 1720, Sevek Atun before 2026-02-04 and below 1700, cube dates, and the bots. Roster-scope income is not yet shared over a roster's characters. The support chest is split half Lava, half Glacier.
  - Gems only from guardians, cube and hourglass: none recorded for chaos, hell, raids or event shops, and their binding is unchecked. Event shop books and hell key tickets are not counted.
  - Fate Embers: one player's period averages, no variance; play counts assumed; 2025-11-19 to 12-31 is left out of the middle period (the player did almost no chaos in the six weeks after the Kazeros final act, the user; the log agrees); 1720+ chests are Harvest x1.5, a guess.
  - The path assumes the Serca vambrace from +1, and that T4 characters past +20 at Serca's launch are not modelled.
