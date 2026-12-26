# Forecasting findings

What the price data, population data and player simulation have shown. The method and code are in `AI notes/Forecasting/` (`Market.md`, `Market model.md`, `Simulation.md`).

## Prices and population (as of 2026-12-03; daily averages of 14 core materials unless said)

- **Prices are close to a random walk in log.** Smoothing (7-day mean, EWMA) never beat the last price out of sample, though daily returns revert (lag-1 autocorrelation −0.1 to −0.35). Daily sd from about 2% (superior fusion) to 20% (books).
- **Weekly cycle** (rechecked 2026-12-26, 11 core materials without books, 2025-07 to 2026-12): Monday and Tuesday are 2–7% under Thursday to Saturday in every quarter and both regions, Q4 2026 included (about −4%); advanced honing books go the other way in NAE. Buying on the past 12 weeks' cheapest weekday beats the week's mean by 2.8% NAE, 3.2% EUC (±0.6, 90%, 64 weeks), before any fee. In a pooled walk-forward ridge the weekday cuts squared error 1–3 days ahead by about 3% of the last price's (±2); the gain in Q4 2026 was smaller (1–2%). An earlier claim here that it reversed in Q4 2026 was wrong for these materials.
- **A week or more ahead there is little** (same ridge: reversion, weekday, the other region, KR): squared error 2% (NAE) and 6% (EUC) under the last price's at 7 days, nothing reliable at 14; at 28 days 4% in NAE and none in EUC. A material's 7-day move has an sd of about 14%.
- **Market activity did not lead prices in KR** (loachart trade counts, 2023-02 to 2026-12, 112 items): the median 7-day volume change correlates −0.06 with the same week's median price change and −0.03 to 0.06 with the next four weeks'; adding it made 7–28 day forecasts slightly worse. Volume is trades, not players.
- **Materials share little**: the first common factor explains 33% of weekly variance. NAE and EUC daily returns correlate 0.1–0.6, neither leading. Patch windows show no consistent sign (`research/income/PATCH HISTORY.md`, last section).
- **The binding moved stones**: EUC destruction stones went from about 150 to 350 between early February and mid March 2026, after Kurzan / Chaos stones became bound on 2026-02-04.
- **Population**: characters at 1760+ went from about 2% (end of June 2026) to 5% (late October) of those lostark.bible has seen.

## Player simulation (as of 2026-12-05)

NAE unless marked, totals over the 27-week window per starting character. The sections up to "Step-based" are the current model; the rest are from the step-based model before it (characters on path steps, progression measured as the share past each step).

### Size rule and q mix against the analytics' holdings (2026-12-05)

`holdings.compare` (`AI notes/Forecasting/Simulation.md`): the site's analytics past 1730 (231 roster-days of 89 rosters; 53 hones where gold fell) against the window's last 8 weeks. Parking at the defaults (0.2 / 0.9, arrivals 0.5%, no drop-out). A coarse grid (five size rules × q 0.1–0.9 and mixes A, B at 20k players), then a fine one (piece, 1 − q, uniform × mixes around A, 2 seeds; seed noise 0.01–0.05 on `d_gold`). The Fate Ember change of 2026-12-05 (pre-launch gold −0.02%) left it unchanged.

| At 100k players | Gold weeks 10 / 25 / 50 / 75 / 90% | Spent share 10 / 25 / 50 / 75 / 90% | d_gold | d_spent | Commit share 1730+ | NAE gold c | b / c | a / c | 0 / c |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Analytics | 0.11 / 0.63 / 2.07 / 5.8 / 22 | 0.02 / 0.04 / 0.18 / 0.58 / 0.63 | | | 0.26–0.44 (lower bound) | | | | |
| One piece, mix A | 0.00 / 0.54 / 2.58 / 4.7 / 7.6 | 0.02 / 0.06 / 0.18 / 0.47 / 0.98 | 0.30 | 0.10 | 0.52 | 386k | 1.27 | 3.2 | 4.9 |
| 1 − q, mix A | 0.48 / 2.1 / 3.8 / 6.0 / 8.8 | 0.02 / 0.08 / 0.22 / 0.47 / 0.80 | 0.45 | 0.07 | 0.34 | 393k | 1.73 | 2.6 | 4.8 |

