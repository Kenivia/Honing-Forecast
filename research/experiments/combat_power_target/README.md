# Combat power target at the least gold

## Status

- **Archived 2026-12-23, not maintained.** The same question under Part 2 is `../../combat-power-gate/README.md`; start there. The user's decisions below still hold.
- **Figures are Part 1's,** on several sets with out-of-date CP stats; not re-run.
- **Carries over:** gems first (proved, see the limits), sure upgrades as a choice of set, tuned prices for owned stock, cutting against the real cost of what is left, replanning and looking ahead.
- **Check before reuse:** the proofs cover neither owned stock nor luck in the gain without end (Part 2's infusion and bought gems). "The site's optimizer writes the juice" and the percentages saved are of Part 1's honing.

The question (user, 2026-12-22): how to reach a combat power (CP) of X for the least gold on average. It turns round the budget question of `../combat_power_hard_budget/README.md`. It is the first of the three problems of `../combat power/README.md` (The problems the site will solve). Stated and proved in `../../theory/` (`problem.tex` section 6; `Target.lean`, `Stages.lean`, `UnsureFirst.lean`).

## Decisions (user, 2026-12-22)

- **It is for a main character that wants X now.** It stands beside "most CP within a budget" and does not replace it. It does not fit an alt, which neither needs X now nor should force it on an unlucky run: it can wait for more materials.
- **CP past X is ignored,** for simplicity; may be revisited.
- **Skill gem prices are the market's in the character's region,** less what the old gem sells for. `../combat power/cp_model/results/dps.json` and `support.json` have them so; the 3M level 10 gems of `flat3` are not used any more.
- **Targets that can't be reached for sure are not a concern for now.** For production, an estimated chance of reaching X, shown up front, is enough.

## What is known

- **Honing and purchases are a choice of set** (proved, for nothing owned): the cheapest set of upgrades that reaches X, by mean cost, whatever order they are done in. No bail-outs, no planning again, and CP need not be a sum.
- **Gems come first** (proved, for nothing owned, and if honing and purchases can always finish the job): cut gems, then buy the cheapest set for what is missing. So only the gem cutting is left to solve, with a known worth of every end: what the cheapest set for the rest costs.
- **No G is needed.** That worth goes up in steps, so one price only approximates it.
- **Owned stock decides which set is cheapest.** It makes prices change with use, so neither result is exact with it, and choosing at market prices goes badly wrong (Owned stock, below).

## Checks

On the 60 DPS and 30 supports of `../combat power/cp_model/results`. `check/target.rs` is an example to put in a copy of `research/experiments/combat_power_crate` with `Fixed`'s `plans`, `gain`, `ladders` and `rows` (and their types) made public; `target.exe frontier <set>.json > fr_<set>.jsonl` and `target.exe pairs <set>.json > pairs_<set>.jsonl` for `dps` and `support` (a few minutes in all), then `python check/an.py <repo>` in the same folder.

- **A failed tap never raised the mean gold left** in any of the 410 upgrades, at market prices, with any juice.
- **Exact optimum against the cheapest set,** two upgrades (504 cases each way, of which 186 were small enough to solve):

  | Owned | Saved by adapting, all cases together | In the top tenth of cases | Most |
  | --- | --- | --- | --- |
  | Nothing | 0 | 0 | 0 |
  | The scenario's stock | 0.4% | over 3% | 14k gold (31% in another, cheap case) |

- **What a hard target costs over one met on average,** without gems (the lumps; no policy avoids them), and what gems save (cut first at the best of ten prices, 8 plays, then the cheapest set):

  | Target, %CP (accounts that can reach it for sure) | Mean gold | Over the average target | With gems |
  | --- | --- | --- | --- |
  | 1 (86) | 0.74M | 29% | 12% less |
  | 2 (80) | 1.37M | 16% | 10% |
  | 4 (76) | 2.39M | 7% | 6% |
  | 8 (71) | 4.95M | 4% | 5% |
  | 16 (60) | 12.4M | 3% | 4% |

- **The bound from prices is no use for judging gems:** it includes the lumps, so it is loose (48% at 1 %CP, 6.5% at 16). The gem test below compares with the exact optimum instead.

## Gem test

How much is lost by cutting gems with a simple rule, against the exact optimum. All 60 DPS and 30 supports finished. Percentages are of the gold the best cutting saves over buying no gems.

**Up to 12 gems, as if they didn't compete for the grid** (each account's rarest first, all of its gems; targets within 0.25 %CP averaged):

