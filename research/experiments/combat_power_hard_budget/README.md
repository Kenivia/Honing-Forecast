# Combat power within a hard gold budget

## Status

- **Archived, set aside 2026-12-23** (user): the target comes first, `../../combat-power-gate/README.md`; the budget again after it, `../../combat-power-main/README.md`. Nothing here is continued unasked.
- **Figures are Part 1's,** on out-of-date CP stats (Inputs, below); not re-run.
- **Carries over:** the library of plans valued by simulation, the control variates, why a price tuned to mean spend fails, and what was learnt on order and upper bounds. Not the Rust planner as it is: the gate's is for a target.
- **Where it stood:** order hardly matters, so a learned network with branching is shelved (2026-12-15). Of the steps proposed then, headroom was looked at (Upper bound, Branching). Validation and whether it can run on the site were not done. The user declined prices above 5M and asked to regroup before the held-out set: ask before `mixed_held` or any Avon run.
- **Overview pages** (the user's, private): https://claude.ai/artifact/49f720ed-38e3-4bcc-8455-e099b88d9ab9 (hard budget), https://claude.ai/artifact/ff495880-39e2-4b3e-9059-47e6cee6b33a (gem choice and pricing).

The same question turned round, the least gold for a CP target, is in `../combat_power_target/README.md` (2026-12-22). The two stand side by side: neither replaces the other (user).

Revisits the budget question of `../combat power/README.md`: the policy that maximises mean combat power (CP) gain while never spending more than a gold budget, counting bound materials and bound gold. Honing, gems and purchases run in one framework, in any order (Steps). The focus was the framework and data for shortcuts, not the strongest policy (user, 2026-12-14).

**Method.** Keep a library of complete plans, value each by simulating it to the end under the real budget, and take the step that leaves the best plan's value highest; repeat after every result. For honing this reaches 99.9% of the exact optimum wherever one could be computed, and 1-4% more CP than the best single gold price (G) where that comparison is fair (Honing policy, the price range).

## The problem

Stated mathematically, with proofs in Lean, in `../../theory/` (`README.md`, `problem.tex`).

- **State:** levels, pieces bailed out of, grid and uncut gems, and the amount of every material used so far.
- **Cash spent** is a function of what was used: per material, bound and roster-bound stock costs nothing, tradable stock costs its sale price, the rest its market price. Bound gold is one more material: it pays fees and gem cutting, at 1 gold each once it runs out.
- **Rule:** no step may take cash spent above the budget. **Goal:** mean %CP at the end.
- So everything owned folds into one number, cash spent, and there is one constraint. The pilot's exact solver works this way.
- **What breaks against today's framework:** gold is no longer linear, so honing and gems are coupled through the budget and the bound gold, and the expectation-replaced score is no longer exact. Monte Carlo is needed for the chance that a plan runs out.

## Inputs

The CP model, its checks and the current scenarios are described in `../combat power/README.md` (Inputs, The CP model).

- **Use `../combat power/cp_model/results/dps.json` and `support.json`** for new runs: real characters with their own stats, vambrace, skill gems and grid, in the format of `whole.json`. Budgets are still set by the runner. Their `held.json` is for a final check only.
- **Every set of this folder's `gen.py`, and every result below, is on out-of-date CP stats** (the unused `mixed_held` too): a honing level is worth 11-16% too little, there is no vambrace, though it is often the cheapest step, and no supports.
- **Honing is cut to 3-6 upgrades of 2-3 pieces** with that share of the stock, in the current sets too, so how gains split between systems partly reflects the design.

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

`research/experiments/combat_power_crate/src/budget.rs`, run by `examples/budget.rs`. `World::budgeted` is the scorer under a budget (honing and accessories; gems are played outside it, see Gems).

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

- **The price range is too short for expensive accounts.** The ten values of G stop at 5M gold per 1% CP. Where that top one is the best, a higher one would beat it, so the gain is overstated: 85 of the 240 held-out cells, mostly accounts near 1780. Without those cells:

  | Set | Switching, % of the best single G | Gain, %CP |
  | --- | --- | --- |
  | 3-6 upgrades | 103.5 | +0.027 ± 0.006 |
  | 7-9 upgrades | 102.8 | +0.037 ± 0.008 |
  | 3-6 upgrades, held out | 101.4 | +0.011 ± 0.002 |

  The comparisons with the exact optimum are not affected.
- **The held-out check passed** (run once; bar set before: above the best single G by more than two standard errors across scenarios, no case losing over 1%): +0.038 ± 0.011 %CP over 60 scenarios. The gain is concentrated: the best tenth of the scenarios hold 66% of it.
- **Past two upgrades most of the gain comes from tuning plans under the budget;** switching adds 0.4-2% on top, and takes the worst case from 83-95% to 98% or better.
- **More computation adds nothing:** 2,000 climbing moves instead of 300, or 16 plans on 256 plays instead of 6 on 64, change the total by 0.01%.
- **Cost:** one thread, under 0.2 s a play with 3-6 upgrades and under 1 s with 7-9, every decision included, plus up to 2.5 s for the library.
- **Not checked against an optimum:** owned stock with three or more upgrades. `Fixed`'s plan tables still limit the size (README of `combat power`, Scale); the budget code only uses them for ten of its seed orders.

## Steps

`research/experiments/combat_power_crate/src/budget/steps.rs`, run by `examples/budget_gems.rs`. One state (honing, grid and uncut gems, purchases, materials used) and one list of steps, taken in any order. A step is seen through before the next is picked; nothing goes back to a paused one (user).

| Step | What is fixed when it starts | What is learnt |
| --- | --- | --- |
| Upgrade | juice by tap, tap cap | the tap it succeeded on, or that it bailed out |
| Gem | price of gold for the cutting DP | the finished gem, gold spent |
| Purchase (skill gem, accessory) | - | nothing: a sure %CP at a price, after the one it builds on |

- **A gem left without a tap cost nothing** and stays open, only at a price 30% lower. Its first options are part of the state, so it has the same luck when looked at again.
- **`Account::menu`:** every open step with its estimated final %CP. Each piece's upgrade has its best juice and cap, each kind of purchase is one entry, and the best gems (one, or `wide`) have the price the last gold has.
- **`Account::worth`,** the estimate behind it: the best of a few sets of purchases made at once and of five shares of the gold set aside for gems, then the best honing plan, gold left over going to the gems and purchases left. This is what a learned value function would replace.
- **Scored exactly, decided by sums.** A play's `pct` is exact for every system together (`CpModel::total`); `added` is what each alone adds up to, to compare. In a decision, all that is done (and the purchases about to be made) counts exactly, and what may still follow is added up at what it would give in that state: honing (`Budget::having`), purchases (`worths`), gems (`gem_worth`: their curves stay in %CP of the start). So a support's attack share and the attack % already bought are up to date at every step. Plays before 2026-12-20 have the added-up score. Taking the worths anew rather than from the start hardly changes a thing: 400 of 401 plays (20 scenarios with a vambrace, `gems first` and `mixed`) end the same, at the same speed; there the sum was off by 0.03 %CP at most, as gains were only about 1.5-1.7 %CP.
- **A purchase needs `attack`,** the base attack % in its `pct`; without it it only multiplies.
- **`Account::play`:** any policy from any state, the first step forced if asked. Luck is keyed by the upgrade or gem, so plays that order steps differently share it.
- **Policies:** `gems first` (fixed order: gems and purchases, honing, the rest), `mixed` (the menu's best step), `explore` (a quarter of the steps at random), and the ten single prices.
- **The log** (`log` as the last argument): for every step, the whole state, the menu with its estimates, the pick and the result, about 1-2 KB a step.
- **Checked:** `gems first` and the ten prices end at the same %CP as the runner before this in all 1,008 plays tried (before purchases were chosen as a set); 147 plays resumed from a logged state ended the same.
- **Count purchases whole and choose them as a set.** By %CP per gold alone, one purchase could take the gold the gems needed: a scenario made 1.98 %CP where half the budget made 2.43, and makes 2.79 with the set that leaves the most. Counting parts of purchases cost 0.14 %CP of about 2.1. `sets` lists the affordable sets exactly.
- **Gold left over is a hard limit** (`Deck::left`): a cut that runs out of gold midway keeps little of its worth. Valuing it by mean gold spent made `mixed` hone too early on tiny cases.

**Results** (local; `results/samples_*.jsonl`). Skill gems for sale and up to 14 uncut gems in the realistic cases, 4 budgets, 6 plays; 5 budgets, 40 plays in the tiny ones:

| Cases | `gems first` | `mixed` | `mixed` − `gems first`, %CP |
| --- | --- | --- | --- |
| 22 realistic | 100 | 98.5% of `gems first` | −0.025 ± 0.009 |
| 5 tiny | 99.5% of the optimum | 97.8% of the optimum | −0.004 ± 0.005 |

- **Free order has not paid off yet:** worse on 17 of the 22, usually by honing before the gems. The menu's error between kinds of steps is as large as the real gaps (Branching).
- **One tiny case is still poor:** `small4` at 45k, 59% of the optimum, honing first.
- **The forecast of a whole play** at its start is off by rms 0.061 %CP against what `gems first` gets. The largest errors are on accounts where gems make most of the gain (`mixed52`: 0.3 too high).
- **These scenarios were used to find faults,** so they are no check on unseen ones.
- **One gem on the menu, not more:** three were worse (an earlier build: −0.007 ± 0.002), and which goes first hardly matters.
- **`explore` costs** 13% of the gain, so its states are varied but not absurd.
- **Cost:** 2-3 s of one core a step with exact gains, most of it gem end tables (now faster: Where the time goes).

## Branching

What a step is really worth. `budget_gems <set>.json <plays> <threads> <part> <parts> <mode> <policies> branch <n>` takes one state from every play of the policies (`start`: the state every play starts in), forces each step of its menu, and plays on n times by `gems first`, every option on the same luck. `summary_branch.py` makes the tables.

- **"As it is"** is `gems first` from that state with nothing forced, so an option's gain over it is what the fixed order loses there.
- **The same steps are scored again** (`Account::again`, `Deck::again`) on other luck, with 1 and 4 times the simulations, which tells noise from skew.
- **No peeking:** a gem looked at and left keeps the options seen; everything after its first tap is drawn anew in each continuation. Its luck is taken out with the DP's value after those options (`Cutter::opening`).
- **Checked:** plays that don't branch end the same as before (400 plays); removing luck adds no bias (115 options, z rms 1.10).

**Pilot** (`results/branch_pilot.jsonl`, this PC, 12.4 hours on 12 threads at idle priority): 224 states of 59 scenarios (117 at the start of a play, 107 later), 32 plays an option, 3.2 steps a menu, 140 core-hours, 0.62 a state. `summary_branch.py` makes the tables, `analyse_branch.py` the rest. Errors are standard errors across states.

| First step | %CP over as it is |
| --- | --- |
| the menu's pick | +0.0014 ± 0.0012 |
| best measured (picked on half the plays, scored on the other half) | -0.0005 ± 0.0014 |
| a random step | -0.051 ± 0.011 |

| Two steps of one state | Pairs | The menu's error, noise removed, rms %CP | Median | The menu favours |
| --- | --- | --- | --- | --- |
| Purchase or purchase | 130 | 0.013 | 0.005 | neither |
| Upgrade or upgrade | 224 | 0.022 | 0.006 | neither |
| Upgrade or purchase | 337 | 0.040 | 0.010 | neither |
| Upgrade or gem | 311 | 0.086 | 0.010 | upgrades, by 0.010 ± 0.005 |
| Purchase or gem | 174 | 0.109 | 0.008 | neither |

- **The fixed order loses nothing measurable at its next step.** Ordering is worth at most about 0.003 %CP on average, against 0.05 for a random step.
- **An upgrade first rarely pays.** Of 317 upgrades, 12 beat as it is by two standard errors (7 by chance) and 109 lose by as much. The best upgrade of a state, picked and scored on separate halves: -0.006 ± 0.004. The best simple rule found is the menu's own: upgrade first when it leads every other step by 0.002, +0.002 ± 0.002 over always waiting (used in 59 of 143 states). Budget, gold left and gems left show no pattern, except that with fewer than 10 gems left an upgrade first loses (-0.039 ± 0.024).
- **A gem cut at the start of a play carried the estimate's error** (pilot build). The worst 5% of pairs carry 82% of the squared error, all of them gems: a gem's estimate against the rest of its menu was off by more than 0.1 %CP in 17 of 108 starting states (up to ±0.46, the same on other luck and with 4 times the simulations) and in 4 of 44 later ones, more with more gems left (rms 0.036 under 10, 0.076 over 18).
- **Its main cause is fixed:** a gem's samples add each gem to those before it, best first, so the gems left but one kept what they added with that gem on the grid, while its own worth is what it adds to them. The gems left but one are now cut again without it (`Deck::without`). The pilot's start states scored again (`rescore_branch.py`, `results/branch_fix.jsonl`; their steps and plays are unchanged): a gem against the rest of its menu rms 0.108 → 0.049 (over 0.1 in 8 of 108), gem pairs with upgrades 0.094 → 0.042 and with purchases 0.119 → 0.060 (noise removed), the whole estimate rms 0.094 → 0.045. The menu's pick is no better (+0.001 ± 0.002 → -0.001 ± 0.002): the order mattered little anyway.
- **What is left** is up to 0.2 %CP on a few states, some of them now off the other way. Probably: a gem's worth is what it adds to all the gems left cut, while within a budget only some get cut.
- **Not yet learnable:** a gradient-boosted model of the error of each step against its state (kind, gold, share of budget left, gems left, %CP so far, budget, start or not, lead on the menu, price, tap cap, menu size) explains 5% of it on unseen scenarios when trained on 47, from -16% on 12. Without the worst 5%, the error left (rms 0.021) is mostly the noise of 32 plays (0.018): about 0.01 %CP of signal.
- **Plays needed:** a step against as it is has a median sd of 0.016 a play and 0.13 at the 90th percentile; 32 plays give an rms error of 0.018.

**Steps off the menu** (`branch 32 wider 50 <ids>`, `results/branch_wide.jsonl`, 58 core-hours): 50 of the pilot's start states, on its luck (keyed by its state ids, `results/branch_pilot_ids.json`: a run's ids depend on timing; as it is again on 100 plays matched exactly). `summary_wide.py` makes the table.

| First step | States | %CP over as it is | Over by 2 se | Under |
| --- | --- | --- | --- | --- |
| the menu's gem at half the gold a 1% CP | 47 | -0.002 ± 0.002 | 1 | 9 |
| the menu's gem at twice the gold | 45 | -0.005 ± 0.002 | 1 | 7 |
| the next gem at the menu's price | 48 | -0.004 ± 0.003 | 0 | 4 |
| the best upgrade with another tap cap (none, or half the taps) | 44 | -0.11 ± 0.02 | 2 | 33 |
| best of the menu (split halves) | 50 | +0.002 ± 0.004 | | |
| best of the menu and off it (split halves) | 50 | +0.002 ± 0.005 | | |

- **Nothing off the menu beats `gems first` at the start:** 4 of 184 steps over by 2 standard errors, 4.2 by chance. The gem price and the order of gems are flat around the policy's choices; the upgrade's tap cap is not.
- **So the first step has no measurable headroom,** to about 0.005 %CP. Not tested: later states, juice, and policies that differ for longer than one step.

## Order

Why choosing the order as a play goes gains so little: `order_toy.py`, items like upgrades (taps of a set cost, a chance each, sure at the last, worth something only when done), gold left worth a made-up price a gold, every policy valued exactly. An item once started is tapped on or dropped for good, as in `steps.rs`.

- **Which fixed order matters:** 10.25 against 9.0 in its example (a gamble first, then whichever sure item still fits). In this framework, honing first was 93.3% of the exact optimum against 99.3% for gems first (Gems).
- **Choosing as it goes adds little to the best fixed order,** as long as an item that no longer fits can be skipped: nothing in 293-300 of 300 random cases of 2-4 items (55 of 60 with 5), at most +1.4% in 12,000, and +5.1% at most when searched for. Going back to paused items adds nothing in those.
- **The gain needs a tight budget, outcomes that change which item is worth trying next, and gold left that is worth little.** The +5.1% case: B (taps of 1, 20%, sure at the 5th, worth 8) first, then if 10 or more gold is left the long shot C (taps of 2, 15%, sure at the 5th, worth 10), else the safer A (taps of 2, 45%, sure at the 3rd, worth 6); budget 12. With gold left worth 0.5 a gold, +1.8%; at 1, nothing.
- **So it is mostly fundamental, and small cases are where order matters most.** A skip does most of what adapting would; gold left that gems or honing can still use shrinks the rest; many items each small against the budget make spending predictable.

## Upper bound

Whether an upper bound could show how far a policy is from the optimum on cases too large to solve: information relaxation (Similar problems). For each draw of the luck, the best play knowing it, charged for every tap the mean of a value function v after it less v where it went: an upper bound for any v, the optimum itself for the optimum's v (checked: equal on every draw). `python pilot.py relax` (`results/relax.md`, `relax.json`): the pilot's five cases at 0.25x, 0.75x and 1.25x, 100 draws without a charge and 40 with one.

| v | Bound, % of the optimum: median | Worst | Cells within 0.1% |
| --- | --- | --- | --- |
| none (knowing the luck) | 109 | 208 | 0 of 15 |
| the price DP at the price bound's price | 104 | 117 | 0 |
| the best of the library's plans, state by state | 100.3 | 108.1 | 5 |
| the policy switching between them (99.93-100% of the optimum) | 100.00 | 104.0 | 13 |

- **With an exact value of a near-optimal policy the bound is tight:** within 0.1% in 13 of 15 cells. The price bound (110-195%) and knowing the luck are no use.
- **The charge needs v at every state, also those the policy never visits, and its mean after every step.** On realistic cases that means `Account::worth` (an estimate taking seconds) for every step of every state of a known-luck search over all upgrades, gems and purchases: far too slow, and the bound only as tight as the estimate is. So no bound for realistic cases.
- **Branching tests the same thing more cheaply:** a policy no step can improve on is optimal, and no first step beat `gems first`, on the menu or off it (other gem prices, the next gem, other tap caps; Branching).

## Gems

`research/experiments/combat_power_crate/src/budget/gems.rs`, run by `examples/budget_gems.rs`. Each gem is cut by the one-gem DP at one price of gold, fixed for that cut (user, 2026-12-13); what has to be found is the price.

- **Samples, made once:** every gem cut at ten prices, 12 finishes each. Added to the grid in order of value per gold, they give the %CP the remaining gems make of any amount of gold. This is redone when the grid improves.
- **The samples have the DP's exact means:** 200 plays sorted by worth, the middle one of each twelfth, gold scaled and worth shifted to the mean (`picked`). Against 12 plain plays this gains `gems first` +0.026 ± 0.009 %CP (101.7%) on 22 realistic cases. Plain samples err by 0.03-0.09 %CP on a gem worth 0.03-0.06.
- **The gems are sampled twice:** cut for the start grid, then for the grid the first samples make. Cut for the start grid only, accounts that gain most from gems were forecast up to 0.75 %CP too low. With it the forecast's error fell from rms 0.108 to 0.061 %CP, `gems first` gained +0.010 ± 0.007, and setting up a scenario takes about 5 times as long.
- **Shift the worth, don't multiply it:** a gem worth almost nothing at the start gets a factor of up to 36, and is far overvalued once the grid changes.
- **Order:** gems first, the gold left for honing having the worth its plans give it; then honing by switching plans; then the gems still uncut, with whatever is left.
- **`slope`** (now `gems first`): the price is what the last gold would add, over the gems' and honing's curves joined.
- **`look`** (removed): 64 plays of this one gem at that price, at the price whose whole plan looks best, and leaving it for later; the best wins.
- **`honing first`** (removed): honing with the gems' curve as the worth of leftover gold, then gems by `slope`.
- **Best single price:** the best of ten prices with gems before or after honing, for that very scenario and budget, picked on half the plays and scored on the other half.
- **Luck** is taken out as for honing: a gem's result is swapped for its mean under the DP.

**Against the exact optimum** (`Budget::drop_optimum`: two upgrades, an order and a chaos gem, nothing owned, the gold left a dimension of the gem DP too). 12 cases, five budgets from 18k to 360k, 200 plays:

| | % of the optimum | Worst cell | Cells under 99% |
| --- | --- | --- | --- |
| **`slope`** | **99.3** | 64.1 | 24 of 60 |
| `look` | 98.7 | 81.7 | 37 |
| `honing first` | 93.3 | 33.2 | 48 |

- **So a price fixed within a cut costs little.** `slope`'s losses are mostly at 18k, where it buys gems it should not (97.4% there, 99.4% or more above).

**Realistic cases** (the `mixed` set: 60 scenarios, 3-6 upgrades, 6-30 uncut gems, owned stock; 4 budgets, 16 plays), on the cells where the top price is not the best one (178 of 240):

| | % of the best single price | Gain, %CP | Worst cell | Cells under 99% |
| --- | --- | --- | --- | --- |
| **`slope`** | **102.5** | +0.034 ± 0.005 | 92.9 | 8 of 178 |
| `look` | 101.8 | +0.025 ± 0.005 | 87.9 | 29 |

- **`slope` is the policy:** `look` − `slope` is −0.009 ± 0.003 %CP over all 60 scenarios, and −0.0017 ± 0.0007 on the exact cases. `look`'s simulations add cost and lose.
- **Without hindsight a single price does far worse.** A player picks the largest of the ten prices whose mean spend with no budget (`free` mode, `results/free.jsonl`, 2 plays a price) fits the budget, then plays it under the budget (`summary_nohind.py`). Over the 164 cells where that pick is below the top price, % of `gems first` and %CP behind it:

  | Price | % of `gems first` | %CP behind |
  | --- | --- | --- |
  | the pick, gems before honing | 86.4 | 0.183 ± 0.027 |
  | one price above it | 95.9 | 0.061 ± 0.011 |
  | the pick, honing first | 83.3 | 0.228 ± 0.032 |
  | the best of ten, with hindsight | 97.2 | 0.039 ± 0.005 |

  Rounding up beats fitting the mean: a price whose plays mostly run out still spends the budget better (Pilot: mean spend is the wrong dial). 76 of 240 cells pick the top price, whose mean spend still fits: there the player would go higher.
- **Over all 240 cells `slope` shows 104.2% and +0.058 ± 0.017,** which is overstated: the top price is the best in 62 of them and leaves most of the budget unspent (Honing policy, the price range).
- **Don't use the whole-plan price alone** (105.0% against `slope`'s 108.4% on an 8-case trial), **or honing first** (102.5% against 104.2%).
- **Cost:** see Where the time goes (33 s a play on average over all 60 scenarios with exact gains, up to 735 s).

