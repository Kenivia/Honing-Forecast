# Random weekly income against the constant average

How wrong is the Income page to treat weekly income as a constant? 1,000 random players (500 for each single source) are each followed for 26 weeks and re-optimized every week. They are compared with an average player who gets the expected income every week.

Tables: `runs/tables.md`. Plots: `runs/cost.png`, `runs/chance.png`.

## Setup

- Serca at 1750, six pieces (no vambrace) from +15 to +19. NAE prices are frozen in `prices_nae.json`. The player starts owning nothing.
- **Cost** is the optimizer's metric: expected tradable gold spent, less leftover value. A positive cost means gold is still needed. The average player's cost falls by 389k a week, from 7.02M in week 1 to −2.70M in week 26.
- **Constant income** is the Income page's Auto income at 1750. Cube, hourglass, Crucible, the event shop, guardians and chaos are excluded from it.
- **Random sources:**
  - Chaos Rift II: 7 non-rested runs a week. Each material is gamma distributed with sd = 0.5 × mean per run.
  - Paradise Hell: 3 rare keys a week, simulated by `crates/hell` without the gamble. Each chest is picked as the Choices page picks it: the run with the option added is optimized with `quick`, starting warm from the base run.
- **The average player:**
  - gets the expected rift bag;
  - for Hell, gets the expected picked bag over 400,000 simulated keys, with chests ranked by `quick` worths for that week's stock.
- **Recorded values** are the better of a warm and a cold full run. The average player and the mean stock use 8 seeds.
- **Error decomposition:**
  - total = mean of the random players' costs − the average player's cost;
  - averaging = mean of the costs − cost of the mean stock;
  - mean income = cost of the mean stock − the average player's cost.

## Results

| | rift only | Hell only | both |
|---|---|---|---|
| peak total error | +2.4k (week 9, inside its ±2.5k CI) | +47k (week 16, ±14k) | +46k (week 16, ±10k) |
| as weeks of income | 0.006 | 0.12 | 0.12 |
| peak averaging error | +2.6k | +41k | +41k |
| typical mean-income error | ±1k | +5 to +10k | +3 to +5k |
| peak player spread (sd) | 29k | 211k | 218k |

- **The rift's randomness does not matter.** Seven runs a week bring the weekly cv down to about 0.19, and that is small against the income from everything else. Its error stays within noise in every week.
- **Hell causes almost all of the error.** The "both" curves are the Hell curves.
- **The error is always positive:** random players are worse off on average. It grows from about 0 in weeks 1–3 to a peak of about +45k in weeks 15–17. That is just after the cost crosses zero, when the players are closest to finishing and owning the right materials matters most. It falls to +2k by week 26.
- **Averaging causes about 85% of the error.** The cost is convex in what the player owns, so a spread of stocks costs more on average than the mean stock. The rest comes from the average player's income: random players' mean stock does slightly worse than the expected bag. Part of that is the mean stock being rounded. Part of it is that an average player's pick reacts to the average stock, not to each player's own stock.
- **The bias is small; the spread is not.** The largest bias is about 0.12 weeks of income, under a day of progress, and 0.7% of the starting cost. Individual players differ much more. In weeks 9–14 the sd is about 210k (about half a week of income), and the 5–95% band is about ±350k.

### Chance to afford

This is the random players' mean chance (bound + roster + tradable) less the average player's chance.

- **Mostly within ±3 points.**
- **Serca Fusion: +8 to +10 points in weeks 11–15, then −5 to −6 points in weeks 19–22.** Hell's fusion rewards make the lucky players afford Fusion weeks earlier. The average player's single curve rises later and more steeply.
- **Lava's Breath: −3 to −5 points in weeks 17–21.**
- With only the rift, every difference is within ±2.6 points, and the largest is at week 8.

## Reliability

- **`quick` ranking:** 779 of the 780 picks audited against full runs were within 1 g. The mean loss was 2 g a pick.
- **Optimizer noise floor:** the optimizer's own noise is about 1–3k (for example, the jump at week 8 appears in every mode). The confidence intervals do not include it.
- **Assumptions:**
  - There is no base chance of a Wealth chest; only the altar's chance is modelled.
  - Which altar effect is which was matched to the community simulation.
  - Guardians are ignored.
  - Shards and silver are unpriced.
  - Skipped content, cube tickets, sands and Fate Embers are left out.
  - Prices are constant.
  - The rift's cv of 0.5 is a guess. Doubling it would roughly quadruple the rift's averaging error, which is still small next to Hell's.

## Conclusion

The constant-income approximation is good enough for the expected cost. Its bias is below 50k, at most about an eighth of a week, and it has a known sign: real players are slightly worse off. The Fusion chance curve is the one place where it visibly misleads, by up to 10 points for a few weeks. A player's luck in Hell moves them by about half a week of income, so the way to show this randomness, if at all, is as a spread around the forecast, not as a correction to it.
