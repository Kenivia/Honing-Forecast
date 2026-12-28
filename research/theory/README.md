# Combat power: theory

The combat power (CP) problem stated mathematically, and its proofs in Lean. The aim (user, 2026-12-20): understand the problem fully, then prove bounds on what shortcuts cost, including ones the policy maker uses.

- **`problem.tex`** (and `problem.pdf`, not in git): the statement to read. `latexmk -pdf problem.tex`, then `latexmk -c`.
- **`lean/`**: the same definitions and propositions, checked. Follows the statement: change both together.
- **`pairs.py`**: two made-up systems and a sure one, solved exactly, for what isn't proved about the order.

Current work on the policy is `../combat-power-gate/README.md` (Part 2). Measured Part 1 results and policies are in `../experiments/combat power/README.md`, `../experiments/combat_power_hard_budget/README.md` and `../experiments/combat_power_target/README.md`.

## Decisions (user, 2026-12-20)

- **General and theoretical.** No game mechanics in the statement; it will be applied to new systems too.
- **Pausing a project is allowed.** The code forbids it because it made policies worse with the current algorithm, not because it is worse in theory. To revisit when the problem is simplified down.
- **CP past a target is worth nothing** (user, 2026-12-22): for simplicity, may be revisited.
- **Bound gold is a free stock in every problem,** though the G code treats all gold as ordinary. The G approach is revisited later.
- **Sales are settled at the end** (nothing sold is later bought back): accepted as an approximation.
- **Keep statement and Lean general and in step:** new game systems will be added.
- **The user wants the propositions and proofs to be built on:** bounds on shortcuts, including ones with consequences in the policy maker. Policy theory comes after the statement is fully understood.
- **Use external libraries (MDPLib and the like) where possible,** and leave a hard proof as `sorry` rather than force it.
- **The user has little Lean experience:** explain results in plain words and point at definitions and theorem statements, not tactics.

## Running it