**Running it.** `python gen.py gems`, then `budget_gems <set>.json <plays> <threads> <part> <parts> [all|exact|optimum] [policies] [log]` and `python summary_gems.py <outputs>`. `exact` uses the fixed budgets of the small cases and `optimum` only solves those, so policies can be tested without solving again. `python gen.py whole` adds the skill gems of each grid's character to the `mixed` set, at market prices.

- **Cores stay busy** because one play is one thread's work, the slowest scenarios start first, and once none are left to start the idle cores help inside the last plays.
- **The Linux build gives the same scores as Windows** (378 plays). `avon-run/gems/job.sh` is the Avon job; nodes were 97-98% busy; a job's last 2 minutes run at about half, so keep jobs over half an hour. All of the above took about 5 node-hours.
- **Solve the optimum for all cases at once:** alone, one with an epic gem takes 4.7 core-hours and about 160 s of it is serial.
- **Check that the progress lines move:** busy cores alone don't show that a run is alive.

## Following one price

What a player loses by following one price (G) under a hard budget, against the bound on it proved in `../../theory/` ("What following a price loses"). `summary_bound.py`, `summary_bound_picks.py`; `results/bound/`; `budget_gems <set>.json 8 48 0 1 "at 0,0.5,...,32,free" "gems first,price then"`, 39 min a set on one Avon devel node.