| Target, %CP (accounts) | Gold without gems | Saved by the best | Real cost, later gems valued by a price | Real cost, later gems ignored | One price, the best in hindsight | Price picked again for each gem, by result | Price from the average cost near the target |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0.5 (90) | 499k | 53k | 0.1% | 6% | 8% | 6% | 13% |
| 1 (84) | 731k | 66k | 0.0% | 6% | 7% | 5% | 13% |
| 2 (80) | 1373k | 113k | 0.0% | 6% | 5% | 4% | 8% |
| 4 (74) | 2290k | 126k | 0.0% | 6% | 4% | 3% | 7% |

**The two rarest gems of one side, really packed** (327 cells, targets 0.5, 1, 2 and 4 together):

| Real cost, second gem valued as if the first had not touched the grid | Real cost, second gem ignored | Price from the average cost |
| --- | --- | --- |
| 2.1% | 2.7% | 12% |

- **Cut each gem against the real cost of what is left,** with the gems after it valued by the best of ten prices. It is as good as exact: at most 2k gold lost in any account.
- **A price is a fair fallback.** One price loses 4-5k gold a run, 0.2-0.8% of the whole cost, but that one is picked in hindsight. The price that can be read off the costs loses 7-9k.
- **Looking past the current gem matters more with more gems:** ignoring the rest loses nothing for one gem, 3% for four and 6% for all, and up to 107k in the worst account.
- **Competition for the grid is nearly free to ignore, but not always.** 14 of the 327 cells lose over 2k, the largest from two accounts (`dps 22`, `dps 37`; up to 56k). Unknown beyond two gems.

Simplified: gem gains and purchases are added up; a set of honing goals costs its mean, with the owned stock as in the scenario; gem gold counts as ordinary gold; the order is fixed, rarest first; no pausing a gem.

To redo: `research/experiments/combat_power_crate/examples/gem_target.rs` (about 5 accounts to a job on a 48-core node, 10-26 minutes each), then `python summary_gems.py results/gems/chain-*.jsonl -- results/gems/pair-*.jsonl`.

## Owned stock

Which upgrades to do when materials are owned, for whole accounts: every piece to +25 and the skill gems on offer, no astrogems. Owned stock decides the answer (user, 2026-12-22: a case with nothing owned is not realistic, and results should lean on the worst cases).

**The method** (`research/experiments/combat_power_crate/src/target.rs`):

- **At fixed material prices the cheapest set is found exactly.** Upgrades then cost a sum, and armour only adds up main stat and HP, so few armour sets need to be kept.
- **The same search bounds the real cost.** Count each material at any price up to the market's: the stock can't save more than a known amount beyond that. So "cheapest set at those prices, less that amount" is under what any player can do, replanning after every tap included.
- **Tuned prices:** move the prices to raise that bound (up when the set uses more than is owned, down when less), score every set met at its real mean cost, keep the best. The best plan then also gets levels swapped and juice changed one upgrade at a time.
- **Real mean cost:** each material's use is followed as a distribution up to what is owned.

**Test:** 90 accounts, targets 0.5-16 %CP, 6,721 cases. Two whole real stocks an account (saved states of about its honing level, not its own; one of them the richest) and ten made-up ones, all bound: half, just what the market's set needs, double, none for the weapon, none for armour, one material missing, and four with each material 0.1-10 times the need.

Loss over the best plan found: of all gold together / 90th percentile of cases / most gold.

| How the plan is chosen | Real stocks | All cases |
| --- | --- | --- |
| At market prices, stock ignored | 11-19% / 140-300% / 6.5M | 20% / 218% / 8.1M |
| The same set, only its juice for the stock | 10-18% / 136-299% / 6.4M | 18% / 215% / 8.1M |
| Prices set again from what the last plan uses, up to 6 times | 5-7% / 26% / 6.5M | 8% / 30% / 8.1M |
| Market's plan, then levels swapped | 3% / 19-25% / 2.1M | 4% / 21% / 7.9M |
| Tuned prices, no swaps | 0.5% / 3-6% / 1.6M | 0.6% / 4% / 1.6M |

- **Ignoring the stock when choosing the set is badly wrong,** not a small error: over 10% and 20k too dear in 62% of the cases with real stock. Typically it buys skill gems while owned materials would have made honing nearly free. The right juice doesn't help; the set is wrong.
- **Setting prices again from the last plan can go round in circles** and end anywhere. One round only is worse than ignoring the stock (48%).
- **Tuned prices are nearly enough, swaps finish the job.** Alone each has bad cases (1.6M and 7.9M); they fail on different ones.
- **The best plan is at most 5.6% over what any player could reach,** all cases together; 4% with real stocks, 12-15% when the stock is just enough or double. Part of that is what replanning can gain, part is the bound being loose.
- **Small targets are the most sensitive** (60% lost at 0.5 %CP, 11% at 16), as the stock covers more of them.

