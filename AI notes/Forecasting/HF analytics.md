# HF analytics

What the site's own analytics uploads offer for forecasting income and progression (as of the 2026-11-05 pull: 2026-10-22 to 11-05, 62 rosters, 447 characters, 431 snapshots). How they are collected, pulled and loaded is in `Frontend/External services.md`, "Analytics uploads"; the scripts are `scripts/analytics/` (`pnpm analytics`).

- **Own exports are what count**: a character's bound budget is only rescanned on its own export (`by`). 101 characters have one, about 20 have them a day or more apart, 6 a week. Material time series are thin.
- **Upgrades come from the gear lookups, not the grids**: users don't keep the snapshot grids current (big spends with no grid change). The lostark.bible lookups are richer (136 Serca characters looked up a day or more apart) and give when a piece was honed, to the hour of the loadout's update.
- **Honing goes into the vambrace**: over those 136, the vambrace gained 355 levels, all armour 170, weapons 21. Vambrace levels pile at +10 and +15.
- **Spending outweighs income over days**: almost every long-tracked character honed in its window; a vambrace +10 to +15 cost roughly 10-35k Serca Red, 20-100k Serca Blue, 400-2,000 leaps, 1-2M shards. Clean (no honing) windows are rare: one so far, a week over a reset.
- **Holdings grow with gear level** (Spearman about 0.5) for Red, Blue, Leaps, Shards and both juices; Fusion and Gold do not. Special leaps get spent down to a few dozen. Bound books and scrolls are rare (under 7% of Serca characters); Serca books show up tradable only. Gold sits in the roster's tradable band, Silver is roster-wide.
- **Raid logs reach back to 2025-01**: lostark.bible lists each character's last 25 logs, so one upload gives a per-character history of weekly clears and gear score. Biased to characters that raid and log.
- **The sample is HF users**: players who plan their honing, not the population (`Market.md`, "Sources").

## Holdings and honing against the income model (2026-12-05 pull: 140 rosters, 2026-10-22 to 12-05)

Each roster's latest "After export", characters' item levels from the gear lookups, income from `income.table` (week 2026-11-04; roster scope once, at the main's item level). Used for the player simulation's start (`Simulation.md`).

- **Tradable gold is low**: in weeks of the roster's tradable gold income, 10% 0.15, quartiles 0.7 / 3.3 / 12, 90% 26 (87 rosters). 32 more have no Gold row at all (not read, not zero): leave them out.
- **Bound stones pile up**: a main's bound stones of its tier in weeks of its own bound income, median 9–10, quartiles about 3 / 23, 90% 35–45; alts at 1680–1730 4–10 weeks of T4 stones. Bound gold is near 0 (spent on taps first).
- **Low alts rarely hone**: of 53 characters at 1640–1729 tracked 14+ days (median 23–33), 75–80% never honed; at 1730+ 14–29% never did. Honing comes in small pieces: 0.2–0.5 honing days a week on characters past 1730, days between them median 10 (quartiles 3 / 18). In whole weeks (Wednesday reset) between a character's first and last lookup, characters past 1730 honed in 26% of their weeks (197 characters, 535 weeks; 102 never did), 44% for those that honed at all; a lower bound, as a lookup can merge several weeks of honing, and after the vambrace (small, frequent upgrades). The player simulation's comparable figure is its share of active character-weeks with a commitment (`Simulation.md`).
- **A hone takes a small share of gold**: lookups' honing with an own export of the roster within 72 h on each side, characters past 1730: 140 pairs; 19 with unchanged gold (likely not read), 40% where gold rose (income or sales between). Among the 53 where gold fell, the share spent: 10% 0.02, quartiles 0.04 / 0.18 / 0.58, 90% 0.63. Gold weeks past 1730 (231 roster-days, 89 rosters, one weight per roster): 0.11 / 0.63 / 2.07 / 5.8 / 22. Both in `forecasting/holdings.py`.

## Income and spending against the models (2026-12-21 pull: 183 rosters, 2026-10-22 to 12-21)

The analytics page's Income and Spending tabs (`Frontend/External services.md`, "Analysing"); gold values at NAE prices of 2026-12-02; income model `income.table`, honing costs the `simple` rule's means.

- **Bound income runs above the model**: 89 covered windows with no honing (54 at 1770+). Seen over model, medians at 1750+: Red 1.7-2.1, Blue 2.1-2.2, Leaps 1.6-1.8, Shards 1.2, Fusion 0.55, all bound materials 1.7. Bound gold sits near 0 past 1730 (spent as it comes). Unexplained: extra content, events, or the model short on bound sources.
- **Tradable stock says little**: roster windows scatter widely around the model (sales and buys); tradable materials barely move at 1770+.
- **Holdings in weeks of model income** (latest own export, medians): 1770+ about 16 Red / Blue, 14 Leaps, 21 Shards, 11 all bound; 1700-1769 5-10.
- **HF users spend about 2-3x their bound income**: cost of honing seen per character-week at 1770+ 1.4M (75% of characters honed between first and last lookup, median 2.5 weeks), 1750-1769 0.9M, 1730-1749 0.3M. Lobby players at 1770+ 0.98M (48% honed over about 1.2 weeks; `scripts/lobby_stats`, Gear tab), the same order.
- **Bound holdings show about a third of the cost**: (model income - change) / expected cost, median 0.35 at 1770+, 0.6 at 1750-1769; the rest comes from roster / tradable stock and buying, or the `simple` means run high. Vambrace +20 to +25 (about 9.3M each) between lookups on 2026-12-03 to 12-05 on 10+ characters dominates the largest windows; holdings rose in some of those windows, so it may have come with free materials: unchecked.