In `lean/`. Needs [elan](https://github.com/leanprover/elan), which fetches the Lean version in `lean-toolchain`.

| Command | What |
| --- | --- |
| `lake exe cache get` | After a fresh clone: Mathlib already built (7.8 GB with everything in `.lake/`, gitignored) |
| `lake build` | Checks everything, the examples' `#guard`s too. Seconds after the first time |
| `lake env lean Axioms.lean` | What each main result rests on; `sorryAx` means unproved |
| `lake env lean <file>` | One scratch file that imports `CPTheory` |

## What is where

| File | Statement | Contents |
| --- | --- | --- |
| `Chance.lean` | | Additions to MDPLib's expectations; `coin` |
| `Process.lean` | 2.3 | Any decision process that ends: the recursion `V`, policies (`Strategy`), `V` is the optimum |
| `Line.lean` | 3 | The geometry behind Proposition 1: one line over finitely many points |
| `Problems.lean` | 2, 3 | `priced`, `budget`, `family`, the average budget; Proposition 1; what following a price loses |
| `Measuring.lean` | 7 | Plays with their luck taken off: right for any policy and any guess (Proposition 7), and the noise that is left |
| `Luck.lean` | 3.2 | Following a price until the gold runs out; what that loses |
| `Independent.lean` | 4 | Two processes side by side; Proposition 2 for them |
| `Materials.lean` | 1.3 | The cost of what was used: increasing, convex |
| `Projects.lean` | 1, 4, 7 | `Project` (a game system's unit), `Setup` (a player's whole problem), Proposition 2 for groups |
| `Shortcuts.lean` | | Bounds on what a simplification costs |
| `Target.lean` | 6.1 | The least mean cost of surely reaching a gain; Proposition 4; missing it at a price, which is an ordinary value |
| `Stages.lean` | 6.2 | `Stages`: projects where luck only changes the cost; Proposition 5 |
| `UnsureFirst.lean` | 6.3 | Those next to projects of any other kind; Proposition 6 |
| `Places.lean` | 8.1 | Things found by luck (gems) that compete for places: `Finds`, and prices that bound what they are worth (Proposition 8) |
| `Retries.lean` | 8.2, 8.3 | Actions tried again without end: exact when places are alike (Proposition 9), Proposition 6 for such projects (Proposition 10) |
| `TwoParts.lean` | 5 | A support's CP: the exact gain, and what adding systems up gets wrong |
| `Foresight.lean` | 9.1 | Luck drawn beforehand; the best play in hindsight, its luck taken off, is under every policy (Proposition 11) |
| `Linked.lean` | 9.4, 8.4 | Parts solved alone, the rest in hindsight (Proposition 14); two groups; gems at fair prices as such a part |
| `Owned.lean` | 9.2, 11.2 | A target with owned stock: a bound at fixed prices, and what planning again can save (Proposition 12); once the stock is used up Proposition 6 holds again (`unsure_first_used_up`) |
| `Shared.lean` | 9.3 | Sources that share a percentage, and a plain sum on top (Proposition 13) |
| `Order.lean` | 11.1, 11.2 | One system finished before the other begins: what that can lose (Proposition 17); what is done in any case may be done first (Proposition 18) |
| `OrderRule.lean` | 11.3 | Which of two goes first where costs curve evenly: the exact costs of both orders, of changing over at will and of neither seeing the other (Proposition 19) |
| `OrderQueue.lean` | 11.3 | Any number of systems with one target in a row (Proposition 20) |
| `Examples/Attempts.lean` | first example in 3 | The worked example computed exactly; the template for a game system |
| `Examples/Lumps.lean` | second example in 3 | Three big purchases: the best is picked by no price (`never_picked`); what each target costs |
| `Examples/Taps.lean` | 10.1 | Honing as the game has it, at any prices: never set back, juice first and then none; a project in stages (Proposition 15) |
| `Examples/Rises.lean` | 10.2 | Infusion as the game has it: when a slot is left (Proposition 16) |
| `Examples/Swap.lean` | 9.2 | Why a material needs one price for all sets: with a price for each the "bound" is over the answer |
| `Examples/Target.lean` | 6.2 | `Gear`: Proposition 5 used on two pieces, the template for a project in stages. `Lucky`: a failure that sets back, where no fixed set is best |

**Names:** the statement's W(B) is `budget`, V_G is `priced` at `l = 1 / G`, W̄(B) is `IsAverage`, T(τ) is `IsTarget`, N_j is `needAll`. `n` is the most steps allowed; `V_eq_of_rank_le` says that enough steps is the same as no limit.

## What is proved

Everything in `Axioms.lean` is proved; there is no `sorry`. What is open: "Known gaps".

**What Proposition 1 says about G:** every average budget has a price at which the priced bound is exact (`average_duality`), and two policies without randomising, both optimal at that price, are enough to reach it (`average_two_policies`). So G loses nothing against a budget on average. Against a hard budget it can lose in two ways:

- **Lumps:** the budget falls between two policies, and what fits it best is optimal at no G, even with no luck at all (user's example, `Examples/Lumps.lean`). Bounded in `Problems.lean` for a policy that is optimal at G and never passes the budget: the loss is at most its mean leftover gold / G (`budget_loss_le_leftover`), and at most the gain of the next step up (`budget_loss_le_next`). The bound also counts what the hard limit costs any policy, so the real loss can be much smaller (1 against 3.2 in the example).
- **Luck:** the cost varies between runs, so bad runs hit the limit and the policy has to stop early. Bounded in `Luck.lean` for the policy followed until a step could pass the budget (`Strategy.cut`), in two ways:
  - `budget_loss_le_unfinished`: leftover gold / G, plus the value still to be had where the gold ran out × the chance of that.
  - `budget_loss_le_overspend`: the lumps term, plus the gold the policy would have overspent × the best rate (%CP per gold) on offer where it ran out. That gold is at most half the standard deviation of the cost if the mean cost is the budget (`overspend_le_spread`), so luck fades with many independent projects (3.8% of the gain at 100 equal ones, 35% at one).

**What the bounds can't do:** both measure against the average budget, so they include what the hard limit costs any policy. Small means G is good enough; large does not mean it is not. Separating the two needs an upper bound on W(B) better than the price bound, or W(B) itself. Also, the policy in the theorem stops for good; the real one can go on to something cheaper, which only helps if that is done well.

**Open (user, 2026-12-21): whether to correct for lumps at all.** To be considered together with luck, now that both are bounded. The user wants the size of the effect and its cost first; a heuristic case by case may be enough. The hard budget is set aside since 2026-12-23. Measured the same day on 90 accounts (`../experiments/combat_power_hard_budget/README.md`, "Following one price"): a well-chosen G loses 0.07-0.17 %CP, 5% of the gain at 1M gold and under 1% from 16M; choosing among four Gs by plays under the budget leaves 0.02. The bound clears few accounts, as most of it is the cost of the limit itself.

**What is proved about a target** (the least mean gold to surely reach a gain):

- **Sure projects are a choice of set** (`cheapest_set`; `Setup.cheapest_set` for a player who owns nothing): if failures never set a stage back and prices don't change with use, the cheapest set by mean cost is the best policy there is, in any order. The set stays the cheapest whatever happens (`cheapest_stays`). The gain is any function of the stages done. The reason: an action lowers what any set still needs by at most what it lowers its own stage, which on average is at most its cost.
- **Projects whose gain is luck go first** (`unsure_first`), then the cheapest set for what is missing, if the sure ones can always finish the job. What is left is a problem of the unsure ones alone (`firstCost`).
- **Prices bound it** as they do the budget (`target_ge_priced`), the loss from following one being at most the overshoot (`target_loss_le_overshoot`). On average the target and the budget are one problem (`average_inverse`).
- **To compute it, let missing cost a lot** (`Process.missing`): a lower bound at any amount, exact at a large one. The bounds of `Shortcuts.lean` apply to it.
- **With owned stock** both hold at fixed prices, which bounds it (next).

The proof of Proposition 1 is our own (`Line.lean`), as there is one constraint and so no need for general linear programming duality. If more constraints ever need it: Mathlib had only Farkas' lemma for closed cones over `ℝ` when checked (2026-12-21), and [madvorak/duality](https://github.com/madvorak/duality) (Apache 2.0) proves it over any ordered field, but for Lean 4.18, so parts would have to be ported.

**What is proved about owned stock** (`Owned.lean`). Count every material at one price from 0 to the market's, for everything, and pay the stock out at it:

- **That is a bound** (`owned_ge_set`, `owned_ge_first`), and what is left at fixed prices is solved by the cheapest set, the unsure projects first.
- **A plan that is best at those prices and never changed loses at most its mean spare** (`owned_loss_le`): bought units at the market price less the price used, unused ones at the price used. For a material used on average as much as is owned that is at most half the spread of its use at the market price (`spare_le_spread`). So planning again only ever saves luck in the use, and less of it the more is done.
- **One price for all sets, or it is no bound** (`Examples/Swap.lean`: 1/2 where the answer is 1/4). `gate.rs` had this wrong until 2026-12-26.

**What is proved about how far from the best** (`Foresight.lean`, used by `crates/combat_power/src/bound.rs`):

- **Luck may be drawn beforehand,** each piece read once in a play: no policy's mean changes (`mean_inWorld`). The scorer relies on this too, where policies meet the same luck.
- **Who knows it all, scored with the luck taken off, is under every policy on average** (`foresight_le`), by any guess. The guess is what `Measuring.lean` takes off already, so the scorer gives a bound as well as a score.
- **Never worse than the price bound, exact with the right guess** (`price_le_play`, `certificate_le_play`).
- **A part that can be solved need not have its luck known** (`linked_le`, `Linked.lean`). Weapon with vambrace and the armour share no stock but fusion, so each is solved with its stock at what it really costs, told any guess of what is to pay after it; what the rest costs over the two guesses in each world is added. Any order of play is covered, changing over between them too. The guesses are tuned like prices (`Linked` in `bound.rs`).
- On exact small cases it leaves 0.1 to 2% where the price bound leaves 3 to 24%, and on whole characters without stock or bought gems 2% (`../combat-power-gate/README.md`, "How far from the best"). In the literature: information relaxation (Brown, Smith and Sun, Operations Research 58, 2010).

**What is proved about the order** in which whole systems are done (section 11; measured on real accounts in `../combat-power-gate/README.md`, "In which order"):

- **An order only decides who sees whose luck.** Seeing more never costs (`blind_le_clumped`, `clumped_le_free`), so A goes before B just if A's luck is worth more to B than B's to A.
- **What is done in any case may be done first,** at the same mean cost, whatever is shared (`sure_first`). So two systems differ only in what is in doubt, and what teaches nothing about the rest can wait.
- **Without owned stock honing and purchases go last,** exactly, whatever stats are shared (Proposition 6). With some, how much is left after honing is luck that the others need to know. Once all of it is used up they go last again (`unsure_first_used_up`).
- **Finishing one system before the next begins loses at most** how far the real cost lies over a line of one price of CP, on average where the two end (`free_le_clumped_add`). So no order matters where CP costs the same everywhere and nothing overshoots the target.
- **"The less random goes last" is false in general:** with equal means and more spread, B first costs 65/32 and A first 57/32 in the example of the statement. Where costs curve evenly the number to compare is luck / (flexibility × (1 + curvature × flexibility)), luck being the variance of the gain, flexibility how much more a system gives per rise of the price (`Pair.goes_first`).
- **How much it is, on 1,500 random pairs** (`python -X utf8 pairs.py apart 1500`, 40 seconds): the better order costs 0.13% more than changing over at will (2.6% at worst), the worse one 0.87% (12.4%). More luck first is right in 80%, more luck by flexibility in 89%; following either costs 0.2%.
- **With three or more systems there is no number to sort by** (`swap_iff`): it depends on what comes after both. Nor is one known in the literature: it is a scheduling problem with a cost in 1/F, and only linear and exponential costs have such a number (Rothkopf and Smith, Operations Research 32, 1984). The planner sorts by luck / flexibility all the same, asked again after every system: on 6,000 made-up worlds of three systems solved exactly that costs 0.10% over the best choice at every step, and trying every order by the formula of Proposition 20 cost twice that, as real costs go in steps (`../combat-power-gate/README.md`, "In which order"). Gittins' and other indices are for the first success, not for sums. The Pandora's box literature ("riskier first") doesn't carry over either.
- **A shared stat** changes how much an order matters, hardly which. Sharing a percentage acts as if CP got 1% dearer for every 1% CP gained; it gets 13 to 20% dearer by itself. At 4 and 8 times what two systems that only add to one percentage do to each other, the best order stayed the same in 95 to 99% of 700 random pairs (`pairs.py shared 700`).

**What the game's own rules give, at any prices:**

- **A failed tap never sets honing back** (`Taps.need_mono`), so Propositions 5, 6 and 12 hold for real pieces (`Piece.stages`), not only for the example `Gear`.
- **Juice on the first taps, then none** (`juice_first`), never any where all the juice of a tap costs more than the tap (`no_juice`). So with none or all of it on a tap, a piece has as many plans as it can have taps, and the game's streaks need one change of setting. Other amounts save 0.03% on average, 1.5% at most (3,000 random prices over all levels).
- **An infusion slot is only left just after a phase or a good roll** (`Rises.go_on`), so for each phase and lines the best policy is one number: the infusions since the phase rose from which going on is right.
- **How far a run can go** (worked out, not in Lean): without juice an upgrade varies by 0.73 to 0.79 of its mean cost and never costs over 2.4 to 2.8 times the mean, at every level.

**What is proved about judging a policy by plays** (`Measuring.lean`; used by `Luck::pick` in `crates/combat_power/src/luck.rs`): take off, at every step, how much better a guess says the result is than the average result.

- **Right on average for any policy and any guess** (`mean_score_of_fair`), if the average is over the chances the result is drawn by. Policy and guess may use all that was seen before; the types leave no way to use luck to come.
- **Wrong averages show in full** (`mean_score`): the mean is off by the sum of their errors.
- **A right guess leaves no luck** (`score_of_knows`); otherwise the variance is that of the guesses' errors, step by step (`noise_eq`).

**What is proved about gems** (`Places.lean`, `Retries.lean`; used by `Cap` in `crates/combat_power/src/astrogems/cap.rs`). Gems are bought without limit, worked on in any order, several at a time, and compete for places; the state has no bound.

- **Fair prices bound everything** (`Finds.priced_le`): give every gem, at every stage of cutting, a price such that no work and nothing for sale is worth more than it costs. If the grid is worth at most `κ` plus the prices of the gems in it, then no policy is worth more than `κ` plus the prices of what is owned. Uncut owned gems are counted by the same prices. `places_le` gives `κ` core by core; `target_ge_prices` turns it into gold for a target.
- **A gain costs at least the cheapest real grid at those prices** (`Finds.solved`, `Finds.used_le` in `Linked.lean`): whole gems in real cores, where the bound above fills places by fractions. Nearer for small gains on weak grids (`least.rs`).
- **Exact when places are alike** (`alike_places`): then the right way is to cut for the grid as it will be in the end, not as it is: a gem that beats what is there now but not the price of a place is worth nothing, as it will be replaced. Real cores are not alike (willpower, steps in points), so there the bound is a ceiling and not a value: cutting by it alone lost gold in plays (`../combat-power-gate/README.md`).
- **Gems and infusion go first too** (`unsure_first_limit`): Proposition 6 for projects that never have to end. No policy of any length does better, and gems first comes as near as wanted.
- **A search is one step** (`retry_iff`): trying until something comes of it, at the cost of a try over the chance, is judged the same as one try. So code may treat "buy until one helps" as a single action.

## Judging a shortcut

`Shortcuts.lean` turns a fact about one step into a bound on whole plays, for the budget too (use `P.within C B`). Where the existing shortcuts would fit:

| Shortcut in the policy maker | Tool | What would have to be shown |
| --- | --- | --- |
| %CP added up over systems, for a support | `V_close_twoParts`, `loss_of_close` | Done, given a floor on the attack share, the most it moves and the most attack-only systems add |
| %CP added up over systems that share a percentage | `sum_log_le`, then `V_close`, `loss_of_close` | Done where nothing takes from the percentage, see below |
| Approximate gains of a gem (`near_gain`, quick packs) | `V_close`, `Rule.greedy_loss` | The most a gain is off by |
| Steps picked by an estimated worth (`Account::worth`) | `Rule.greedy_loss` | The most the estimate is off by |
| Only a few steps on the menu, no pausing, a fixed price inside a gem's cut | `V_le_restrict_add`, `Rule.V_le_add` | That one step so limited loses at most δ |
| Equivalent states merged (the cutting solver's classes) | `V_le_of_sim`, both ways | That each action has a match |
| Following a price under a hard budget | `budget_loss_le_leftover` | That the policy is optimal at the price and never passes the budget |
| The same, stopped when the gold runs out | `budget_loss_le_unfinished`, `budget_loss_le_overspend` | The most still to be had, or the best rate on offer, where the gold can run out |
| A price as an upper bound | `budget_le_priced`, `V_le_of_super` | Nothing: holds at every price |

- **These are worst cases:** the largest error anywhere, times the number of steps. Measured losses are far smaller, so a useful bound will often need a finer version, such as a loss that depends on the state, or one counted only where the policy goes. Adding those is the natural next step.
- **A measured error is not a proved one.** The README figures are averages over samples; a theorem needs the largest error over all states it is used on.
- **Errors in the final score don't grow with the number of steps** (`V_close`); errors in each decision do (`Rule`). So look for bounds on the score first.
- **Pausing** is not stated yet. It needs a process whose state remembers the current project; then no pausing is a `restrict` of it.

## A support's CP (section 5)

- **Systems that only touch attack count as one number,** `g`, the log of all they multiply attack by. Only honing armour and the vambrace also touch health (accessories and bracelets do too, but are not upgrades).
- **On the 30 scenarios of `support.json`,** every honing upgrade on offer done, adding up is too low by (median / worst) 0.005 / 0.019 %CP at `g` = 2%, 0.022 / 0.060 at 5% and 0.079 / 0.160 at 10%. Attack shares there are 0.70 to 0.91, so the condition of at least one half holds.
- **Plays are scored exactly** (`CpModel::total` in `../experiments/combat_power_crate`); only decisions add up. The hard-budget policy takes `s`, and so every worth, anew after each step, which the bound does not use yet: it is for one fixed share.

## Sources that share a percentage, and plain sums

- **A shared percentage** (skill gems and phases on attack %, the infusion lines of all slots, limit breaks): each scored as if alone, adding up is too high, by at most the products of every two shares (`sum_log_le`). Part 1, every skill gem upgrade on offer bought (median 15.6 %CP): 0.06 %CP too high at the median, 0.18 at worst.
- **A plain sum on top** (the Paradise orb, up to 7.8% of CP on the weakest test accounts, and the core "Attack" inside the base attack): adding up is too low, by at most `s (1 - s) g² / 2` (`mix_sum_le`).
- **So a bound that adds up stays one if the target is taken lower by the second** (`sum_for` in `bound.rs`); a plan that adds up is too cheap by the first.
- **Not covered: a source that takes from one percentage and gives to another,** as a roll that trades one kind of line for another. Then adding up can be too low there too: by 0.002 to 0.02 %CP on the median account of Part 2, 0.12 at worst (`bounds sums`, 20,000 random ends an account).

## Known gaps

By what they matter for the policy (`../combat-power-gate/`):

1. **Two groups that don't know of each other** (Proposition 14): what one could do on seeing how the other went is given up. In a small case solved in full (a weapon and an armour piece with stock for some taps) that leaves 0 to 13%. A nearer bound would let the guesses depend on more than the gain, such as the stock left.
2. **Gems: luck that doesn't even out.** The fair prices are means, but a small gain takes only a few gems. Whoever ends with it owns gems of at least its least cost, so buying is a walk along one line, which can be solved: 10 to 15% higher for one fixed target, tried but not built in (`../combat-power-gate/README.md`, "Buying astrogems"). An owned gem may also be used twice.
3. **Which of the unsure projects goes first,** gems or a slot, is proved for evenly curved costs only (Proposition 19), and how much honing on owned stock goes before the rest not at all. Both are left to one rule, luck over flexibility as measured on the player's own systems, which has no bound: 0.10% over the best on average on made-up worlds solved exactly, 25% in the worst of 5,736 (`../combat-power-gate/README.md`, "In which order"). A bound on finishing one system before the next, better than Proposition 17, is missing: that what no way back loses is at most what the second system's luck is worth to the first held in 78% of 1,500 random pairs and was broken by up to 1.2% (`pairs.py apart`).
4. **Rules that skip states** (near sets of lines as one, wide steps of cores) have no bound of their own. Rounding every set down gives what a policy can reach, up what it can't beat; the plan takes means.
5. **A plan is a mean.** Nothing limits a bad run but the most an upgrade can cost, above.
6. **The hard budget** (section 3) has the price bound only. The hindsight bound works there too and was not tried.

## Adding a game system

Ask first whether it touches health, and whether it adds to a percentage another system adds to. For a target, ask also whether it is in stages and whether a failure can set it back. If it is and none can, give its `Stages` as in `Examples/Target.lean`. Then write its `Project` as in `Examples/Attempts.lean`: states, actions, chances, use of materials. Prove it ends (`Project.Ends`, a number that every action lowers), and all the theorems apply. Work over `ℚ` to compute small cases with `#guard`, which can serve as reference values for the Rust code. Real accounts are far too large for this.

## Working on it

- **Versions are pinned together:** MDPLib's commit, the Mathlib in its `lake-manifest.json`, and `lean-toolchain`. To update, take all three from a newer MDPLib commit, then `lake update`.
- **What MDPLib gives:** finite distributions (`Findist`), expectations, conditional expectations, quantiles, value at risk, over any ordered field. Its decision process part is only histories, with `sorry`s, and has no value function or policies, so those are ours. Check it again before writing anything on risk or histories.
- **Any ordered field `W`:** `ℝ` for theory, `ℚ` to compute. The gain is any function, so a logarithm enters as a table of numbers.
- **Outcomes are finite, states need not be.** Chances of 0 are ignored everywhere (`Reach`, `Legal`), so "with probability 1" means what it says.
- **Sums over `Fin 2` from MDPLib** use another instance than Mathlib's lemmas: `convert Fin.sum_univ_two _` gets past it.
- **`rw` fails on states of `Sum.elim p q`** (types equal only by unfolding): give the term with `exact` and the family of types, as `join_update_inl` does.
