# Combat power within a hard gold budget

Revisits the budget question of `../combat power/README.md`: the policy that maximises mean combat power (CP) gain while never spending more than a gold budget, counting bound materials and bound gold. Honing works (steps 1 and 2 of the plan); gems are next.

**Method.** Keep a library of complete plans, value each by simulating it to the end under the real budget, and take the step that leaves the best plan's value highest; repeat after every result. For honing this reaches 99.9% of the exact optimum wherever one could be computed, and 2-6% more CP than the best single gold price (G).

## The problem

- **State:** levels, pieces bailed out of, grid and uncut gems, and the amount of every material used so far.
- **Cash spent** is a function of what was used: per material, bound and roster-bound stock costs nothing, tradable stock costs its sale price, the rest its market price. Bound gold is one more material: it pays fees and gem cutting, at 1 gold each once it runs out.
- **Rule:** no step may take cash spent above the budget. **Goal:** mean %CP at the end.
- So everything owned folds into one number, cash spent, and there is one constraint. The pilot's exact solver works this way.
- **What breaks against today's framework:** gold is no longer linear, so honing and gems are coupled through the budget and the bound gold, and the expectation-replaced score is no longer exact. Monte Carlo is needed for the chance that a plan runs out.

## Similar problems

| Problem | What it is | What it gives us |
| --- | --- | --- |
| Stochastic knapsack ([Dean, Goemans, Vondrák 2008](https://pubsonline.informs.org/doi/references/10.1287/moor.1080.0330)) | Items of random size into a fixed capacity | The basic model; fixed against adaptive orders |
| Correlated knapsack with cancellation, budgeted Markov bandits ([Gupta et al. 2011](https://arxiv.org/pdf/1102.3749), [Ma 2013](https://arxiv.org/pdf/1306.1149v2)) | Each arm is a Markov chain, each pull costs budget, arms can be dropped | **The closest match:** piece = arm, tap = pull, bail-out = cancellation. Their guarantees (1/2 without returning to an arm, 4/27 with) are far too weak to use as algorithms |
| Weakly coupled MDPs ([Adelman and Mersereau 2008](https://faculty.chicagobooth.edu/daniel-adelman/publications-and-research/relaxations-of-weakly-coupled-stochastic-dynamic-programs), [Brown and Zhang 2022](https://econpapers.repec.org/RePEc:inm:oropre:v:70:y:2022:i:5:p:3015-3033)) | Independent processes sharing resources; price the resource and they separate | **This is our G.** Good when there are many small processes; we have few large ones |
| Budgeted MDPs ([Boutilier and Lu 2016](https://www.auai.org/uai2016/proceedings/papers/246.pdf)) | Value as a function of budget, then a greedy split between processes | Budget met on average only. Re-splitting as they went removed overspending, and lowered the value in one of their two tests |
| Re-solving in revenue management (Cooper 2002, Jasin and Kumar 2012, both through [Wang and Wang](https://arxiv.org/pdf/2009.02861v2.pdf) and similar) | Re-price the remaining capacity as luck comes in | Re-solving can make things worse; the pilot sees it too |
| Rollout ([Bertsekas' survey](https://www.mit.edu/~dimitrib/Rollouts_Survey.pdf)) and parallel rollout (Chang, Givan, Chong 2004, [abstract](https://scholarhub.vn/publication/Parallel-Rollout-for-Online-Solution-of-Partially-Observable-Markov-Decision-Processes/cf9d6dcb-f4b4-4163-90c1-695a62a3f7a0)) | Simulate one or several base policies from each next state, take the best step | **The recommended method.** Never worse than its best base policy when values are exact |
| Information relaxation ([Balseiro and Brown 2019](https://optimization-online.org/wp-content/uploads/2017/11/6337.pdf)) | Let the player see the luck but charge for using it | An upper bound by Monte Carlo, so we can tell how much is left where nothing can be solved exactly |

No published work on honing or similar upgrade systems under a budget turned up. Sources were read in part: Ma, Boutilier and Lu, and Balseiro and Brown from the papers, the rest from abstracts and search summaries.

## Pilot

`pilot.py` (numba; `python pilot.py`, 35 min; `python pilot.py library`, 22 min; `report` for every row). The five two-upgrade cases of `../combat power/frozen_dp` (`owned.rs`: real owned stock and 380k bound gold in three of them, nothing owned in two), seven budgets each, 0.1 to 1.5 times the mean cost of finishing both. Every policy is valued exactly. The optimum matches `owned.rs` in all 35 cells.

| % of the optimal CP gain | Mean | Worst | Cells at 99% or more |
| --- | --- | --- | --- |
| One G, set so mean spend = budget | 92.9 | 75.2 | 16 of 35 |
| G re-picked before every tap | 95.9 | 83.9 | 12 |
| One step ahead on the price bound | 95.2 | 83.9 | 10 |
| The same, then one rollout | 96.9 | 84.1 | 13 |
| Fixed order and juice, tuned (`owned.rs`) | 99.4 | 88.9 | 33 |
| One G, the best of ten by CP under the budget | 99.8 | 97.5 | 32 |
| Switching between those ten | 99.9 | 97.5 | 33 |
| **Switching between those ten and eight simple orders** | **99.99** | **99.93** | **35** |

- **A price tuned to mean spend is the wrong dial.** It knows the average spend, not the chance of running out. Once the budget exceeds the mean cost, the price is 0 and gold looks free.
- **The same G policies are nearly optimal once chosen by their CP under the budget.** So the candidates are fine; the way of choosing was not.
- **Re-picking G at every tap is not a fix:** it does worse than the fixed G in some cells (86% against 99.98% at 0.5x, nothing owned), as the revenue management literature warns.
- **The price bound is too loose to judge by:** 8 to 98% above the optimum here.
- **Noise:** a play's CP has a standard deviation of 3 to 36 CP, often as large as the gain itself. With the library's value as the control variate it is at most 0.53 CP. That uses exact values; sampled ones will do less well.

**Limits.** Two upgrades, no gems, at most one juice, every plan valued exactly (sampled values and larger cases: Honing policy). Two upgrades is where prices should do worst, so their losses should shrink on larger cases.

## Honing policy

`crates/combat_power/src/budget.rs`, run by `examples/budget.rs`. `World::budgeted` is the scorer under a budget (honing and accessories, no gems yet).

- **Plans:** every upgrade in some order, each with its juice by tap and a tap cap. A piece is dropped at its cap or once its next tap is unaffordable, and the plan goes on with the rest.
- **A plan's value** from any state: 64 plays on fixed, stratified luck, each upgrade's success swapped for its chance. Within 0.00005 %CP of the scorer's full enumeration on 160 two-upgrade cases.
- **Library** (about a second): simple orders with each way of using juice, plus hill climbs from the best of them (move a step, change its juice or cap) for the whole budget and for five smaller shares of it.
- **The step:** for every open piece, the juice and cap are chosen exactly (`Ladder::choose`, shared with `Fixed`) against the best of the six best plans from here. Upgrades with over 150 affordable ways through are valued on a grid and interpolated.
- **Comparison:** "best single G" is today's policy (`Juiced` taps) at the best of ten values of G for that very scenario and budget, stopping where the gold does. Picking it on the same plays favours it.

Run `python gen.py`, `target/release/examples/budget.exe results/<set>.json 100 300 6 64 > results/<run>.jsonl` (1-5 min a set), then `python summary.py results/<run>.jsonl`. Scenarios are real Serca states with their stock, some bound gold added; budgets are 0.1, 0.3, 0.6 and 1 times the mean gold of every upgrade.

| Set | Reference | Best single G | Best plan, never switched | Switching | Worst case, switching |
| --- | --- | --- | --- | --- | --- |
| 2 upgrades | exact optimum (112 of 160 cells) | 98.0% | 98.1% | **99.9%** | 98.4% |
| 3-5 upgrades, nothing owned | exact optimum, dropped pieces not resumed (80) | 93.9% | 99.6% | **100.0%** | 98.8% |
| 3-6 upgrades | best single G (160) | 100 | 102.6% | **103.7%** | 99.4% |
| 7-9 upgrades | best single G (48) | 100 | 101.5% | **102.3%** | 100.0% |
| **3-6 upgrades, held out** | best single G (240) | 100 | 104.2% | **104.7%** | 99.0% |

- **The held-out check passed** (run once; bar set before: above the best single G by more than two standard errors across scenarios, no case losing over 1%): +0.038 ± 0.011 %CP over 60 scenarios. The gain is concentrated: the best tenth of the scenarios hold 66% of it.
- **Past two upgrades most of the gain comes from tuning plans under the budget;** switching adds 0.4-2% on top, and takes the worst case from 83-95% to 98% or better.
- **More computation adds nothing:** 2,000 climbing moves instead of 300, or 16 plans on 256 plays instead of 6 on 64, change the total by 0.01%.
- **Cost:** one thread, under 0.2 s a play with 3-6 upgrades and under 1 s with 7-9, every decision included, plus up to 2.5 s for the library.
- **Not checked against an optimum:** owned stock with three or more upgrades. `Fixed`'s plan tables still limit the size (README of `combat power`, Scale); the budget code only uses them for ten of its seed orders.

## Plan

1. Done: the budget in the scorer.
2. Done: the honing policy.
3. **Gems** (next). Keep the one-gem DP at a fixed price while a gem is being cut, the price coming from the plan in use. A process costs little next to a tap, so this should lose little; measure it on small cases. Gems can't be simulated afresh for every candidate plan: one play of 43 gems takes about 87 s (`../combat power/README.md`, Where the time goes). Sample each gem's gold and %CP once per price and reuse them, which ignores how the gems' results change each other's value inside a rollout.
4. **Upper bound** by information relaxation, for cases too large to solve.
5. **A learned value function** looks unnecessary for honing at these speeds; decide after gems.

## Leftover gold and artisan

Decided with the user (2026-12-13): the measure is mean CP within the budget; leftover gold and unfinished artisan each get a setting from 0 to 1; the user never sets or sees a CP per gold figure.

- **The setting is how much of the leftover carries over.** 0: worthless. 1: it joins as much spendable gold again.
- **The rate comes from the budget.** With B everything spendable (the budget and what owned tradable stock would sell for) and V(B) the best mean CP within it, leftover gold is worth setting × (V(2B) − V(B)) / B each. The plan library gives both values. Any value above 0 implies an exchange rate somewhere; this one is worked out per account and is 0 when more gold would buy nothing.
- **It only decides what to do,** and when to stop. The budget stays a hard limit, and mean CP and mean gold left are shown as two separate figures.
- **Artisan:** setting × what the saved gold adds to the upgrade: max(0, ΔCP − rate × mean market gold to finish from here) − max(0, ΔCP − rate × mean gold from scratch). Nothing on an upgrade not worth doing at that rate.
- **What they cost** (3-6 upgrades, 160 cells; `budget.exe ... carry`, `summary.py carry`):

  | Gold | Artisan | CP, % of both at 0 | Worst case | Cells losing over 1% | Gold left, % of B |
  | --- | --- | --- | --- | --- | --- |
  | 0 | 0 | 100 | 100 | 0 | 13.5 |
  | 0 | 1 | 99.9 | 95.6 | 5 | 13.5 |
  | 0.5 | 0 | 99.9 | 91.4 | 7 | 14.7 |
  | 0.5 | 0.5 | 99.9 | 91.4 | 5 | 14.6 |
  | 1 | 0 | 98.0 | 0 | 64 | 21.7 |
  | 1 | 1 | 98.3 | 0 | 59 | 19.6 |

  - Up to 0.5 they hardly matter. At 1 gold matters, most on small budgets, and sometimes nothing is spent: where doubling the gold buys over twice the CP, saving up wins if it really carries over.
  - **Don't use this budget's own average rate, V(B) / B:** in the pilot (`python pilot.py leftover`) it loses up to 54% of the CP, stopping after the cheapest gains.
  - **Score %CP with steps rebuilt without an artisan worth;** a step carries the worth it was made with.

## Payments

- **Tradable gold is the budget.** Bound and roster-bound gold come on top, are spent first, and pay for anything that is not trading with players (user): honing fees and gem cutting, not market materials, accessories or skill gems.
- Assumed: leftover bound gold and materials are worth nothing, whatever the setting.