- **Inputs:** the 60 DPS and 30 supports of `cp_model/results`, budgets of 1-32M, 8 plays. Two sets: `market` (the step to a level 10 skill gem at market prices, the level 9 sold: 1.4-1.85M) and `flat3` (3M, nothing sold; user, not to be used any more: market prices since 2026-12-22). 76 of the 90 can buy one.
- **Loss** is against `gems first`, which is not proved optimal. **Bound** is against the average budget, estimated by the best mix of all policies played: it includes what the hard limit costs anyone.
- Cells whose mean spend fits the budget even at 5M (the top price) are left out: there the price list ends, not G.

| `flat3`: budget (cells) | `gems first`, %CP | One price up: loss | Bound on it | Best of four: loss |
| --- | --- | --- | --- | --- |
| 1M (82) | 2.96 | 0.137 (4.6%) | 0.396 | 0.026 |
| 2M (79) | 5.03 | 0.167 (3.3%) | 0.415 | 0.045 |
| 4M (75) | 8.40 | 0.125 (1.5%) | 0.407 | 0.005 |
| 8M (75) | 12.31 | 0.126 (1.0%) | 0.382 | 0.021 |
| 16M (73) | 16.01 | 0.069 (0.4%) | 0.432 | 0.020 |
| 32M (62) | 22.18 | 0.174 (0.8%) | 0.558 | 0.005 |