- **A trade-off along q**: careless players (low q) hold little gold and spend nearly all of it at each hone; cautious ones (high q) spend the right share but hold too much. Whole steps hold far too much (median 6–13 weeks) at any q.
- **Best: one piece at a time, mostly cautious** (mix A, or 70% 0.95 / 30% 0.5, `d_gold` 0.29–0.30, `d_spent` 0.10). All 0.9 or 0.8: `d_gold` 0.42; uniform 0.5–0.9: 0.62–0.67. 1 − q fits the spent share best (0.05–0.07) but holds 3.6–4.2 weeks at the median (`d_gold` 0.36–0.59); uniform sizes hold 4.3–7.
- **Not reproduced**: the right tail of gold (90% at 22 weeks against 7.6; savers or alts' gold) and hones taking almost everything (the simulation's 90% at 0.98).
- **Caveats**: the analytics are roster gold, after the window (vambrace honing), a small sample of HF users; gold sinks other than honing are not modelled.

### Commitment size (2026-12-05)

Sweep of 360 settings at 20k players (`runs/sweeps/size2.csv`, with the Fate Ember income of 2026-12-05; `size1.csv` before it): five size rules (`AI notes/Forecasting/Simulation.md`) × q mixes A (70% 0.9, 30% 0.5), B (uniform over 0.1, 0.3, 0.5, 0.7, 0.9), C (all 0.5) × active scales 0.2–0.3 / 0.9–1.0, arrivals 0.25–0.75%, drop-out 0 or 2%. Then each rule and mix's best at 100k players, model b matching the upgrades (not the commitments) of model c:

| Size | q mix | Error | Commit share 1730+ | NAE gold c | b / c | a / c | 0 / c | Shards b / c |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Whole step | A / B / C | 0.010–0.011 | 0.07 | 403k–467k | 1.55–1.61 | 1.38–1.43 | 3.8–4.2 | 2.0–2.3 |
| q | A / B / C | 0.010–0.011 | 0.10 / 0.22 / 0.16 | 405k–482k | 1.50–1.55 | 1.81–2.02 | 4.1–4.2 | 2.1–2.6 |
| 1 − q | A / B | 0.010–0.011 | 0.34 / 0.21 | 385k / 495k | 1.76 / 1.54 | 2.49 / 1.92 | 4.7 / 3.9 | 3.4 / 2.4 |
| Uniform | A / B / C | 0.010 | 0.21–0.24 | 420k–503k | 1.56–1.69 | 1.88–2.04 | 3.9–4.4 | 2.5–2.8 |
| One piece | A / B / C | 0.010 | 0.53–0.64 | 393k–477k | 1.11–1.28 | 2.8–3.2 | 4.2–4.8 | 2.0–2.2 |

- **Progression cannot choose the size rule or the q mix**: every rule fits to 0.010–0.011 (seed noise ±0.001), with the same parking (scales 0.2–0.3 / 0.9–1.0, arrivals 0.5%).
- **The weekly commit share can**: among active characters past 1730, the share of weeks with a commitment is 0.07 with whole steps, 0.10–0.22 with q, 0.21–0.24 uniform, 0.22–0.34 with 1 − q, 0.53–0.63 with one piece. The site's analytics give 0.26 (all tracked characters past 1730, active or not) to 0.44 (those that hone at all), a lower bound (`AI notes/Forecasting/HF analytics.md`): whole steps, and q with mix A, are too rare.
- **The q mix moves the demand level more than the size rule**: mix A (mostly cautious) 385k–420k of gold per starting character, B and C 450k–503k.
- **The Fate Ember update** (window gold income +2–5%, the week before the launch −6% at 1730, materials unchanged) raised gold spent 3–5% and left the fits, commit shares and ratios within 0.05 (shards b / c 0.05–0.3 lower).
- **Who commits still matters, less with small commitments**: b / c 1.1–1.3 one piece at a time, 1.5–1.8 otherwise; shards 2.0–3.4. The expected use with nothing owned (model 0) is 4–5× c in every case. Model a (a snapshot of the mean stock) is 1.4× c with whole steps and 2–3× with smaller ones, since income keeps arriving while a step is done piece by piece.
- Model b must match c's upgrades, not its number of commitments: replaying the number (mostly small ones with mixed sizes) read b / c 3.1–3.5 for uniform sizes.

### Gear-level characters (2026-12-05)

Sweep of 384 settings at 20k players (`runs/sweeps/gear1.csv`): active scale below 1730 0.1–0.3 and from 1730 0.5–1, arrivals from 1680 0.25–0.75% a week, drop-out 0 or 2%, both commitment sizes, income 1 or uniform 0.5–1; age start; q 70% 0.9 / 30% 0.5. Error: RMS of the share of 1640+ characters at or above each 10-ilvl bin from 1650 to 1790 against lostark.bible over every week (not comparable with the step-based errors below).

