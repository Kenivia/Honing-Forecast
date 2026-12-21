# Combat power: theory

The combat power (CP) problem stated mathematically, and its proofs in Lean. The aim (user, 2026-12-20): understand the problem fully, then prove bounds on what shortcuts cost, including ones the policy maker uses.

- **`problem.tex`** (and `problem.pdf`, not in git): the statement to read. `latexmk -pdf problem.tex`, then `latexmk -c`.
- **`lean/`**: the same definitions and propositions, checked. Follows the statement: change both together.

Measured results and the policies themselves are in `../combat power/README.md` and `../combat_power_hard_budget/README.md`.

## Decisions (user, 2026-12-20)

- **General and theoretical.** No game mechanics in the statement; it will be applied to new systems too.
- **Pausing a project is allowed.** The code forbids it because it made policies worse with the current algorithm, not because it is worse in theory. To revisit when the problem is simplified down.
- **Bound gold is a free stock in both problems,** though the G code treats all gold as ordinary. The G approach is revisited later.
- **Sales are settled at the end** (nothing sold is later bought back): accepted as an approximation.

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
| `Problems.lean` | 2, 3 | `priced`, `budget`, `family`, the average budget; Proposition 1 |
| `Independent.lean` | 4 | Two processes side by side; Proposition 2 for them |
| `Materials.lean` | 1.3 | The cost of what was used: increasing, convex |
| `Projects.lean` | 1, 4, 6 | `Project` (a game system's unit), `Setup` (a player's whole problem), Proposition 2 for groups |
| `Shortcuts.lean` | | Bounds on what a simplification costs |
| `TwoParts.lean` | 5 | A support's CP: the exact gain, and what adding systems up gets wrong |
| `Examples/Attempts.lean` | example in 3 | The worked example computed exactly; the template for a game system |

**Names:** the statement's W(B) is `budget`, V_G is `priced` at `l = 1 / G`, W̄(B) is `IsAverage`. `n` is the most steps allowed; `V_eq_of_rank_le` says that enough steps is the same as no limit.

## Proved and not

Proved: everything in `Axioms.lean` except

- **`average_duality`** (`sorry`): the average budget is worth exactly the least of the priced bounds (the equality in Proposition 1). The inequality, which is what a bound needs, is proved (`average_le_priced`).
- **`average_concave`**: proved from it.

Ways to prove `average_duality`:

1. **Directly, probably easiest.** There is one constraint, so no general theory is needed: policies matter only by their point (mean cost, mean gain), finitely many for a given `n` and `s`. Either the best policy without a limit fits the budget (`l = 0`), or two policies on either side of `B` lie on one supporting line, whose slope is `l`.
2. **From a library.** [madvorak/duality](https://github.com/madvorak/duality) proves strong duality of linear programmes over any ordered field, but for Lean 4.18 (ours is 4.37), so it can't be a dependency. Apache 2.0: the parts needed could be ported. Mathlib had no linear programming duality when checked.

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
| A price as an upper bound | `budget_le_priced`, `V_le_of_super` | Nothing: holds at every price |

- **These are worst cases:** the largest error anywhere, times the number of steps. Measured losses are far smaller, so a useful bound will often need a finer version, such as a loss that depends on the state, or one counted only where the policy goes. Adding those is the natural next step.
- **A measured error is not a proved one.** The README figures are averages over samples; a theorem needs the largest error over all states it is used on.
- **Errors in the final score don't grow with the number of steps** (`V_close`); errors in each decision do (`Rule`). So look for bounds on the score first.
- **Pausing** is not stated yet. It needs a process whose state remembers the current project; then no pausing is a `restrict` of it.

## A support's CP (section 5)

- **Systems that only touch attack count as one number,** `g`, the log of all they multiply attack by. Only honing armour and the vambrace also touch health (accessories and bracelets do too, but are not upgrades).
- **On the 30 scenarios of `support.json`,** every honing upgrade on offer done, adding up is too low by (median / worst) 0.005 / 0.019 %CP at `g` = 2%, 0.022 / 0.060 at 5% and 0.079 / 0.160 at 10%. Attack shares there are 0.70 to 0.91, so the condition of at least one half holds.
- **Plays are scored exactly** (`CpModel::total` in `crates/combat_power`); only decisions add up. The hard-budget policy takes `s`, and so every worth, anew after each step, which the bound does not use yet: it is for one fixed share.

## Open: sources that share a percentage (DPS and supports)

Skill gems' base attack and the vambrace's limit breaks add to one attack percentage, and the Chaos Star core "Weapon" adds weapon power as honing does. Each scored as if alone, adding up is too high: for a DPS with every skill gem upgrade on offer bought (median 15.6 %CP), by 0.06 %CP at the median, 0.18 at worst (44 scenarios of `dps.json` with a vambrace); the core up to 0.06 for a support. The exact score has both right, and the hard-budget policy counts what is already bought. What is left is the sum over steps still to come. Section 5.3 of the statement has the inequality; no bound is worked out or proved.

## Adding a game system

Ask first whether it touches health, and whether it adds to a percentage another system adds to. Then write its `Project` as in `Examples/Attempts.lean`: states, actions, chances, use of materials. Prove it ends (`Project.Ends`, a number that every action lowers), and all the theorems apply. Work over `ℚ` to compute small cases with `#guard`, which can serve as reference values for the Rust code. Real accounts are far too large for this.

## Working on it

- **Versions are pinned together:** MDPLib's commit, the Mathlib in its `lake-manifest.json`, and `lean-toolchain`. To update, take all three from a newer MDPLib commit, then `lake update`.
- **What MDPLib gives:** finite distributions (`Findist`), expectations, conditional expectations, quantiles, value at risk, over any ordered field. Its decision process part is only histories, with `sorry`s, and has no value function or policies, so those are ours. Check it again before writing anything on risk or histories.
- **Any ordered field `W`:** `ℝ` for theory, `ℚ` to compute. The gain is any function, so a logarithm enters as a table of numbers.
- **Outcomes are finite, states need not be.** Chances of 0 are ignored everywhere (`Reach`, `Legal`), so "with probability 1" means what it says.
- **Sums over `Fin 2` from MDPLib** use another instance than Mathlib's lemmas: `convert Fin.sum_univ_two _` gets past it.
- **`rw` fails on states of `Sum.elim p q`** (types equal only by unfolding): give the term with `exact` and the family of types, as `join_update_inl` does.