**Checks** (`target_sets check`, on the scenarios' own few upgrades and stock):

- The search finds the same set as trying every one, always.
- **Tuned prices choose the set, the site's optimizer should write its juice.** On the best plan's set (340 plans: 30 accounts, 4 stocks, targets 1, 4 and 8 %CP) its juice is 0.4% cheaper pooled, 21% at most, and never over 1k dearer. The gap is largest for small targets (1.6% at 1 %CP, 0.2% at 8). So the losses above are slightly understated.
- Two upgrades against the exact optimum (27 cases): the bound is never over it and 4% under; the best plan costs 2.8% more, 14% at worst. That is what a fixed plan gives up to replanning at every tap.

**Limits:** gold owned counts at face value; the stock is borrowed or made up; the tests above are of the plan at the start, never replanned (Replanning, below).

To redo: `python stocks.py`, then `cargo run --release -p hf-combat-power --example target_sets run <dps or support>.json results/stocks.json <threads> 0 1 > results/sets-<role>.jsonl` (about 10 minutes for both on 14 threads), then `python summary_sets.py results/sets-*.jsonl`.

## Gems with owned stock

What gem cutting loses by ignoring the stock. Cutting only spends gold, so the stock enters only through a curve: the gold still to pay for each remaining target, by the best sets of Owned stock. 30 accounts (every third), a whole real stock and three made-up ones each, the 4 rarest gems as if they didn't compete for the grid, targets 0.5-4 %CP: 468 cases, compared with the best cutting on the same curve.

Percentages are of the gold the best cutting saves over buying no gems. "Worse than no gems" is the share of cases.

| Stock | Gold without gems | Saved by the best | Stock counted | Stock ignored | One price, read off the costs |
| --- | --- | --- | --- | --- | --- |
| Real | 1278k | 49k | 0% | 16% (worse than no gems: 21%) | 12% (16%) |
| Lopsided (each material 0.1-10 times the need) | 758k | 23k | 0% | 44% (39%) | 15% (15%) |
| Just enough | 622k | 19k | 0% | 48% (50%) | 15% (17%) |
| Double | 448k | 7k | 0% | 122% (72%) | 30% (25%) |
| All | 776k | 24k | 0% | 37% (46%) | 14% (18%) |

- **The rule of the gem test still holds with stock:** cut each gem against the real cost of what is left, stock counted, later gems valued by the best of ten prices. It loses 85 gold at worst.
- **Ignoring the stock overspends on gems:** they look worth more than they are when owned materials would have covered the honing. It costs 9k a run on average, 75k at worst, and in nearly half the cases cutting so is worse than not cutting.
- **A price read off the costs with stock beats exact cutting without it.** Knowing the stock matters more than the cutting rule.
- **It is a small matter beside the choice of set:** 1.2% of the whole cost, against 20% for a set chosen at market prices.
- **The more is owned, the less gems save:** 4% of the cost with real stock, 1.6% with double. The best cutting saves under 1k in a quarter of the cases.

**Limits:**

- The curve comes from sets met while solving 43 targets, and can miss the best one in between. Against 824 direct searches it is 0.05% dear on average, but over 500 gold in 54 and up to 32%, worst near 3.4 %CP for `dps 3` and `support 6`. Every rule is judged on the same curve; without these two accounts the results are the same.
- Gems are cut first, then the set is done as planned. That gems should come first is not proved with stock, but holds in tests (Gems and honing in one order, below). Replanning would lower the curve by about 1% (Replanning, below); not counted.
- The two mistakes are not tested together: after gems cut with the stock ignored, the set is still the best one for the stock.

To redo: `target_sets curve` for each role into `results/curves-<role>.jsonl`, `avon-run/gems-stock/prepare.py`, `gem_target ... stock` (2.6 node-hours on 48 cores), then `python summary_stock.py results/gems-stock/stock-*.jsonl`.

## Replanning

What solving again after every finished upgrade saves over keeping the best first plan. The new plan starts from the levels and materials really left; skill gems are bought last. 30 accounts with the four stocks of the gem section, targets 1, 2, 4 and 8 %CP: 456 cases, 40 plays each, no astrogems.

A kept plan's mean cost is known exactly at any point, so the saving is measured as the sum of what each change of plan saves, averaged over plays. That is unbiased and nearly free of luck.

| Stock | First plan | Bound under it | Replanning saves | 90th percentile of cases | Most | Cases saving under 0.1% |
| --- | --- | --- | --- | --- | --- | --- |
| Real | 2547k | 4.8% | 0.7% | 2.9% | 12.7% | 56% |
| Lopsided | 1750k | 6.1% | 0.7% | 3.4% | 10.9% | 39% |
| Just enough | 1741k | 14.9% | 1.3% | 4.8% | 15.9% | 31% |
| Double | 1231k | 16.0% | 3.5% | 7.3% | 13.1% | 39% |
| All | 1817k | 9.4% | 1.3% | 5.1% | 15.9% (710k gold in another) | 41% |

| What is done next, and how it is planned again | Saves |
| --- | --- |
| The upgrade whose cost varies most, solved in full | 1.33% |
| The same, quick: only the first plan's prices, then swaps | 1.23% |
| The same, only the juice changes | 0.43% |
| The upgrade most prices agree on, in full | 1.19% |
| By piece (armour, weapon, vambrace), in full | 1.02% |
| The upgrade whose cost varies least, in full | 0.84% |

Noise is 0.02-0.07%.

- **A good first plan is nearly all of it.** Replanning saves 1.3%; choosing the first set at market prices loses 20%.
- **It matters most when the stock about covers the plan or more,** as luck then decides whether it runs out.
- **The set itself changes in few runs** (0.27 changes worth over 100 gold a run, of 4.8 upgrades), but juice alone gets only a third of the saving.
- **Do the upgrade with the most variable cost first:** luck shows while there is still something to change. It is worth 0.5% over the opposite order.
- **The quick way is good enough** for a site that solves again often.
- **Most of the gap to the bound stays open** (replanning closes 14% of it). On two upgrades, where the exact optimum is known (117 cases, `target_sets check`), it is 2.6% under the best plan and the bound 9.8% under: about three quarters of that gap is the bound being loose. Replanning between upgrades gets a sixth of the 2.6%; nearly all of the rest comes from picking each upgrade and its juice by the best plan after every outcome, with no change of course inside an upgrade and no bail-outs.

**Checks:** gold really paid against the estimate, 158 cases of 1,500 plays with separate luck: 109 +-591 gold apart on 517k. On the two-upgrade cases replanning is never under the exact optimum nor over the best plan.

To redo: `target_sets replan <scenarios.json> results/stocks.json <threads> <part> <parts> 40 1,2,4,8 Wild,Calm,Piece,Shared Full` and the same with `Wild Quick,Juice` (1 node-hour in all on 48 cores), then `python summary_replan.py results/replan/*.jsonl`. The results here shared their luck between cases; new runs don't.

## Looking ahead and bailing out

Replanning asks only what is best after an upgrade. Here each upgrade is also picked by what follows it: for every piece, the juice and a tap cap are solved over every state of the upgrade, each success and each stop valued by the best of the plans that still surely reach the target (sets at all the first plan's prices, plus the current plan). The piece with the least mean gold goes next. A piece bailed out of is left for good, which is a little too strict: the game keeps its pity.

**Whole accounts,** the 456 cases of Replanning, 20 plays each. Saved over the best first plan kept to the end, of all gold:

| Stock | Quick replanning | Looking ahead, every upgrade finished | Looking ahead, with bail-outs | Cases with a bail-out planned |
| --- | --- | --- | --- | --- |
| Real | 0.5% | 1.0% | 1.4% | 31% |
| Lopsided | 0.6% | 1.1% | 1.5% | 53% |
| Just enough | 1.1% | 1.7% | 3.7% | 67% |
| Double | 3.3% | 3.8% | 5.1% | 55% |
| All | 1.1% | 1.7% | 2.6% | 51% |

Noise is 0.01-0.03% for all cases.

- **It more than doubles what replanning saves.** Half the cases save over 2.2%, one in ten over 13.8%, the most 39%. Small targets gain most: 3.6% at 1 %CP, 2.0% at 8.
- **Bail-outs are worth 0.95%** (17k a case), in few cases: the median is nothing, a tenth of the cases hold 74% of it, up to 511k.
- **A bail-out is planned about every other run** (0.46 a run) and used in 0.25. Caps are mostly 4-19 taps, half at most 10.
- **It closes 28% of the gap to the bound,** against 12% for quick replanning.
- **Changing course inside an upgrade without a planned cap is not worth trying:** all that is learnt there is that it failed again, so the cap is known at the start (`../combat power/README.md`, tuning).

**Two upgrades, against the exact optimum** (117 cases, no skill gems to buy): of what the optimum saves over the best plan (2.6%), quick replanning gets 16%, looking ahead 95-97%, and bail-outs add nothing. So looking ahead is nearly optimal there, and the rest of the gap to the bound is likely mostly the bound.

**Checks:** gold really paid against the estimate with bail-outs, target 1 %CP: 1,408 +-1,323 a case under it on 565k (112 cases with any luck in them, 1,500 plays), 5,754 +-2,936 under with other luck (300 plays). So savings are not overstated; at most slightly under. On two upgrades it is never under the exact optimum beyond noise (the lowest case, 1.5k under with 300 plays, is 142 gold over with 20,000).

To redo: `target_sets replan <scenarios.json> results/stocks.json <threads> <part> <parts> 20 1,2,4,8 Wild Quick,Look,Cap` (about half a node-hour on 48 cores), then `python summary_replan.py results/bail/bail-[0-9].jsonl`; `target_sets check` for two upgrades.

## Gems and honing in one order

Gems first is proved best with nothing owned. With stock it is not proved, as honing tells how much stock is left before gems are bought. Tested by letting "cut the next gem" and "try this upgrade" compete at every step, each valued by what is best after each of its outcomes.

30 accounts, the four stocks and nothing owned, targets 1, 2 and 4 %CP, the 4 rarest gems as if they didn't compete for the grid, honing with looking ahead and bail-outs, 10 plays. To cover future systems, six price settings: a gem's first tap at 300, 900, 1800 and 3600 gold (doubling with the cost stack as now, the extra reroll always 10k), and 900 and 1800 with every material's and skill gem's price times a random 1/4 to 4.

Cost over cutting all gems first, with stock owned (2,088 cases):

| Prices | Gems first | Honing first | Free order | Best order of each case, known beforehand |
| --- | --- | --- | --- | --- |
| 300g | 912k | +6.2% | +0.3% | +0.0% |
| 900g | 919k | +5.1% | +0.2% | +0.1% |
| 1800g | 925k | +3.4% | +0.2% | +0.1% |
| 3600g | 931k | +2.6% | -0.0% | -0.1% |
| 900g, shuffled | 796k | +4.7% | +0.1% | -0.1% |
| 1800g, shuffled | 923k | +3.8% | +0.2% | -0.0% |
| All | 901k | +4.3% | +0.1% | +0.0% |

Noise is about 0.15% a row for honing first, 0.07% for the free order.

- **Cut the gems first, whatever the prices.** Choosing the order freely gains nothing on the whole; it loses 0.1%, as valuing one step ahead is not perfect.
- **No kind of case is known to want another order.** The last column picks each case's best order by half of its plays and scores it on the other half: it gains 0.0% in all, and at most 0.2% for any stock or target.
- **The dearer the gems, the less the order matters,** as fewer taps are worth buying. Honing everything first is 2.6-6.2% dearer: the gems come too late to change what is honed.
- **Single cases may gain** (up to about 60k, two or three times their noise), but out of 2,088 some would by luck.

**Checks:** with nothing owned (522 cases) no order beats gems first beyond noise, as proved. Gold really paid is within noise of the estimate for every order.

**The curve must be fine:** with plans looked for at 4 targets a state instead of 24, gems were undervalued (gems first 5.33M instead of 5.01M in one case) and the proof looked broken. Any site version needs the same care.

**Limits:** two random price sets only; gems' gains and rules are today's; no more than 4 gems, not packed for real.

To redo (`research/experiments/combat_power_crate/src/target/joint.rs`): `target_sets joint <scenarios.json> results/stocks.json <threads> <part> <parts> 10 1,2,4 <gold of a first tap> <seed of shuffled prices, or 0> Gems,Hone,Any,Fair` (about half a node-hour a setting), then `python summary_joint.py results/joint/*.jsonl`. `Fair` is another free order, which takes off what an upgrade's own juice would gain after the gems too; it is worse than `Any` (+0.4%).

## Next

1. Done: the statement and proofs.
2. Done: the gem test. Cut against the real cost, later gems valued by prices.
3. Done: the set search with owned stock. Tuned prices, then swaps.
4. Done: gems cut against the cost with stock counted, replanning, looking ahead with bail-outs, and gems still first with stock.
5. The gem rule with the grid packed for real and more than two gems, played out.

Also open: showing the spread of the cost (nothing limits a bad run), and far targets, which take weeks of income and price changes.