- **Don't take the price whose mean spend fits the budget:** it loses 1.8-5.4 %CP where level 10 gems are for sale, all of it lumps (all skill gems of a level become worth it at the same G). Take the next price up and spend until the gold is gone ("one price up"). The ten prices are a factor of 1.67 apart, which adds to the lump.
- **The loss is small and concentrated:** median 0.05 %CP, over 0.1 in a third of the cells, over 0.5 in 5%; the worst tenth of cells hold over half of it.
- **Level 10 gems as such are no problem:** 0.05 %CP where both buy the same number (152 cells), 0.15 where neither buys any. `market` and `flat3` lose alike. The damage is where G buys *more* of them than `gems first` (14 cells, 0.80 on average, up to 2.8; 16 cells and 3.2 in `market`): the gems go first and take the gold of better honing. It never bought fewer.
- **Four candidates fix it:** one price up, the fitting price and then the next with what is left ("then"), and the two prices above. Picked by plays under the budget (half to pick, half to score) they lose 0.02 %CP, no more than all ten. "Then" alone is no better than one price up; they fail in different cells.
- **Don't raise the price step by step from the bottom ("rising"):** loses 0.3-0.8. Probably as upgrades given up at a low price are not taken up again.
- **The bound as a warning:** correlation with the loss 0.84. Under 0.2 %CP (127 of 446 cells) the loss was over 0.1 in 4 and 0.16 at most. Over 0.2 it says little: most such cells lose nothing. It needs the plays of every price, so it is no cheaper than trying the four.
- **Luck hardly matters where skill gems are for sale** (0.01 %CP), but is 0.1 of 1.0-1.3 on accounts with every gem at 10 and 1-2M, where a few upgrades are all there is.

