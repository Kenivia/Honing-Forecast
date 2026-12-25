# Income variance

Does modelling weekly income as a constant (the Income page) bias the forecast? It was measured (November 2026) by `arena income` (`crates/arena/src/income.rs`). Inputs, results and the report are in `research/income/income_noise/` (`report.md`).

## Conclusion

- The bias is small and always positive: random players are slightly worse off. Serca 1750, all six pieces from +15 to +19, NAE prices: the peak is about +45k at weeks 15–17. That is 0.12 weeks of income, against a cost that falls 389k a week.
- About 85% of it is averaging: the cost is convex in what the player owns.
- Paradise Hell (3 rare keys a week) causes almost all of it. The rift's 7 runs a week (cv 0.5 each) average out and stay within noise.
- Player spread (sd) reaches about 210k, half a week of income. If the randomness is ever shown, show it as a spread, not as a correction.
- Chance-to-afford differences are within ±3 points, except Serca Fusion: +10 points in weeks 11–15 and −6 points in weeks 19–22, because Hell gives fusion.
- `quick` ranks Hell chests as well as full runs do: 779 of 780 picks within 1 g.

## Correcting it: the plan scored on sampled stocks

`arena income --fixed` keeps the average player's plan each week and scores it, without optimizing again, on every saved player's stock and on that stock mirrored about the average stock. `python -P research/income/income_noise/fixed.py` compares the results with the measured error.

- It tracks the error to within about 3k up to week 12. It then over-corrects, because real players re-plan: by up to +23k at week 19, or +16k with mirrored pairs.
- It reproduces the chance swings: Fusion +9 / −6.5 points against the measured +9.4 / −6.3.
- Plain samples are too noisy: 32 samples give an sd of about 35k. 16 mirrored pairs (32 evaluations) give an sd of 2–11k.
- Untested: sampling stocks cheaply. These tests used the players' re-optimized Hell picks.

## Rerun

1. `pnpm exec vitest run --config research/income/income_noise/vitest.config.ts` writes `base.json` (the payload, the constant income, and the rift bag) from `prices_nae.json` through the site's own builders. It also writes `base_roster.json`, week 0 as a backup for the roster page's "Import from file" (frozen prices under Custom, Auto income with the rift at 7 runs). `roundtrip.test.ts` checks that it imports to the same upgrades.
2. `arena income --players N --weeks 26 --modes both,rift,hell --jobs 14`, or `--audit` to check `quick` picks against full runs. It resumes from the players that have finished all their weeks.
   - One player takes about 5–6 minutes per core.
   - Copy the binary out first if another arena run is building.
3. `python -P research/income/income_noise/analyse.py` writes `runs/tables.md`, `cost.png` and `chance.png`.
