# Evaluation pipeline

How a payload becomes a number. For the maths itself read `docs/Saddlepoint Approximation.pdf`; for a flow diagram, `docs/Average Evaluation.md`.

## Entry points

Both are in `crates/wasm/src/lib.rs` and both start by turning the `Payload` into a `StateBundle`.

- **Optimize**: runs the optimizer, re-evaluates the best state, and returns the whole `StateBundle`. While running it posts intermediate best states straight to the page from Rust, so it must run inside a Web Worker.
- **Histogram**: evaluates one fixed state (no search) and returns, keyed by material label, a cumulative distribution of consumption, the chance that each ownership band is enough, and the average gold under every plan in the payload.

The optimizer and the histogram share the same evaluation code, so a change to the evaluator affects both the plan chosen and the numbers shown.

## One evaluation

1. Refresh each upgrade's probability distribution from its `State`.
2. Refresh each upgrade's per-material cost supports.
3. Compute the free-tap outcome probabilities: the chance that exactly the first k upgrades in the free-tap order get skipped.
4. For each material and each free-tap outcome, compute the expected gold for that material, then take the weighted sum.

Step 4 needs, at each price threshold, the probability that total consumption stays below it and a size-biased version of the same quantity. Those two probabilities are the whole computational problem.

## What an evaluation does not redo

The optimizer changes one upgrade and evaluates again, so nearly everything is as it was. Each of these returns what computing again would have, to rounding:

- **Steps 1 and 2 run only for an upgrade whose state hash moved.** The distributions of the state before are kept in `Upgrade::spare` and swapped back when a rejected move returns to it.
- **Step 3 is skipped while the free-tap order and budget are the ones last computed for** (`special_done`).
- **Step 4 is kept per material and free-tap outcome** in `StateBundle::gold_memo` (`material_average_gold`). The key is everything the number depends on: the material, its bands, the evaluator's tuning, and for every upgrade either its state hash (honed) or what a free tap leaves of it (skipped). An upgrade that does not use the material counts as a constant. The honed part is a sum, so the order of the honed upgrades does not change the key. That makes a result depend, at the 1e-8 level, on which order it was first computed under; a seed still repeats exactly. `Tuning::max_memo_size` of 0 turns it off. **Anything new that a material's result depends on has to go into the key.**
- **A support keeps its mean, its cumulants at zero and whether it is evenly spaced** (`Support::summarise`), set wherever its collapsed pairs are.

**Sign**: the metric is a gold *value*. It is usually negative (a cost) and the optimizer maximises it.

## Method selection

`saddlepoint_approximation_wrapper` picks one of, in this order:

- **Trivial**: the threshold is outside the possible range.
- **Lattice** (`core/lattice.rs`): the whole distribution of the sum, exactly, as an array over the lattice it lives on. Used when lattice points times outcomes is within `Tuning::max_lattice_work`, which is mostly juices and books. The metric goes through `lattice_table`, which answers every threshold of a material for every free-tap outcome in one pass: skipping k upgrades leaves the sum of the rest, so the sums are built from the last upgrade backwards, and nothing past the largest threshold is kept. `lattice` is the same for one outcome and is what the wrapper uses.
- **Brute force** (`core/brute.rs`): exact convolution with pruning, for one threshold. Used when the product of the outcome counts is small, or when the threshold is very close to the minimum or maximum, where pruning is effective and the approximation is weak.
- **Saddlepoint** (`core/saddlepoint_approximation.rs`): the Lugannani-Rice formula with the second continuity correction on the sum's lattice, which starts at the minimum and whose span is the gcd of the gaps of the upgrades with more than one outcome. Needs the root of the cumulant function's first derivative, found by `core/root_finder.rs`. `Tuning::root_finder` picks the finder, so a second one is a new enum variant and a match arm. What the thresholds of one material share (range, span, mean, cumulants at zero) is a `Shape`, made once.
- **Edgeworth**: in place of the main formula near the mean, where that is singular. It takes the cumulants at zero, so it needs no root.
- **Conditioning**: when either of the last two is outside [0, 1], or the main formula's slope term (`1 + k4/8 - 5 k3^2/24` at the saddlepoint, plain probabilities only) is not positive, or the root finder finds no root, the sum is split on the outcomes of the upgrade with the most variance and each part goes through the wrapper again. Two levels deep at most, then the value is clamped. Only a NaN there is a panic.
  - No root used to be a panic. A weekly chain of the arena hit it under every optimizer (`test_cases/scenarios/regressions/no_root_week_inc_0022`). Now the Edgeworth value stands in, untrusted, so the split is what answers; nothing is known to reach it since the cause below was fixed.
  - **The cause was `one_cumulant`, not the root finder.** The evenly spaced path counts q from the end the tilt takes the weight off. Tilted hard, the weight sits at the far end, and the mean and variance come out as the difference of two nearly equal numbers: on that payload a juice of 4 upgrades (steps of 20 to 50) with 23 owned, whose biased search ran to theta near -1, where one upgrade's mean came out -2.7e-12 against 3.3e-21 and the biased K' was off by 1 at theta -1 and by 24,000 at -1.4, jumping by 0.08 within 1e-8 of theta. So there was no point with a residual under `y_value_tol`. Now, where the variance keeps fewer than 8 digits, the same sums are taken from the heavy end, each weight its own exponential. That is rare: 120 states of `nh_quick` evaluate to the same bits and as fast as before, and `stress` on it gives the same table.

