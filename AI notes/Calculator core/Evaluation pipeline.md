# Evaluation pipeline

How a payload becomes a number. Dead ends: "Don't try" at the end.

## Entry points

In `crates/wasm/src/lib.rs` (`optimize_average_wrapper`, `histogram_wrapper`, `marginal_value_wrapper`). All turn the `Payload` into a `StateBundle` with `StateBundle::from_payload` (`payload.rs`): it builds the `PreparationOutput` and each `Upgrade` (`parser.rs`), keeps only the advanced cache entries some upgrade starts from (`kept_adv_cache`), replaces a free-tap order or chest state that does not fit with the default, sets `tuning.quick` and applies the chest states. `dist_plan` and `maxroll` are left to the caller. Tests load a scenario step with `Payload::load_step`.

- **Optimize**: runs the optimizer, re-evaluates the best state, returns the whole `StateBundle`. It posts intermediate states to the page from Rust, so it must run inside a Web Worker.
- **Histogram**: evaluates one fixed state and returns, per material, a cumulative distribution of consumption, the chance that each ownership band is enough, and the average gold under every plan in the payload. With `dist_plan` set, also the gold distribution of that plan ("The gold distribution").
- **Marginal value** (`ui/marginal.rs`): shelved (`Calculator core/Marginal value.md`).

The optimizer and the histogram share the evaluation code, so an evaluator change affects both the plan chosen and the numbers shown.

**Part 2** (tier 2) has no evaluator path of its own: normal honing with a different constants table (`Domain model.md`). With no free taps there is one free-tap outcome (k = 0); with no books some juice pools are empty. Honing in streaks has no model beyond the streak length (`min_resolution`, `Optimizer.md`). `part2_costs_are_known` (arena worker tests) checks tier 2 against a DP worked out apart.

## One evaluation

1. Refresh each upgrade's probability distribution from its `State`.
2. Refresh each upgrade's per-material cost supports.
3. Compute the free-tap outcome probabilities: the chance that exactly the first k upgrades in the free-tap order get skipped. There is always at least one outcome (k = 0, certain where no upgrade can be free tapped, including when there are no upgrades), so with nothing to hone the metric is what is owned, not 0.
4. For each material and each free-tap outcome, compute the expected gold for that material, then take the weighted sum.

**The outcomes step 4 walks are cut where the weights are read** (`skip_weights`, `special.rs`). `special_cache` keeps every chance as the DP gave it. An outcome under `Tuning::special_tol * (1 - p_max)` (never under `SPECIAL_FLOOR`) is cut and its chance goes to the nearest outcome kept, so the weights sum to 1. The factor is there because where free taps cover nearly everything, the rare outcomes are the cost. A memo result is per outcome, so the key needs nothing for the cut. The same list gives the `reach` of order moves, `shadow_prices` and `Response::of`. `SPECIAL_TOL` is only for the ends of the graphs.

Step 4 needs, at each price threshold t, the expected leftover E[(t - S)+] = t F(t) - mean F'(t), where F' is the size-biased distribution function. That is the whole computational problem. The histogram also needs F(t) alone.

## What an evaluation does not redo

The optimizer changes one upgrade and evaluates again. Each of these returns what computing again would, to rounding:

- **Steps 1 and 2 run only for an upgrade whose state hash moved.** The previous state's distributions are kept in `Upgrade::spare` and swapped back when a rejected move returns to it. **Anything computed from the state (including the UI's `tap_artisan`) must be in `Spare`**, or it goes stale after a rejected move.
- **Step 3 is skipped while the free-tap order and budget are unchanged** (`special_done`).
- **Step 4 is kept per material and free-tap outcome** in `StateBundle::gold_memo` (`material_average_gold`). The key is everything the number depends on: material, bands, evaluator tuning, the shared coarse step, and for every upgrade its state hash (honed) or what a free tap leaves of it (skipped). Upgrades not using the material count as constant; the honed order does not change the key, so a result depends at rounding level on which order it was first computed under (a seed still repeats exactly). `max_memo_size` 0 turns it off. **Anything new a material's result depends on has to go into the key.** Keys are aHash (`mix_hash`); a hand-rolled mixer collided often enough to move solves. To check the memo, recompute each evaluation with an empty one: they agree to 1e-14.
- **A support keeps its mean, cumulants at zero and whether it is evenly spaced** (`Support::summarise`), set wherever its collapsed pairs are.
- **Advanced honing distributions** come from a memoised recursion (`compute_adv_dist_wrapper`, one shared buffer; bit-identical to computing each alone, `dists_are_unchanged`). The arena reads them from a table on disk (`Arena.md`), the browser from one built into the wasm for upgrades not yet started (`Frontend/Wasm contract.md`), otherwise they are computed once per start position while the page lives.

**Sign**: the metric is a gold *value*, usually negative (a cost), and the optimizer maximises it.

## Method selection

