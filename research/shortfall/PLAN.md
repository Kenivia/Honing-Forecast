# Computing p = P(tradable gold short of budget) quickly — preliminary plan

Status: proposal, nothing built yet (2026-12-09).

## The problem, in the form that matters

- S = sum over upgrades of c_i(X_i): a vector of material totals (7 base rows + juice/book rows).
  The X_i are independent given the free-tap count k, which is already stratified.
- G = sum over materials of g_m(S_m), with g_m = `-gold(used, bands)`.
- p = P(G > 0) (G is already net of owned tradable gold), i.e. `1 - within_budget`.

Three structural facts carry the whole plan:

1. **G is convex in S.** Band prices do not decrease (`ValuationPlan::bands` asserts it), so each g_m is
   convex piecewise linear with at most 3 kinks. So {G <= B} is a convex set, and G equals the largest
   of a few linear functions (one band per material).
2. **G is monotone in every X_i.** More taps never use less of anything, and more free taps never cost
   more. So {G > B} is an upper set of independent coordinates.
3. **A linear functional a·S is a 1-D sum of independent scalars.** For any price vector a, the
   existing exact or coarse lattice gives P(a·S > beta) exactly, per k. The only exception is advanced
   honing, whose (taps, juice, scroll) joint we only have from simulated runs.

The joint distribution was ruled out because it is multi-dimensional. Facts 1–3 avoid it: every exact
computation stays 1-D, and sampling only has to handle the part of G that is not linear.

## What I plan to try, in order

**0. Test bench and ground truth.** Take real payloads from the arena (real3_dev steps, including
advanced honing and free taps) and set budgets so p ranges over 0.5, 0.1, 0.01 and 0.001. Get ground
truth from about 1e7 native LHS runs, and from exact enumeration on the earlier study's small cases
(`Documents/VSC/Monte carlo/Assignment 1/exact.py`). Record what the current 100k LHS gets: its error
and its time, native and wasm.

**1. Deterministic sandwich bounds (no sampling).**
- Lower bound: a supporting hyperplane of the convex set at the design point (the most likely point
  where G = B) gives G >= a·S + b, so p >= P(a·S + b > B). This is the first-order reliability method
  (FORM), except the probability comes from an exact lattice instead of a normal approximation. Taking
  the best of a few hyperplanes (bands near the median, near the design point) tightens it.
- Upper bound: each g_m lies below its chord over [min, max] of S_m, or over a narrower quantile range
  plus that range's tail mass, so p <= P(chord sum > B).
- Measure the gap on the bench. Where every material is clearly in one band, the two bounds meet and p
  is exact. The question is how often real payloads are like that.

**2. Control variates.** Monte Carlo on 1{G > B}, with 1{a·S > beta} as the control, whose mean is
known exactly from step 1. The variance shrinks by a factor of 1 / (1 - rho^2). Use several
hyperplanes as joint controls (regression estimator). This is cheap to add to `gold_samples`: the
same runs, one more dot product each.

**3. Conditional Monte Carlo (Rao–Blackwell).** By fact 2, given every other upgrade, the shortfall
event for the heaviest upgrade j is X_j >= x*, where x* is found by bisection over j's outcomes.
Average P(X_j >= x*) over samples instead of an indicator. The integrand becomes smooth, so try
scrambled Sobol (RQMC) in place of LHS here; smooth integrands are where RQMC gains over LHS. Then
combine with 2.

**4. Only if small p matters: exponential tilting.** Tilt each upgrade's law along the hyperplane
normal a so the mean sits on the boundary, and weight the samples. The earlier study measured about
400x fewer samples than plain MC at p = 0.0017 with an IS proposal built for one threshold. One p is
exactly that case. Known risk: the complement of a convex set can have several dominating points, so
one tilt may miss some. The control variate from 2 covers part of that.

## Not planning to try

- **A multivariate lattice or DP over the material vector.** Too many dimensions.
- **A multivariate saddlepoint, Gaussian copula or CLT over S.** The notes already show the 1-D
  asymptotics failing under pity mass with nothing to flag it, and multi-D is worse.
- **Comonotone advanced honing.** Up to 0.106 off; already ruled out.

## Open risks

- **Advanced honing.** Step 1 needs P(a·(taps, juice, scroll) cost > ...) per advanced upgrade. The
  first version takes it from the cached runs' empirical joint. Making it exact would mean adding a
  scalar to the memoised recursion. Defer that unless the empirical version is a visible error source.
- **Finding the design point.** Minimise rate over {G = B} with the 1-D cumulants. A rough point is
  enough for 1–4, since all of them stay unbiased or valid for any hyperplane. Only their tightness or
  variance depends on it.

## Layout

The prototype is a Rust bin in this folder that depends on `crates/core`, reusing `gold_samples`, the
lattices and `Payload::load_step`. Results go to `research/shortfall/report.md`.