**The saddlepoint formula is the weak part, not its implementation.** It is asymptotic in the number of comparable upgrades, and the pity tap puts some 15% of an upgrade's probability on its last outcome. With one upgrade outweighing the rest it has been 0.2 off inside [0, 1] with a positive slope term, so nothing flags it, and the optimizer found such a state and was paid 3 million gold of error for it (`test_cases/scenarios/regressions`). The lattice route is what makes that case right; the conditioning only catches what leaves the range. In the stress sweep, which packs its thresholds where the formula is worst, three in ten of the saddlepoint's answers are more than 0.01 off with 2 or 3 upgrades in the sum, one in eight with 4 to 7, and under 1% with 32 or more. Raising `max_lattice_work` trades time for that: 200,000 cost 5% on the `juice` set and a million 60%.

**Its error leans optimistic, and that comes from the pity tap.** What the metric takes of a threshold t is t F(t) - mean F'(t) = E[(t - S)+], the area under the distribution function up to t, so an error in F anywhere below t adds up. With a few upgrades carrying the variance, the formula's F is under the true one through the body of the sum (up to 2 to 5 points) and over it just below where the big upgrades pity: a smooth curve through a distribution that rises early and then jumps by the pity tap's 10 to 15%. So the leftover is short for thresholds from about the 20th to the 70th percentile, and long above. Taking the pity tap out of a test sum made the error 5 to 10 times smaller and of the other sign. Daniels' second order term (Butler, eq. 2.48) removes about half of it with two dominant upgrades and makes it worse with one. Python models of all this were in a session scratchpad (October 2026).