Code in `crates/core/src/eval`: the metric (`average.rs`), memo keys and step pass (`memo.rs`), free-tap outcomes (`special.rs`), plain probability (`success_prob.rs`), brute force (`brute.rs`), `shape.rs` (what a material's thresholds share: range, span, mean, cumulants at zero, made once), `common.rs`; `lattice/` (`mod.rs` entry points, `exact.rs`, `coarse.rs`, `step.rs`) and `saddlepoint/` (`mod.rs` formula and method choice, `root_finder.rs`, `cumulants.rs`, `bound.rs`) serve both. Support accessors are in `honing_utils/unified_utils.rs`.

**The metric** (`one_dimension_average_gold`), per material and free-tap outcome, in this order:

- **Exact lattice** (`lattice_table` / `exact_table`): the whole distribution of the sum as an array over its lattice, when points times outcomes is within `max_lattice_work` (mostly juices and books). One pass answers every threshold for every free-tap outcome: sums are built from the last upgrade backwards (skipping k upgrades leaves the sum of the rest) and nothing past the largest threshold is kept. The size check is on the whole range. A threshold at or past the top of the sum is answered (1, 1) outright, here and in the coarse lattice.
- **Coarse lattice** (`Coarse`, `coarse_table`; `coarse_cells`, `max_coarse_work`): where the exact one is too big, a grid of that many points a standard deviation (a whole number of spans where there is a lattice). Each outcome's mass is split between the two grid points around it, which keeps every mean, so t F - mean F' is exactly the leftover of the gridded sum; the only error is the variance the split adds, half of which times the density is taken off. Its plain probability is too coarse and is never used as one. Work goes with the square of the points. **It is most of a large solve.**
  - **`coarse_shared`** (on; off in `Tuning::reference`, so stored reference scores still compare): every outcome's from one pass backwards, on the finest of their steps (within 1.15 of each other). The step is taken over every outcome the coarse lattice would answer, **memo hits included**, and goes into the memo key: taken over misses only, results depended on what the memo held. It comes out of `memo_sums`' pass over the upgrades (`StepScan`; `shared_steps` with the memo off).
  - **`coarse_cache`** (on with `coarse_shared`; off in the reference): steps on a ladder of eighth powers of two so they hold between evaluations, and each upgrade's cells kept by upgrade, state, material and step in `StateBundle::coarse_memo` (a clone starts without it). Only `optimizer_average_gold_metric` passes it down (`lattice_table_with`); responses, shadow prices and the UI get the same numbers without.
  - **Without a payload:** `Coarse::sum` takes plain lists of (use, chance) and `left_over` gives the mean left over and the chance that so much is enough. `hf-cp` (combat power) scores honing with it, so a change here moves its plans too.
- **Edgeworth leftover** (`leftover`, `average.rs`): the trivial answer off the range, else the integral of the Edgeworth series with a lattice correction, no lower than any distribution of that mean allows. Last resort if the coarse lattice fails (no known case).

**The metric has no saddlepoint in it** ("Don't try").

**The plain probability** (`saddlepoint_approximation_wrapper`: histogram graphs and chances, `stress`), in this order:

- **Trivial**: threshold outside the range.
- **Exact lattice** (`lattice`), for one outcome. No coarse lattice here, whatever the tuning.
- **Saddlepoint** (`saddlepoint_approximation`): Lugannani-Rice with the second continuity correction on the sum's lattice (starts at the minimum, span = gcd of the gaps of upgrades with more than one outcome). The root of K' comes from `root_finder.rs`; `Tuning::root_finder` picks the finder. Used where the product of outcome counts is past `max_brute_size` and the threshold is not near either end.
- **Edgeworth**: in place of the main formula near the mean, where it is singular (no root needed).
- **Conditioning**: if either is outside [0, 1], the slope term (`1 + k4/8 - 5 k3^2/24`) is not positive, or no root is found, the sum is split on the outcomes of the highest-variance upgrade and each part goes through again, at most `MAX_CONDITION_DEPTH` (2), then clamped. Only a NaN there panics.
- **Brute force** (`brute.rs`): exact pruned convolution for one threshold, where the sum is small or the threshold near an end.

**The approximations are the weak part, not their implementation.** They are asymptotic in the number of comparable upgrades, and the pity tap puts much of an upgrade's probability on its last outcome, so with one upgrade outweighing the rest a probability can be badly off, leaning optimistic, with nothing to flag it. The lattices make that case right.

**The optimizer and what is reported use different tunings.** The optimizer uses the default. Every number a person or the arena judges by is `Tuning::reference()` (a finer coarse lattice, `special_tol` at the floor): the histogram's `metric_per_plan` (`ui/histogram.rs` swaps the tuning around `ui_average_gold_metric` only, so graphs and chances are the plain probability either way), the arena's `metric_ref` and Monte Carlo checks.

`FLOAT_TOL` is smaller than the gap between large f64s, so compare thresholds with `float_tol(value)`; with the bare constant a threshold equal to a reachable total counts as short of it.

The root finder's safeguards are empirical; treat changes with care. Check any change on this path with `pnpm arena stress` and `pnpm arena verify` (`Arena.md`).

## The cost of a root

Evaluating the cumulants (one pass over every outcome of every upgrade) is the unit of cost, and only the plain probability takes roots. In `root_finder.rs` and `cumulants.rs`:

- **A last step shorter than `taylor_skip` standard deviations is taken on the Taylor series** (`KsTuple::moved`) instead of a confirming evaluation, never from cumulants that came off a series. **The limit is on where the series is read, not the proposed step** (a short step with a large residual would walk Newton to a false root), and what bounds the series is the range, not the standard deviation.
- **The cumulants at zero come from the supports.**
- **`one_cumulant` takes moments in units of outcomes** where the support is evenly spaced (running sums of running sums), counting from the light end of the tilt. Where that keeps too few digits of the variance (tilted hard, mean and variance nearly equal), it sums from the heavy end.
- **An id twice on a tap counts once** (`get_extra_arr`), in the chance as in the cost.

`taylor_skip=0,max_memo_size=0` gives the plain root finding, to settle any doubt. Every function here takes a `&mut Probe` and counts which method it used.

## Invariants

These fail silently or panic at a distance.

- **Rehash after mutating a state.** Distributions and collapsed supports are cached by the state's hash; use the provided update methods. Whatever else a distribution came to depend on would have to move that hash.
- **Iteration follows free-tap order.** The support iterators walk upgrades in `special_state` order and "skip the first k" refers to it. The upgrade array is never reordered.
- **Compute before read.** Free-tap probabilities are cached per order and must be computed for the current one first; every metric does, a new caller must too.
- **Collapsed supports have no zero-probability entries** (equal values merged, negligible dropped); the cumulant code relies on it.
- **Supports are evenly spaced** (constant gap), which the lattice correction assumes. The cumulant fast path checks (`Support::arithmetic`) and falls back where a middle outcome was dropped.
- **Plans are precomputed**: `PreparationOutput::bands` holds one band list per plan per material, rebuilt only with the chest state (`Domain model.md`), so extra plans cost extra evaluations, not parsing.
- **A threshold the price does not change at is free**: its leftover evaluation is skipped. In practice only the top entry (`Domain model.md`).

## The gold distribution

`gold_distribution` (`ui/gold_dist.rs`) gives the distribution of the gold one plan spends. **The metric's methods cannot**: the mean splits into one 1-D problem per material by linearity, but the spend needs the joint of every material's total, which move together. So it is sampled (`GOLD_SAMPLES` runs):

- **A run uses the evaluator's own supports**: free-tap outcome k from `special_probs()`, the first k upgrades in the order at `access_min(true)`, a normal outcome indexing `cost_dist[row].support`; `gold` (`honing_utils/materials.rs`) is the function the metric takes the mean of.
- **Free-tap outcome and normal taps are stratified** (`tap_map_generator`).
- **Advanced honing is played out** (`advanced_honing/sim.rs`): the evaluator keeps only marginals and the joint matters. Runs per strategy are cached for the worker's life (`ADV_RUNS`), own seed, shuffled per use.
- **The ends are deterministic**, as on the material graphs: luckiest is the most free taps and each upgrade's first live outcome, pity the fewest and last. Their odds are log10 (a product over a hundred upgrades underflows) and the larger of that one run's chance and the sampled fraction, since many runs can spend the same as an end (0 gold).
- **Seeded** (`SmallRng`, 0).
- **Net of the tradable gold owned**, like the metric (`Domain model.md`). `within_budget` is the sampled chance the net spend is at most 0; the frontend shifts the curve by `tradable_gold` to show it gross.

It costs several times a histogram, so the frontend asks only for a final state (`Frontend/Wasm contract.md`). `gold_distribution_matches_monte_carlo` (arena) checks its mean against the metric and its curve against `monte_carlo::simulate`.

## Leftovers

`StateBundle::evaluate` is the one metric; the payload's `metric_type` is unread, kept only because arena step hashes include it. `success_prob.rs` is a shelved metric, kept because the histogram reuses `one_dimension_prob`. `bound.rs` is an abandoned bounding attempt that now only supplies the root finder's initial guess. `helpers.rs` holds only `my_dbg!`.

## Don't try

More, with numbers: `research/optimizer/TRIED.md`, "From the Evaluation pipeline note".

- Don't put a saddlepoint back in the metric: its error leans optimistic and differs by state, so the optimizer prefers misjudged states (worst 3.5e-3 of flow, against the coarse lattice's 1.5e-4).
- Don't work out the shared coarse step apart from `memo_sums`' pass: every other way tried added 1.0 to 3.3 µs to a 20.6 µs evaluation.
- Don't make the free-tap cut flat at 1e-4, folded or not: errors reach 1.2e-2 of flow where free taps cover nearly everything. `tol * (1 - p_max)`, folded, stays at 1.8e-5.
- Don't sum lattice masses up to a threshold at or past the top: rounding gave a fraction of a gold per material at a threshold of a billion, shown as a gain from spending nothing.
- Don't treat "no root" as the root finder's fault: it was `one_cumulant` losing the variance when tilted hard (K' off by 24,000). Regression: `research/optimizer/scenarios/regressions/no_root_week_inc_0022`.
- Don't clone distributions on advanced memo hits or allocate per branch: that was 59% of a solve (75 to 96% with advanced upgrades).
- Don't take an advanced upgrade's taps, juice and scroll at one shared quantile for the gold distribution: up to 0.106 off the CDF on grace-scroll strategies.
- Don't use plain chances for the pity odds: the luckiest underflows to 0 on 96 upgrades.