- **Both commitment sizes fit equally**: best 0.010 with one level on one piece, 0.011 with the rest of a step (within seed noise). Progression cannot tell them apart.
- **The parameters are tighter than with steps**: active scale below 1730 0.2–0.3, from 1730 0.9–1.0 (at the grid's edge: every character lostark.bible counts as active there hones), arrivals 0.5% a week, drop-out 0–2%, income 1 for everyone fits best.
- **The demand level is pinned better**: gold spent by model c per starting character 340k–420k across the good fits of both sizes (was 236k–388k with steps and the linear parked share). At 100k players, 2 seeds (within 1% of each other):

| Commitment | Error | NAE gold c | NAE b / c | NAE a / c | NAE 0 / c | Shards b / c | EUC b / c |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Rest of the step (scales 0.2 / 1.0, arrivals 0.5%, no drop-out) | 0.011 | 391k | 1.70–1.73 | 1.31 | 4.3 | 2.5 | 1.58–1.61 |
| One level on one piece (0.3 / 1.0, 0.5%, drop-out 2%) | 0.010 | 376k | 1.29 | 0.52 | 5.0 | 2.4 | 1.23 |

- **Who commits matters less with small commitments**: b / c falls from 1.7 to 1.3. Model a is not comparable with piece commitments (`AI notes/Forecasting/Simulation.md`, "Models").
- **Remaining misses**: the share at 1730+ is 1–3 points low through May to July in both; with steps 1700+ and 1710+ fall 2–3 points behind by September, with pieces they run 2 points ahead in June. The start already sits 1 point low at 1700–1740 (03-31 page against the launch week's interpolation).

### Step-based, before the gear rework

#### Parked characters, drop-out and arrivals (grid1, grid2; grid5 below)

Grids of 1440 and 640 settings at 20k players (`runs/sweeps/grid1.csv`, `grid2.csv`): parked at the start at 1640 (0–0.99) and at 1730+ (0–0.8), drop-out 0–6% a week, arrivals 0–1% a week, income multiplier 1, uniform 0.5–1 or uniform 0.1–1; q 70% 0.9 / 30% 0.5. Error: RMS of the share past steps 0–7 against lostark.bible over every week.

- **Parked characters close the gap**: the best error is 0.029 with none parked at the start (drop-out and arrivals alone) and 0.014 with them. **The parked share at 1640 is best at 0.9–0.99**: the best error at 0.8 is 0.015, at 0.7 0.018, at 0.5 0.022, as the low steps run ahead. It mostly sets steps 0–2; the parked share at 1730 sets steps 3–5 (best 0.2–0.6, worse above as step 6 falls behind); drop-out and arrivals both slow every step a little.
- **The rest trade off**: settings with drop-out 0–6%, arrivals 0–1% and parked at 1730 0.2–0.6 fit within seed noise of each other. Income 1 fits a little better than spread incomes (0.014 against 0.016–0.017).
- **What stays the same across good fits** (100k players, 7 settings, mean of 2 seeds):

| | Income 1 (5 settings) | Uniform 0.5–1 | Uniform 0.1–1 |
| --- | --- | --- | --- |
| Error | 0.014–0.015 | 0.016 | 0.017 |
| a / c gold, NAE (EUC) | 1.37–1.39 (1.32–1.33) | 1.44 (1.39) | 1.65 (1.56) |
| b / c gold, NAE | 1.89–2.07 | 2.10 | 2.45 |
| Shards a / c, NAE | 1.91–2.06 | 2.09 | 2.65 |
| Serca fusion a / c, NAE | 1.28–1.33 | 1.33 | 1.43 |

- **What does not**: gold spent by model c per starting character 236k–388k (1.6×), commits 0.47–1.0 per starting character, and the share of characters still active at the end 9–30% (40% with uniform 0.1–1). Progression alone does not fix how much is bought.
- **The remaining miss**: at the best setting (0.93 / 0.4, drop-out 2%, arrivals 0.5%) every other step is within 2.3 points at every week, but the share past 1750 is 2.1–2.7 points low from May on: characters at 1730 at Serca's launch moved on faster than a parked share rising with item level allows.

#### lostark.bible's active share and the age start (grid3, grid4, grid5)

- **The active share at face value fits badly** (0.075): steps 3–5 run 12–17 points ahead. Scaled by one factor (grid3, age start; grid4, uniform start; 960 and 480 settings) the best is 0.023 under either start rule, worse than the linear stand-in, for two reasons: nobody below 1680 moves while lostark.bible's share past 1660–1680 rises (new characters appear at 1680+, `AI notes/Forecasting/Simulation.md`), and too few at 1730 are active.
- **Arrivals spread from 1680 and a separate scale from 1730 fix both** (grid5, 1412 of 1800 settings; the rest, scale 0.4 below 1730, were already the worst): best 0.009 at scales 0.2 / 0.9, arrivals 0.5% a week, no drop-out; extra gold from 1730 (`top_gold`) did not help.

#### Without parked characters

The sections below are from runs where every character is an active buyer.

#### Holdings change demand a lot

Gold spent on purchases against model c (every model uses c's commit counts), by income multiplier and q mix:

| q | income multiplier | c (gold) | b / c | a / c | 0 / c | shards a / c |
| --- | --- | --- | --- | --- | --- | --- |
| all 0.5 | 1 | 1.44M | 1.84 | 1.35 | 5.4 | 2.0 |
| all 0.5 | 0.5 | 0.49M | 1.80 | 1.40 | 5.6 | 2.1 |
| all 0.5 | uniform 0.1–1 | 0.64M | 2.36 | 1.61 | 5.5 | 2.6 |
| all 0.9 | 1 | 1.05M | 2.01 | 1.42 | 6.5 | 2.4 |
| all 0.9 | 0.3 | 0.15M | 2.52 | 1.93 | 9.1 | 4.2 |
| all 0.9 | uniform 0.1–1 | 0.46M | 2.70 | 1.75 | 6.7 | 3.4 |
| 70% 0.9, 30% 0.5 | 1 | 1.16M | 1.94 | 1.39 | 6.1 | 2.2 |
| 70% 0.9, 30% 0.5 | uniform 0.1–1 | 0.52M | 2.56 | 1.70 | 6.3 | 3.0 |

- **A representative player (a) overstates purchases by 35–95%** in every setting: 35–45% at full income, 60–75% when income varies between players, up to 95% when everyone's income is 0.3.
- **Who commits is the larger effect**: committers picked regardless of stock (b) spend 1.8–2.7× as much as c; the convexity alone (b against a) adds 25–55%.
- Shards show the largest gaps (a/c 2.0–4.2); fusion the smallest, as nobody starts with any.
- Model 0 (expected use, nothing owned) is 5–9× c's purchases.
- Under the first start rules (stones at their mean, the same 5 weeks of gold for everyone) the gaps were nearly the same (a/c 1.35–1.41 at multiplier 1): the result does not hinge on the start.

#### Waves

Identical starting gold makes each step's players commit in the same week. Gold spread 0–10 weeks halves the peak (step 0: 22% of all players in one week, then 12%); a spread of income multipliers removes it (weekly gold spent: coefficient of variation 0.43 against 0.59, largest week 6% of the window against 10%).

#### Progression

Share past each step's item level on 2026-10-14, q mix 70% 0.9 / 30% 0.5, against lostark.bible:

| Step | uniform 0.1–1 | 0.3 | 0.5 | 0.7 | 1 | lostark.bible |
| --- | --- | --- | --- | --- | --- | --- |
| Adv 1–20 (1660) | 0.96 | 1.00 | 1.00 | 1.00 | 1.00 | 0.77 |
| +11 to +14 (1680) | 0.89 | 0.75 | 1.00 | 1.00 | 1.00 | 0.62 |
| +15 to +18 (1710) | 0.56 | 0.43 | 0.48 | 0.69 | 0.96 | 0.34 |
| +19, +20 (1730) | 0.26 | 0.15 | 0.20 | 0.29 | 0.50 | 0.19 |
| Serca +12 to +15 (1750) | 0.12 | 0.05 | 0.10 | 0.15 | 0.26 | 0.11 |
| Serca +16 to +19 (1770) | 0.02 | 0.00 | 0.00 | 0.01 | 0.10 | 0.05 |

- Mean error over steps and weeks: multiplier 1 +0.17, 0.7 +0.10, 0.5 +0.05, 0.3 −0.01, uniform 0.1–1 +0.06. q barely matters.
- No multiplier fits every step: low steps run ahead even where high steps fall behind (0.3), which points to parked characters at low item levels in lostark.bible's counts rather than slow income.
