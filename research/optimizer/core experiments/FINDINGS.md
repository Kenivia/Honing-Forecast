# Evaluator experiments (October 2026)

An archive, not a working tree. Nothing here builds or runs as is: the Rust files are the evaluator as it stood before the cleanup of 16 October 2026, which depend on a crate that has since moved on. Tracked except for `snapshot/`'s code. **Its conclusion on the saddlepoint has since been reversed:** the metric no longer uses one. Current state: `AI notes/Calculator core/Evaluation pipeline.md`.

## What is here

- `snapshot/`: the evaluator files before the cleanup.
  - `split.rs` is the whole of the split (`Tuning::split_share`, `split_neff`, `split_cells`, `split_table`).
  - `saddlepoint_approximation.rs`, `root_finder.rs`, `cumulants.rs` and `average.rs` still have the size-biased Lugannani-Rice pair (`probability_pair`, `KsTuple::biased`, `Tuning::seed_biased`), which was the metric's route where no lattice answers, with `direct_put` off by default.
  - `lattice.rs` has `Lattice::Split` and the shared `grid` helper; `tuning.rs` has every knob; `stress.rs` has the `biased` kind and the split's test.
  - `Evaluation pipeline (before cleanup).md` is the note as it was, every number in it included.
- `saddle_overnight.py`: the driver of the overnight comparison, rounds 1 and 2. It expects `scripts/arena/` next to it and the knobs above, so it no longer runs.
- `overnight_summary.md` and `overnight_results/`: its output (`.tmp/saddle_overnight` at the time). The runs themselves were in `test_cases/saddle_overnight.sqlite`.

## What was decided

- **The metric takes E[(t - S)+] from one saddlepoint** (the "direct" formula below) wherever no lattice answers. It replaced the pair of plain and size-biased Lugannani-Rice probabilities: 10 to 15% faster solves, half the mean error, the same worst error.
- **The optimizer works with that; nothing it reports is judged by it.** The histogram's `metric_per_plan`, the arena's `metric_ref` and the arena's Monte Carlo checks are all `Tuning::reference()`, the coarse lattice at 64 points a standard deviation, which the overnight run found about 1e-6 of flow off on average and 1e-5 at worst, against the saddlepoint's 1e-3 worst.
- The reasoning: the overnight run found that plans chosen under the cheaper evaluator are no worse under the reference (the lean is shared by the plans the optimizer compares), but the number reported for them flattered them by up to 2.7e-3 of flow. So the cheap one is good enough to choose by and not good enough to show.
- **The split was dropped.** Per unit of time it was the coarse lattice, and its table variant bought nothing.
- **The coarse lattice stays**, as the reference (`coarse_cells`) and at 16 points as the direct formula's fallback where it finds no root or gives an impossible value.

## Measured at the cleanup

- `pnpm arena stress --set nh_quick --scrambles 1`, the `leftover` kind on the direct route: mean error 1.1e-3 standard deviations of the sum near the mean (worst 1.3e-2), 3.7e-4 at quantiles (worst 1.9e-2), leaning optimistic (mean signed -1.1e-3 at the mean). Its fallback to a coarse lattice never fired on that set. No panics.
- `pnpm arena run current --set pilot --seeds 1`: the optimizer's own metric (direct) against the reference's of the same state, relative to the metric, 1.4e-5 mean and 8.5e-5 worst over 32 runs.
- `pnpm arena run current --set juice --seeds 1 --mc`: 2 Monte Carlo failures against the reference, as the overnight run had at 16 and 64 points (the old default had 10).

## The notes as they were

What follows is the experimental part of `Evaluation pipeline.md` and `Arena.md` before the cleanup, unchanged. Knob names in it (`direct_put`, `split_*`, `seed_biased`) no longer exist; "the default" means the pair of probabilities.

### From Evaluation pipeline.md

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

### From Arena.md

**The overnight test of the saddlepoint's replacements** (`python scripts/arena/saddle_overnight.py`, see `Evaluation pipeline.md`): stress, one evaluation timed without the memo, whole solves timed one at a time, the plans found by each variant scored under a reference, and Monte Carlo, for the default, `direct_put` and `coarse_cells` 8, 16, 32 and 64 (round 1, done), and four variants of the split (round 2: the per variant tasks, and solves and Monte Carlo of their own named `*_split`, whose plans are compared with round 1's `base`; done). It stops on ctrl-c and carries on when run again; `--list`, `--only text`, `--report`. The driver is a copy, built again by itself only when a variant in the script is newer than it. Results in `.tmp/saddle_overnight` (summary.md), runs in `test_cases/saddle_overnight.sqlite`. **The reference is `coarse_cells=512`**: within 1e-8 of flow of `max_lattice_work=2e9` on `pilot` and 17 times faster, and it answers the 175 upgrade `stress` set, which the exact lattice cannot (2 minutes for its 12 states). The exact one runs on the smaller sets to check it.

