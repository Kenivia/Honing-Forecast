# Combat power target at the least gold

The question (user, 2026-12-22): how to reach a combat power (CP) of X for the least gold on average. It turns round the budget question of `../combat_power_hard_budget/README.md`. It is the first of the three problems of `../combat power/README.md` (The problems the site will solve). Stated and proved in `../theory/` (`problem.tex` section 6; `Target.lean`, `Stages.lean`, `UnsureFirst.lean`).

## Decisions (user, 2026-12-22)

- **It is for a main character that wants X now.** It stands beside "most CP within a budget" and does not replace it. It does not fit an alt, which neither needs X now nor should force it on an unlucky run: it can wait for more materials.
- **CP past X is ignored,** for simplicity; may be revisited.
- **Skill gem prices are the market's in the character's region,** less what the old gem sells for. `../combat power/cp_model/results/dps.json` and `support.json` have them so; the 3M level 10 gems of `flat3` are not used any more.
- **Targets that can't be reached for sure are not a concern for now.** For production, an estimated chance of reaching X, shown up front, is enough.

## What is known

- **Honing and purchases are a choice of set** (proved, for nothing owned): the cheapest set of upgrades that reaches X, by mean cost, whatever order they are done in. No bail-outs, no planning again, and CP need not be a sum.
- **Gems come first** (proved, for nothing owned, and if honing and purchases can always finish the job): cut gems, then buy the cheapest set for what is missing. So only the gem cutting is left to solve, with a known worth of every end: what the cheapest set for the rest costs.
- **No G is needed.** That worth goes up in steps, so one price only approximates it.
- **Owned stock is the approximation.** It makes prices change with use, so neither result is exact with it.

## Checks

On the 60 DPS and 30 supports of `../combat power/cp_model/results`. `check/target.rs` is an example to put in a copy of `crates/combat_power` with `Fixed`'s `plans`, `gain`, `ladders` and `rows` (and their types) made public; `target.exe frontier <set>.json > fr_<set>.jsonl` and `target.exe pairs <set>.json > pairs_<set>.jsonl` for `dps` and `support` (a few minutes in all), then `python check/an.py <repo>` in the same folder.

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

- **How far the gem part is from the best is not known:** the bound from prices includes the lumps, so it is loose (48% at 1 %CP, 6.5% at 16).

## Next

1. Done: the statement and proofs.
2. Gem cutting against the exact optimum on tiny cases: one price against the real worth of the ends.
3. The set search for full accounts: all pieces and levels at once, with owned stock. The scenarios here offer only 3-6 upgrades.

Also open: showing the spread of the cost (nothing limits a bad run), and far targets, which take weeks of income and price changes.
