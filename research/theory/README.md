# Combat power: theory

The combat power (CP) problem stated mathematically, and its proofs in Lean. The aim (user, 2026-12-20): understand the problem fully, then prove bounds on what shortcuts cost, including ones the policy maker uses.

- **`problem.tex`** (and `problem.pdf`, not in git): the statement to read. `latexmk -pdf problem.tex`, then `latexmk -c`.
- **`lean/`**: the same definitions and propositions, checked. Follows the statement: change both together.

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
| `Examples/Attempts.lean` | first example in 3 | The worked example computed exactly; the template for a game system |
| `Examples/Lumps.lean` | second example in 3 | Three big purchases: the best is picked by no price (`never_picked`); what each target costs |
| `Examples/Target.lean` | 6.2 | `Gear`: Proposition 5 used on two pieces, the template for a project in stages. `Lucky`: a failure that sets back, where no fixed set is best |

**Names:** the statement's W(B) is `budget`, V_G is `priced` at `l = 1 / G`, W̄(B) is `IsAverage`, T(τ) is `IsTarget`, N_j is `needAll`. `n` is the most steps allowed; `V_eq_of_rank_le` says that enough steps is the same as no limit.

## What is proved

Everything in `Axioms.lean` is proved; there is no `sorry`.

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
- **Not covered: owned stock,** which makes prices change with use. Measured to matter little in most cases (`../experiments/combat_power_target/README.md`); no bound yet.

The proof of Proposition 1 is our own (`Line.lean`), as there is one constraint and so no need for general linear programming duality. If more constraints ever need it: Mathlib had only Farkas' lemma for closed cones over `ℝ` when checked (2026-12-21), and [madvorak/duality](https://github.com/madvorak/duality) (Apache 2.0) proves it over any ordered field, but for Lean 4.18, so parts would have to be ported.

**What is proved about judging a policy by plays** (`Measuring.lean`; used by `Luck::pick` in `crates/combat_power/src/luck.rs`): take off, at every step, how much better a guess says the result is than the average result.

- **Right on average for any policy and any guess** (`mean_score_of_fair`), if the average is over the chances the result is drawn by. Policy and guess may use all that was seen before; the types leave no way to use luck to come.
- **Wrong averages show in full** (`mean_score`): the mean is off by the sum of their errors.
- **A right guess leaves no luck** (`score_of_knows`); otherwise the variance is that of the guesses' errors, step by step (`noise_eq`).

**What is proved about gems** (`Places.lean`, `Retries.lean`; used by `Cap` in `crates/combat_power/src/astrogems/cap.rs`). Gems are bought without limit, worked on in any order, several at a time, and compete for places; the state has no bound.

- **Fair prices bound everything** (`Finds.priced_le`): give every gem, at every stage of cutting, a price such that no work and nothing for sale is worth more than it costs. If the grid is worth at most `κ` plus the prices of the gems in it, then no policy is worth more than `κ` plus the prices of what is owned. Uncut owned gems are counted by the same prices. `places_le` gives `κ` core by core; `target_ge_prices` turns it into gold for a target.
- **Exact when places are alike** (`alike_places`): then the right way is to cut for the grid as it will be in the end, not as it is: a gem that beats what is there now but not the price of a place is worth nothing, as it will be replaced. Real cores are not alike (willpower, steps in points), so there the bound is a ceiling and not a value: cutting by it alone lost gold in plays (`../combat-power-gate/README.md`).
- **Gems and infusion go first too** (`unsure_first_limit`): Proposition 6 for projects that never have to end. No policy of any length does better, and gems first comes as near as wanted.
- **A search is one step** (`retry_iff`): trying until something comes of it, at the cost of a try over the chance, is judged the same as one try. So code may treat "buy until one helps" as a single action.

## Judging a shortcut

`Shortcuts.lean` turns a fact about one step into a bound on whole plays, for the budget too (use `P.within C B`). Where the existing shortcuts would fit:

| Shortcut in the policy maker | Tool | What would have to be shown |
| --- | --- | --- |
| %CP added up over systems, for a support | `V_close_twoParts`, `loss_of_close` | Done, given a floor on the attack share, the most it moves and the most attack-only systems add |
| %CP added up over systems that share a percentage | `V_close`, `loss_of_close` | Open, see below |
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

## Open: sources that share a percentage (DPS and supports)

Skill gems' base attack and the vambrace's limit breaks add to one attack percentage, and the Chaos Star core "Weapon" adds weapon power as honing does. Each scored as if alone, adding up is too high: for a DPS with every skill gem upgrade on offer bought (median 15.6 %CP), by 0.06 %CP at the median, 0.18 at worst (44 scenarios of `dps.json` with a vambrace); the core up to 0.06 for a support. The exact score has both right, and the hard-budget policy counts what is already bought. What is left is the sum over steps still to come. Section 5.3 of the statement has the inequality; no bound is worked out or proved.

## Adding a game system

Ask first whether it touches health, and whether it adds to a percentage another system adds to. For a target, ask also whether it is in stages and whether a failure can set it back. If it is and none can, give its `Stages` as in `Examples/Target.lean`. Then write its `Project` as in `Examples/Attempts.lean`: states, actions, chances, use of materials. Prove it ends (`Project.Ends`, a number that every action lowers), and all the theorems apply. Work over `ℚ` to compute small cases with `#guard`, which can serve as reference values for the Rust code. Real accounts are far too large for this.

## Working on it

- **Versions are pinned together:** MDPLib's commit, the Mathlib in its `lake-manifest.json`, and `lean-toolchain`. To update, take all three from a newer MDPLib commit, then `lake update`.
- **What MDPLib gives:** finite distributions (`Findist`), expectations, conditional expectations, quantiles, value at risk, over any ordered field. Its decision process part is only histories, with `sorry`s, and has no value function or policies, so those are ours. Check it again before writing anything on risk or histories.
- **Any ordered field `W`:** `ℝ` for theory, `ℚ` to compute. The gain is any function, so a logarithm enters as a table of numbers.
- **Outcomes are finite, states need not be.** Chances of 0 are ignored everywhere (`Reach`, `Legal`), so "with probability 1" means what it says.
- **Sums over `Fin 2` from MDPLib** use another instance than Mathlib's lemmas: `convert Fin.sum_univ_two _` gets past it.
- **`rw` fails on states of `Sum.elim p q`** (types equal only by unfolding): give the term with `exact` and the family of types, as `join_update_inl` does.
