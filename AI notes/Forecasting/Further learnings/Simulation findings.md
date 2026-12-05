# Simulation findings

What the player simulation (`../Simulation.md`) has shown, as of 2026-12-05: 100k players per region, NAE, totals over the 27-week window per character, the note's start rules (stones a uniform share of pity, gold uniform 0–10 weeks).

## Parked characters, drop-out and arrivals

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

## Without parked characters

The sections below are from runs where every character is an active buyer.

## Holdings change demand a lot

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

## Waves

Identical starting gold makes each step's players commit in the same week. Gold spread 0–10 weeks halves the peak (step 0: 22% of all players in one week, then 12%); a spread of income multipliers removes it (weekly gold spent: coefficient of variation 0.43 against 0.59, largest week 6% of the window against 10%).

## Progression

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