**The bracelet stand-in** (user: 200k a try, 1% for +5 %CP, so 4M a 1% CP; real bracelets succeed once only; not simulated but worked out from the same plays, `bracelet` in `summary_bound.py`), all 90 accounts, `flat3`:

| Budget | Adds within the budget, once / any number of times | Loss of the best single price, without / once / any number | Average budget over the hard one, once / any number |
| --- | --- | --- | --- |
| 8M | 0.25 / 0.29 | 0.11 / 0.07 / 0.06 | 0.21 / 0.17 |
| 16M | 0.57 / 0.74 | 0.10 / 0.06 / 0.04 | 0.30 / 0.14 |
| 32M | 0.96 / 1.61 | 0.20 / 0.18 / 0.13 | 0.40 / 0.15 |

- **Its luck is a cost of the hard limit, not of G:** at 32M a single success leaves the budget further below the average one (0.40, against 0.27 with no bracelet), but G loses no more than without it. Any number of successes makes every try worth the same, so luck costs nothing.
- **The price must be high enough to include it:** one price up often stops below 4M and leaves gold it could have used (0.24 and 0.29 lost at 16M and 32M).
- Simplified: the tries are planned around `gems first`, which does not know of them, and the gain between budgets is interpolated.

## Where the time goes

`gems first` with exact gains (the budget code now uses the faster ones below), timed on one Avon node (`results/profile.jsonl`, `summary_profile.py`): 31 scenarios (every second one by play time, and the slowest, `mixed48`), 4 budgets, 2 plays each. The timers are not in the tree: `avon-run/profile/prof.rs` and `patch.py` put them in a copy (under 2% slower, the same plays).