**No other formula fixes it** (October 2026: Butler's book, and a Python model of T4 sums against exact convolution, errors in E[(t - S)+] in standard deviations of the sum). The formula keeps the linear part of its integrand about the saddlepoint and leaves the curvature in an error that only many comparable upgrades make small (Butler 2.3.2). With a few upgrades carrying the variance, the tilted sum at every saddlepoint is a mixture led by one truncated body and its pity atom, which nothing smooth matches. On one dominant upgrade and a few small ones, where LR was 2e-2 off:

- r\* (Butler chapter 8) and a chi-square base matched on the tilted skewness (16.13) were LR to two digits. A base with the dominant upgrade's shape would be discrete, which Butler (exercise 16.11) flags as unworkable.
- Splitting only the largest upgrades' pity atoms off, 2^k sums, halved it: what is left of the upgrade is still most of the variance and not normal.
- The saddlepoint mass function, summed and normalised, was worse than LR.
- Martin's review of saddlepoint methods for credit portfolios (arXiv 1201.0106, 2.6) has the same failure, a large exposure making a step that the formula smooths, and no remedy.

What does work is the law of total probability: the large upgrades exactly, the formula only on the rest, where its asymptotics hold. In the model that was 1e-5 where LR was 1e-2 and the coarse lattice at 16 points 1.5e-4. That is the split below. `conditioned` is the same identity, as a fallback, on every outcome of one upgrade with a root each.

Three alternatives, all off by default, for `scripts/arena/saddle_overnight.py` to decide on. Where the exact lattice is too big, the split is asked first, then the coarse lattice, then the saddlepoint:

- **Coarse lattice** (`Tuning::coarse_cells`, `max_coarse_work`; `Coarse` in `lattice.rs`): where the exact lattice is too big, the sum on a grid of that many points a standard deviation (a whole number of spans where there is a lattice). Each outcome's mass is split between the two grid points around it, which keeps every mean, so t F - mean F' is exactly the leftover of the gridded sum, whose only error is the variance the split adds; half of that times the density is taken off. The plain probability it gives is a difference of leftovers half a step either side, which is only 1e-2 good: the leftover is what it is for. At 64 points the leftover is 1e-6 standard deviations off on average and 6e-5 at worst on `juice`, against 2e-3 and 2e-2 for the saddlepoint. Past `max_coarse_work` multiplications the saddlepoint answers. Its cost is below.
- **The leftover from one saddlepoint** (`Tuning::direct_put`, `leftover` in `saddlepoint_approximation.rs`): E[(x - S)+] = (1/2 pi i) int e^(K(s) - s x) / ((2/span) sinh(span s / 2))^2 ds at a lattice point x, which is 1/s^2 off the lattice. Its pole at 0 is double and has no 1/w part, so it gives (x - mean) Phi(w) + phi(w) [(x - mean)/w - (x - mean)/w^3 + 1/(s_span^2 sqrt K'')], with w and s the plain saddlepoint's and s_span = (2/span) sinh(span s / 2). Between lattice points the leftover is a straight line, so it is taken at the points either side and joined, the second root seeded from the first. Within 0.01 standard deviations of the mean the terms cancel to nothing and the integral of the Edgeworth series stands in, less span^2/12 times the density for the lattice. It is exact for a normal sum, unmoved by a constant added to the sum (the pair is not), half the saddlepoint's error on `juice` and no better where one upgrade dominates. It needs no biased root: 36% fewer cumulant evaluations, 7 to 10% faster. Where it is outside its region, finds no root or gives what no distribution on the range could, the pair answers.
- **The split** (`Tuning::split_share`, `split_neff`, `split_cells`, `split_table`; `Split` in `split.rs`): the upgrades with at least `split_share` of the sum's variance, then the largest until the rest has `split_neff` effective upgrades, go on a grid of `split_cells` points a standard deviation of the rest (no finer than a quarter of that of the sum), as the coarse lattice does. The rest is taken at every grid point d: E[(t - S)+] is the sum of P(D = d) E[(t - d - R)+], P(S <= t) the same, less half the grid's added variance times a normal density. The rest is its Edgeworth series at zero, whose cumulants the supports keep, so no cumulant evaluation and no root. With `split_table` it is instead the one saddlepoint leftover and the Lugannani-Rice probability at x = K'(theta) on a grid of theta, which needs no root either, joined by cubics whose slopes are the next one down (the leftover's is the probability, the probability's the density). Nothing on the grid is the saddlepoint formula; nothing left over, or a grid over `max_coarse_work`, the coarse lattice at `split_cells`.
  - **The rest must not be one or two upgrades.** With `split_share` 0.1 alone the worst on `pilot` were sums of two upgrades whose smaller had just under a tenth of the variance, so the rest was one upgrade and its pity tap, and the series 1.5e-3 off. `split_neff` 2 or 3 fixes that; 8 put nearly every `pilot` sum on the grid whole, which is a coarse lattice.
  - **The table leans optimistic** (-1e-5 to -2e-5 mean signed, against the series' -4e-6 to +2e-5, either way): the rest keeps a little of the formula's own lean. Its worst is a little better, and a call 3 to 4 times slower.
  - With all of its knobs at 0, `base` and `coarse_cells` evaluate to the same bits as before it.

The coarse lattice's work goes with the square of its points: half the square of the total of each upgrade's grid points, whatever the order. Against `max_lattice_work=2e9`, the worst metric as a share of flow, and one evaluation's time without the memo against the default's:

| points | `pilot` worst | time | `juice` worst | time |
| --- | --- | --- | --- | --- |
| default | 1.2e-3 | 1 | 7.8e-4 | 1 |
| 8 | 5.7e-5 | 0.75 | 1.5e-4 | 1.0 |
| 16 | 9.8e-6 | 1.02 | 9.6e-5 | 1.4 |
| 32 | 4.0e-6 | 1.65 | 5.2e-6 | 3.3 |
| 64 | 9.8e-7 | 2.8 | 6.8e-6 | 6.5 |

A whole solve of `juice` took 5 times as long at 32 points and 10 at 64: a move builds every material of the upgrade it changed again, and each free tap outcome on a lattice of its own. Keeping it to sums of fewer than 8 effective upgrades, (sum of variances)^2 / sum of squared variances, saved nothing on `pilot`, where nearly every material the saddlepoint took is under that, and was taken out.

The overnight run (October 2026, 11 sets, `.tmp/saddle_overnight/summary.md` while it lasts) found:

- **Accuracy.** The coarse lattice has no lean on any set. Its worst metric error was 1.5e-4 of flow at 8 points, 1e-4 at 16 and 7e-6 at 32, against the default's 3.2e-3. It was never too big for the default `max_coarse_work`.
- **Cost.** Whole solves took 1.1 to 1.44 times as long at 8 points, 1.3 to 2.3 at 16, 1.7 to 4.8 at 32 and 2.7 to 9.2 at 64.
- **Plans.** The plans each one found were no better under the reference: within 1e-5 of flow on average on `nh_dev`, `weekly_dev`, `juice` and `stress`, with as many payloads better as worse. The lean is shared by the plans the optimizer compares. What it does change is the number reported: the default's own metric of its plan flattered it by up to 2.7e-3 of flow, and at 16 points by 1.6e-5.
- **Monte Carlo.** On `juice`, 10 rows failed with the default and 2 at 16 or 64 points.
- **One saddlepoint.** Solves were 10 to 15% faster and the mean error halved, but the worst error did not improve. On one state (`free_taps` `single_0071_serca_n19:0 given`) it was 3.5e-3 off against the default's 6.5e-4.
- **The reference.** Where the 2e9 "exact" run disagreed with the 512-point reference by up to 1e-4, the exact run had fallen back to the saddlepoint, and 64 points agreed with the reference.

The split under the arena's `stress` command (3 scrambles), the leftover of every call an approximation answered: mean and worst error in standard deviations, and microseconds a call, which builds its grid each time. `s2c8` is `split_share=0.1,split_neff=2`, `s3c16` that with `split_neff=3,split_cells=16`, `s3c16t` that with `split_table=16`.

| set | default | c16 | s2c8 | s3c16 | s3c16t |
| --- | --- | --- | --- | --- | --- |
| `pilot` | 2.2e-3, 2.4e-2, 6 | 3.2e-5, 2.7e-4, 17 | 5.6e-5, 7.2e-4, 14 | 2.7e-5, 4.0e-4, 19 | 3.4e-5, 3.0e-4, 45 |
| `nh_quick` | 2.0e-3, 2.4e-2, 8 | 3.3e-5, 8.4e-4, 21 | 4.7e-5, 1.6e-3, 18 | 2.3e-5, 8.4e-4, 28 | 2.9e-5, 8.4e-4, 69 |
| `large` | 3.1e-4, 1.2e-2, 9 | 3.6e-5, 2.1e-4, 31 | 1.7e-5, 4.9e-4, 15 | 1.5e-5, 2.7e-4, 26 | 1.5e-5, 1.8e-4, 105 |
| `stress` | 2.5e-3, 1.7e-2, 14 | 4.8e-5, 4.2e-4, 26 | 3.3e-5, 4.1e-4, 17 | 2.3e-5, 3.3e-4, 28 | 2.4e-5, 2.5e-4, 118 |

So on real sums it is about the coarse lattice at the same points, better where there are many upgrades (`large`, `stress`), and not the model's ten times: few materials have one large upgrade and many small ones, and with fewer the rest is short of upgrades and goes on the grid.

Round 2 of the overnight run (October 2026, tasks `*_split`) found:

- **Per unit of time it is the coarse lattice.** Its grid is finer than the coarse lattice's at the same `cells` (a standard deviation of the rest, not the sum), so `s2c8` costs about what 8 to 16 coarse points do and lands between them: worst metric 4.4e-5 on `weekly_dev` (c8 7.2e-5, c16 1.5e-5), 1.6e-4 on `nh_dev` (c8 1.5e-4), 3.4e-6 on `advanced` at twice c8's time. It leans optimistic by 1e-6 to 5e-6 of flow on the mean, where the coarse lattice does not lean. Its plain and biased probabilities are worse than the coarse lattice's (7.9e-4 mean at the mean on `juice`, leaning pessimistic) and its worst leftover on `juice` 1.7e-3 against 1.2e-3.
- **Except on many upgrades.** On `stress` one evaluation took 0.46 of the default's time and 0.39 of c16's, at c16's accuracy, and a whole solve 0.76 of the default's. That is mostly the sums with no upgrade over `split_share`: the split declines them and, with `coarse_cells` 0, the saddlepoint answers, which with no dominant upgrade is good (2.5e-5 mean, 2.5e-4 worst). The coarse lattice grids every upgrade of every sum.
- **Solves and plans** are as round 1's: no plan better under the reference by more than noise, own error 1e-7 mean and 1.6e-5 worst at `s3c16`, and Monte Carlo as c16's.
- **The table** bought nothing and cost 3 to 6 times the series in one evaluation, 4.7 times the default in a solve.

`FLOAT_TOL` is smaller than the gap between f64s past about 8 million, so thresholds are compared with `float_tol(value)`. With the bare constant a threshold equal to a reachable total counted as short of it.

The root finder's safeguards are empirical; treat changes there with care. Check a change anywhere on this path with `pnpm arena stress` and `pnpm arena verify` (`Arena.md`).

## The cost of a root

Evaluating the cumulants is the unit of cost: one pass over every outcome of every upgrade. A pair of probabilities took 8 of them and takes about 3.5. All of it is in `root_finder.rs` and `probability_pair`:

- **The biased cumulants are a function of the plain ones** (`KsTuple::biased`), so the finder works on the plain ones and the plain root's cumulants give the biased search its first step for nothing (`Tuning::seed_biased`). The plain probability is computed first for this. A seed that is a hair off can bracket the search away from its root, so one that does not converge is run again unseeded.
- **A last step shorter than `Tuning::taylor_skip` standard deviations is taken on the Taylor series** (`KsTuple::moved`) in place of the evaluation that would only confirm it. At 0.001 the variance read off the series was within 2e-8 of the true one for the plain root and 7e-6 for the biased, over 6 million steps; at 0.01 the biased one was 2e-4 off. Never from cumulants that came off a series themselves.
  - **The limit is on where the series is read, not on the step that was proposed.** The proposed step can be short while the residual is large, and Newton on the series then walks to where the series means nothing and reports a root there. That killed 3 jobs in 7600 before the walk was held to the same limit.
  - What bounds the series is the range, not the standard deviation: 0.1 standard deviations failed on a sum of one bimodal upgrade.
- **The cumulants at zero come from the supports**, not from an evaluation.
- **`one_cumulant` takes its moments in units of outcomes** where the support is evenly spaced: running sums of running sums give the factorial moments of the outcome count with one multiplication an outcome, and the cumulants are scaled by the gap after. The count starts from the light end of the tilt, and from the heavy end where that loses the variance (see "Method selection").
- **An id twice on a tap counts once** (`get_extra_arr`), as its cost always did. Before, the chance counted it twice and such a plan scored far above any real one. No optimizer has made one but an experiment of October 2026.

`taylor_skip=0,seed_biased=false,max_memo_size=0` gives the root finding of before, which is how a doubt about these is settled. What was measured against the code before all of this is in `Arena.md`, "The evaluator before and after its speed-up".

## Where the time goes now

A solve is 2.8 times faster on the `pilot` set and 5.5 times on `stress`. Of what is left, on the explore singles:

- **The advanced honing distributions were 59% of it**, and 75 to 96% of a solve with advanced upgrades: 300 to 1500 cache misses in `compute_adv_dist_wrapper`, 5 to 11 ms each. A miss is now 1 to 2 ms. The cost was copying: every memo hit cloned three vectors and every branch allocated three more. The states' distributions are now written end to end into one buffer, in the same order of additions, so the output is the same to the bit (`dists_are_unchanged`). In the arena no solve has a miss at all (`Arena.md`, "The advanced honing table"). The browser has none for an upgrade not yet started (`Frontend/Wasm contract.md`) and still has them for one in progress, once per start position while the page lives.
  - Sharing one memo between the strategies of a start is another 2 to 3 times, at 60 to 160 MB while it runs.
  - Every start position there is (some 8,400 of them, 361 strategies each) is too much to ship. The two fresh ones with double balls, 722 distributions, are 0.6 MB.
- Of the rest: two fifths cumulant evaluations, an eighth the lattice, and the remainder spread thin over rebuilding supports, the memo's keys, `shape`, brute force and the free-tap probabilities.
- **The annealer itself, outside the evaluator, was 29% of the `pilot` set** and 19% of `explore` (`decide_s`, `Arena.md`), and is 12% of `pilot` now. See `Optimizer.md`, "What a move costs".
- The cumulant loop is bound by its chain of running sums, which a compiler cannot vectorise. Plain sums against a table of powers could be, at more work an outcome in scalar code.
- A pair of probabilities needs two roots because the biased one has its own. A partial expectation read off the plain saddlepoint would need one, and would be a different approximation.

Every function on this path takes a `&mut Probe` and counts which method it used. See `Arena.md`.

## Invariants

These fail silently or panic at a distance, and none is obvious from a single file.

- **Rehash after mutating a state.** Distributions and collapsed supports are cached by the state's hash. Changing a state's contents without updating its hash leaves stale caches in use. Use the provided update methods.
- **Iteration follows free-tap order.** The support iterators walk upgrades in `special_state` order, not array order, and "skip the first k" refers to that order. The upgrade array itself is never reordered.
- **Compute before read.** The free-tap probabilities are read from a cache keyed by the current free-tap order and must have been computed for it first. Every metric does this at its start; a new caller must too.
- **Collapsed supports have no zero-probability entries.** Collapsing merges equal values and drops negligible probabilities; the cumulant code relies on that.
- **Supports are evenly spaced.** All current distributions have a constant gap between values, which the lattice correction assumes. The cumulant fast path checks it (`Support::arithmetic`) and falls back where an outcome in the middle was dropped.
- **Distributions follow the state hash.** Nothing is rebuilt for an upgrade whose supports carry its state's hash, so whatever else a distribution came to depend on would have to move that hash.
- **Plans are precomputed.** `PreparationOutput::bands` holds one band list per plan per material, built once per chest state (`Domain model.md`, "Chests"). The evaluator never recomputes them, so a payload with many plans costs extra evaluations, not extra parsing.
- **A threshold the price does not change at is free.** `one_dimension_average_gold` skips its two saddlepoint evaluations, because they are multiplied by the price gap. `ValuationPlan::bands` already merges such entries wherever merging is sound, so in practice this fires only on the top entry, which has to stay for the base term. See `Domain model.md`.

## Leftovers

`metric_type` exists but only the average-gold metric is live. `success_prob.rs` is a shelved metric, kept because the histogram reuses `one_dimension_prob`. `bound.rs` is an abandoned bounding attempt that now only supplies an initial guess. `helpers.rs` contains helpers from an earlier design.
