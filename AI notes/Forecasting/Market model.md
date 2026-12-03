# Market model

Forecasting material prices with Bayesian models fitted by Metropolis–Hastings (PyMC), toward a method that is easy to explain and has parameters a user can tune. Started 2026-12-03. Only model 1 (the baseline) exists; the user takes it a step at a time and decides each next step. The data is `Market.md`'s dataset.

## Direction (agreed, not built)

- Layers, fitted weekly: progression (characters per ilvl bracket from lostark.bible, an active-character scale per region) → material demand and supply (the calculator's expected mandatory materials per ilvl step, income per bracket from `frontend/Data/income_community.json`, a sold share) → price (target from log demand/supply with an elasticity, closed at a settling rate, plus patch shocks).
- Framed like the agricultural outlook models (OECD-FAO Aglink-Cosimo, USDA): a baseline plus user-set scenarios (patch dates, progression speed), not a pure day-to-day predictor.
- The cost side uses the calculator heavily, plans made by the `simple` (Maxroll) rule at each period's prices. Inputs and gaps: `Domain knowledge.md`.
- Prototype on the mandatory materials (`MANDATORY` in `forecasting/data.py`), later every honing material on the market page. Python for now; Rust later.

## Code

`forecasting/` (Python package), GUI in `forecasting/gui/` (Streamlit, `pnpm forecast`).

- `data.py`: paths, `MANDATORY`, `daily` (one value a day from the long dataset, gaps NaN), `spikes` (one-day moves that reverse).
- `kalman.py`: numba filter of a local level plus weekday effect; log likelihood and filtered states. Shared by fitting and inspection.
- `runs.py`: runs on disk, `ignored/forecasting/runs/<model>/<id>/` with `config.json`, `meta.json`, `draws.parquet` (one column per parameter, plus chain, draw), `summary.csv` (ArviZ). The id hashes the config, so the same settings are the same run. Any backend can write this layout and the GUI reads it.
- `models/<name>.py`: one module per model (`NAME`, `DEFAULTS`, `fit`, and what its page needs). `gui/<name>_page.py` is its page; `gui/app.py` lists the pages.
- `gui/data_page.py`: any series of the dataset, spikes marked, source coverage.

## Model 1: baseline

log price = level + weekday effect + noise; the level is a random walk. Parameters: `sigma_level` (daily step of the level), `sigma_obs` (noise), `weekday` (zero-sum, 7). Priors half-normal / zero-sum normal, scales in the GUI. Likelihood by the Kalman filter through a black-box PyTensor Op (no gradients, which Metropolis does not need); PyMC gives each variable its own Metropolis step. Fitted on days up to a cutoff; after it parameters stay fixed and the filter keeps updating the level. Backtest: forecasts from every day after the cutoff, 1 to H days ahead, against the naive last price, with 50%/90% coverage (from the mixture's PIT) and log score.

- A fit (4 chains × 3000 + 3000 tuning, ~400 days) takes about 10 s; ess_bulk is only 300–700. Metropolis mixes slowly, so keep draws high.
- Destruction stones EUC from 2025-09-01, cutoff 2026-09-01: level 4.0%/day, noise 2.4%, Tuesday −3%, Thursday/Friday +1.8%. Out of sample it ties naive at every horizon and its 90% band covers only ~65% at 14–28 days (the post-overhaul trend).
- That July 2025 "jump" (26 → 220) was the stones' sale unit changing from 10 to 100 on 2025-07-23, now backfilled (`Market.md`). Before the fix it drove the level to 9.3%/day and noise to 0.6%; fits from 2025-07-09 need redoing.

## Open

- Gaussian noise only: the Kalman filter needs it. Heavy tails (Student-t) need latent states sampled or a particle filter; spikes are left out by the filter rule instead.
- Pure Metropolis or also NUTS as a check: asked, not answered.
- Serca shards: whether Serca uses the destiny shard pouches (asked).
- The data page shows the daily mean; for hourly sources that mixes hours unevenly.