| Share of the time | Plays, 30 scenarios (24.8 s a play) | `mixed48` (476 s) | Setup (395 core-s a scenario) |
| --- | --- | --- | --- |
| End tables of the gem being cut | 73.5% | 95.1% | 76.0% |
| - every layout that could win, for each finished gem (`Pack::holding`, not best only) | 64.0% | 86.5% | 67.3% |
| - the best layout by the packer's additive value | 2.4% | 1.4% | 2.0% |
| - packing each future | 6.3% | 7.1% | 6.1% |
| The cutting DP | 18.5% | 1.3% | 23.4% |
| Price curves (`Deck::cuttings`) | 7.2% | 3.2% | 0.2% |
| Honing decisions, real packings | 0.6% | 0.4% | 0 |

- **A table is 10.6 futures x 309 gains** (of 900 finished gems, the rest skipped as dominated), 0.35 ms a gain; 7 ms in `mixed48`, where far more work goes into layouts close to the best.
- **Most a faster gain can save:** with only the best additive layout left, plays would be 2.8 times as fast, `mixed48` 7.4 and setup 3.1. After that the DP is half of a play.
- **Gems left raw take 26% of the time** (0-66% by scenario), 41% of the gems looked at.
- **Setup costs as much as 16 plays.**

**A faster gain** (`Pack::near_gain`, used by the budget code's end tables; the G framework, `drop_optimum` and the packing of gems really cut stay exact). Measured first gem by gem (`results/rough/`, with its code). The gain of a finished gem taken from the one layout holding it with the best additive value, scored for real against the other side's best, instead of every layout that could win. 186 gems of the 31 scenarios, random prices from 50k to 5M gold per 1% CP, 12 futures each; each way's table is solved and its decisions scored on the exact table:

| Gain | Gain calculations faster, 30 scenarios / `mixed48` | Error of a gain, rms / worst, %CP | Lost by its cuts, mean / worst, %CP a gem |
| --- | --- | --- | --- |
| **Best additive layout, real score** | 20x / 70x | 0.0010 / 0.021 | under 0.000001 / 0.00001 |
| Its upper bound | 19x / 73x | 0.0116 / 0.026 | 0.00001 / 0.0003 |
| Halfway between | 19x / 66x | 0.0058 / 0.013 | 0.000004 / 0.00006 |
| Exact where the two are over 0.002-0.005 apart | 1.0-1.1x | 0.0001-0.0006 / 0.003 | 0 |
| The packer's `tol` at 2e-4 | 15x / 45x | 0.0016 / 0.020 | 0.000001 / 0.00002 |

- **The real score is the one to use:** it never overrates a gem, and no gem changed between worth a tap and not. The bound is far looser than the truth, so falling back on it saves nothing.
- **Whole plays lose nothing measurable:** +0.0016 ± 0.0042 %CP of 2.13 against exact gains (31 scenarios, 4 budgets, 6 plays, same budgets and luck; `results/near/`, `summary_pair.py`). A budget moves by a median 0.001.
- **On one Avon node:** 24.2 → 8.1 s a play, `mixed48` 434 → 59 s, setup 274 → 91 s, all CPU time 3.6 times less. Timed again on the PC (`results/quick/profile_near.jsonl`, `sumall.py`; 30 scenarios / `mixed48`): DP 50 / 9%, packing futures 18 / 54%, curves 20 / 23%, gains 7 / 9%; setup is 71% DP.
- **Another seed for the sampled finishes moves a budget more than the gain does** (median 0.008, rms 0.11), but that is mostly luck left in the plays (next).
- **Compare builds at fixed budgets:** `base` sets them from the tables, so they move with the gain.

**A quick pack** (`Pack::quick` for the futures of an end table, `Pack::with` for the curves): the tangent kept at the real grid's totals, and the best layout by additive value scored for real, with no search for a better one. The real grid is packed exactly. Same 186 gems (`results/quick/`, with its code):

| Futures | Packing a future, 30 scenarios / `mixed48`, ms | Error of a gain, rms / worst, %CP | Gems flipped between cut and raw |
| --- | --- | --- | --- |
| Packed exactly, near gain | 8.3 / 70 | 0.0010 / 0.021 | 0 |
| **Quick pack, near gain** | 2.6 / 21 | 0.0012 / 0.021 | 0 |
| A transformer (0.5M weights, 120k generated grids) | 2.5 for the whole table | 0.25 / 2.2 | 25 |

- **Whole plays lose nothing measurable:** +0.0032 ± 0.0027 %CP of 2.13 against exact packs, +0.0048 ± 0.0050 against exact gains too (as above, 6 plays).
- **On one Avon node:** 8.0 → 6.6 s a play, `mixed48` 58 → 29 s, setup 106 → 97 s, all CPU time 18% less. A stacked gem of the curves takes 0.82 → 0.33 ms, worst error 0.01 %CP, not growing with the stack.
- **Finding the best additive layout is 85% of a quick pack.** Cutting that search short (100k or 10k visits) gives errors of several %CP: a score before the gem that is too low overrates every gem. Starting it from the real grid's layout saves nothing.
- **Don't use the learned table:** its cuts lose 0.0015 %CP a gem, 5% of a gem's worth and about what ignoring the other gems loses (0.0017, on 95 of the gems). Gains jump by up to 1% for one level, which it smooths over. It was still improving slowly after 14 minutes on a laptop GPU.

**12 sampled finishes are enough** (`results/seeds/`, with its `gems.rs`; `summary_seeds.py`): 16 scenarios (the quick ones and the five that had moved most), 4 budgets, 12 plays, 4 seeds each of 12 and 48 finishes.

- **48 against 12: +0.005 ± 0.0045 %CP of 2.27,** for 2.3 times the time (6.8 → 15.7 s a play). Not shown to help; at most about 0.014.
- **The seeds' real spread is small:** sd 0.016 %CP in a scenario at a budget, against 0.043 of luck left in a mean of 12 plays, and not clearly over 0. Only `mixed31` at its smallest budget hints at more (0.18 against 0.14).
- **The luck left is about 0.15 %CP a play (rms), most in a few scenarios** (`mixed31`, `mixed4`, `mixed28`): one scenario at one budget needs far more than 12 plays to show 0.05. Errors across scenarios already count this.

**A faster cutting solver** (`Cutter`; code of the measurements in `results/solver/`: `rec.rs` records every solve and its table, `replay.rs` and `judge.rs` solve them again). The exact one took 67% of a play and 80% of setup (10 scenarios, every third, without `mixed48`), about 60% of it in averaging over the four options drawn (`expect`) and 35% in the rest of the recursion. Now:

- **States by class** (`graph`), with a memo kept for the thread's next solve: about a quarter less time, the same values.
- **Gems of one table and price share a memo** (`Cutter::start`), whatever their rarity and start effects. Only setup has enough of them.
- **`Cutter::near` looks at 128 of the 2,900 draws** of every tap but the first (`expect_some`), put right by the true mean of them all. Only the budget code uses it. 76 recorded solves, its decisions scored exactly:

| Draws looked at | Time of a solve | Its value off by, rms, of a mean 0.033 %CP | Lost by its cuts, of a gem's worth |
| --- | --- | --- | --- |
| All | 157 ms | 0 | 0 |
| **128** | 53 ms | 0.00015 | 0.009% |
| 64 | 41 ms | 0.0003 | 0.025% |
| 16 | 31 ms | 0.0009 | 0.17% |
| None: a normal of the same mean and variance (114 solves) | 36 ms | 0.010, too high by 10% | 0.37% |

- **Whole plays lose nothing measurable:** +0.0037 ± 0.0031 %CP of 2.14 against exact draws, −0.0003 ± 0.0050 with 64 (31 scenarios, 4 budgets, 24 plays, same budgets and luck). 6 plays were too few: 64 draws showed −0.011 ± 0.0085.
- **On one Avon node,** against exact draws with the two changes above: 5.8 → 3.0 s a play, `mixed48` 31 → 23 s, setup 58 → 27 s. Before any of the three: 6.6, 29 and 97 s.
- **Don't bother skipping hopeless gems:** solves worth 0 were 21% of setup's and 7% of the plays', but 4% and 1% of the solver's time, as most are uncommons. Finding them by a cheaper DP with capped cost stacks took 40-85% of the time of solving them.
- **A play hardly repeats a solve** (1% of the time). Plays of one scenario do (43% with 6 plays a budget), which only a cache shared between plays would get.

## Plan

1. Done: the budget in the scorer.
2. Done: the honing policy.
3. Done: gems, and every system in one framework with steps in any order (Steps).
4. **Branching data:** the pilot is done and the gem fault it found is mostly fixed (Branching). Its later states would need branching again with the fixed build: their plays depend on the menu.
5. Shelved: **a learned value function** in place of `Account::worth`, with exact branching over the menu, once the errors left are more than the noise of the data: so far about 0.01 %CP of signal against 0.018 of noise.
6. On hold, ask first: the held-out set (`mixed_held`) once, for whichever policy is final. Prices above 5M for the comparison are not needed (user, 2026-12-16): cells where the top price is best stay left out. Bar, set before it: it beats the best single price by more than two standard errors across scenarios, and no scenario loses more than both 1% and three of its own standard errors.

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
