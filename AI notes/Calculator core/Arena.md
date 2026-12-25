# Arena

`crates/arena` (`hf-arena`) is the native test harness for `crates/core`, run as `pnpm arena <command>` (`cargo run --release -p hf-arena --`; `--help` lists the commands and their flags). It measures **correctness** (the evaluator against Monte Carlo), **accuracy** (the optimizer's result against the best known) and **speed**, and keeps every result in `research/optimizer/arena.sqlite` (gitignored, deletable; snapshots then need taking again). Dead ends: "Don't try" at the end.

## Variants and snapshots

- **Constants** are `Tuning` fields (`crates/core/src/tuning.rs`). A variant overrides them by name: `current:max_iters=6000,y_value_tol=1e-5`. A new knob needs only a field and a read.
- **Code** is a snapshot: `pnpm arena snap <label>` copies the binary just built to `target/arena/bin/<label>.exe` and stores the commit and the working tree's diff (`git apply` restores it). `current` is the working tree as built.
- **The driver checks a variant's keys against its own `Tuning`**, so it must be a build that knows them. Loop: build, `snap <label>`, run a copy of `target/release/hf-arena.exe` (`target/arena/driver.exe`) so the tree can be rebuilt meanwhile.

## How a run executes

One binary: a driver that loads scenarios, starts one worker process per job (a variant's exe run as `worker`, job JSON on stdin, one JSON line a result) and alone writes the database.

- **Fields added to `Job` or `StepResult` need a serde default**, or old snapshots stop working. The stored state is `StateEssence`, so its JSON field names are API too.
- A panic kills one job, recorded with its stderr as `died`. A state failing `optimizer::lab::check::invalid` is recorded as `invalid state` and is never the best known.
- Jobs go seed by seed, variants taking turns, so `--jobs 1` has no drift between variants and a session stopped early covers every scenario about evenly.
- `run --resume` reuses the latest session with exactly the same arguments; `--first-seed N` adds seeds in a new session. A one-step scenario only needs `--mode cold`.

## The advanced honing table

`research/optimizer/adv_cache.sqlite` (`adv_table.rs`, gitignored) holds advanced-honing distributions between runs: one row per start position with all 361 strategies, computed once (about half a second) and bit-identical to what the core would compute. The worker fills `payload.adv_cache` before a solve. **`AdvMiss` should be 0**; if not, the table's key and `AdvConfig` have come apart. `bench` fills it, `replan` does not. **Delete the file after any change to `compute_adv_dist`**: nothing notices a stale one.

## Scenarios

`research/optimizer/scenarios/*.json`, each `{ "steps": [payload, ...] }`. Folders are not descended: run a generated folder with `--scenarios research/optimizer/scenarios/<set>` or through a set. `pnpm arena dummy` writes the placeholder.

- Each scenario runs **cold** (each step alone) and **chained** (each step handed the step before as `Previous`, `Optimizer.md`), same seeds. **A star** (`meta.star`) hands every step its first step's `Previous`: the Choices page's run without a choice, then its options.
- **Best known is per payload**, hashed from the serialised `Payload` with sorted keys. Editing a payload, or adding or removing a `Payload` field, makes new cases with no history.
- A Serca payload needs the four Serca books among its materials, or `MaterialTable::new` asserts (`python scripts/arena/add_serca_books.py` adds them; each becomes a new case).
- `scenarios/regressions` holds payloads that broke the evaluator: `pnpm arena run --scenarios research/optimizer/scenarios/regressions --mode cold --seeds 3`.

## Generated scenarios

`pnpm arena gen <set> --singles N --chains N --steps N [--sweeps] [--stress] [--chests] [--no-adv] [--weekly N] [--offset N]` (`generate.rs`).

- **A case is a point on the axes of `AXES`** (kept in `meta.axes`). Owned amounts are quantiles read off the evaluator, so **regenerating after an evaluator change gives other payloads**.
- Singles and chains are Sobol points (`--offset` for a disjoint set). **A chain replays a player**: solve, do the upgrade the plan wants next, apply an outcome; other steps are income, a price move, a goal change (`meta.kinds`). Sweeps move one axis around three anchors; stress is every upgrade a character has; `--weekly` writes constant-income chains. A case whose generation panics is left out.

| Folder | Made by |
| --- | --- |
| `explore`, `explore_stress` | generated without `--chests` (command not recorded) |
| `normal` | `gen normal --singles 500 --offset 3000 --no-adv` |
| `weekly` | `gen weekly --weekly 24 --steps 30` |
| `chests` | `gen chests --singles 300 --chains 60 --steps 8 --sweeps --chests --offset 1000`, less sweeps without chests |
| `seeded` | `nh_dev` with `v0`'s seed-0 state in each payload |
| `tiny` | `pnpm arena tiny` |
| `choices`, `income` | `pnpm exec vitest run --config scripts/arena/vitest.export.config.ts`: `tests/income-fixture.json` through the pages' own job builders |
| `b10` | `speed_dev` and `speed_test` at `min_resolution` 10 |
| `real`, `real_income` | `vitest.export_real.config.ts`: real characters from `research/income/scanner analytics`, half at streak 1 |
| `real3` | `vitest.export_real3.config.ts`: every pull, snapshots grouped into families; singles `r3_`, income chains `r3inc_`, family chains `r3seq_`, each at `_s1` and `_s10`; rosters split into `_dev`/`_test`. Rebuild after a new pull |

How each export builds its payloads is in the test file's header. `python research/optimizer/explore_report.py [session] [folder]` and `chest_report.py [session] [--by choice|stacks|kind]` summarise a run by axis or chest shape.

## Sets

`research/optimizer/sets/<name>.txt`: a scenario name a line (`name:4` for its first 4 steps; the first comment says what it is for). Names are found in every folder. `pnpm arena sets` lists them; `--set <name>` works on `run`, `verify`, `carry`, `bench`, `stress`; `pnpm arena define <name> --note ... --kind single --where n=32..41 --where juice_owned=0.4..0.7 --steps 4 --limit 12` writes one and keeps the command in the file.

`pilot` (quick first look), `small`, `quick_dev` (about 380 payloads, 2 minutes a variant and seed at 16 jobs), `opt_dev`/`opt_test`, `real3_*` (the judges since lab iteration 3), `cpu_check` (CPU time at `--jobs 1`), and the regime sets `advanced`, `free_taps`, `juice`, `large`.

## Comparing, carrying over, re-planning

The best known moves whenever a run finds something new, so compare against a frozen snapshot: `python research/optimizer/diff_report.py <sessions> [--base <label>] [--by n|kind|week] [--like text] [--strip text] [--worst 10] [--db file]`. `diff` is signed: a variant's mean over seeds less the baseline's on the same seeds, per payload, as a share of the baseline's flow. `hit`, `x10`, `gap` are against the best known and still move; `spread` and `same` are run-to-run variance.

- `pnpm arena carry [--set chains] [--rows]`: each chain step's best known state carried onto the next (`carry::carried`, the rule of `Plan::carry`), scored against its default and best under `Tuning::reference()`. Needs runs in the database.
- `pnpm arena replan --set replan --paths 30 --every 1`: plays a step to the end many times, re-solving from the carried plan. A re-plan gains `resolved - carried`; a `control` solve that learns nothing measures the optimizer's slack. Rows in table `replan`. Not covered: chests, re-planning inside an advanced upgrade.

## The measurements

- **Correctness** (`verify`): the given state and scrambles simulated and compared per material and in total with the evaluator at `Tuning::reference()`; a row passes within `z` standard errors plus `rel_tol`. `run --mc` checks the first seed's result. A failing row is usually the method, not the simulation: `max_lattice_work=2000000000` answers exactly.
- **Accuracy** (`run`): the gap to the best metric any run reached on the payload, everything re-scored at the reference (`metric_ref`), so a state exploiting the optimizer's approximation does not score. `hit %` is within `--eps` (1e-4). `gross` (leftovers worthless) and `flow` (market value of what the state uses) are stored; gaps are divided by flow (the metric is near zero too often). `pnpm arena rescore` fills these for old runs.
- **Probabilities** (`stress`): every material at some 70 thresholds, for the given state and scrambles 20, 200 and 2000 moves away, against exact convolution, plus `leftover` rows by the metric's own route. Lattice, brute and trivial must be exact. No database. It sees what `verify` cannot.
- **Speed**: thread CPU time around `solve`, plus exact counters (`Probe`). `eval_s` and the rest of `wall_s` split evaluating from deciding; `us_<key>` are `Probe::time` phases. **`ReferenceUs`** is the machine's speed (fixed work, `worker::reference_s`, free of hf-core on purpose and never to be changed, before the first job and every 5 minutes): `cpu_s / ReferenceUs` compares across batches, roughly, on sessions of 10 minutes or more. Keep a plain baseline in each batch anyway.
- **The evaluator alone** (`bench`): `pnpm arena bench [--set name] [--filter text] [--tuning key=value] [--states file] [--out file] [--jobs 1]` evaluates each step's given state, two scrambles and any `--states`; `--out` writes metric, seconds and flow (`python research/optimizer/bench_diff.py before.tsv after.tsv`). Pass `max_memo_size=0` or repeats time the memo. `--solve <seed>` runs whole solves: their metrics before and after a refactor must be identical.

**After any evaluator change**, against the build before: CPU at `--jobs 1` on `pilot` and `stress`; the same search with the memo off; `bench --out` state by state; `stress`; `verify`; a full pass of `explore`.

## The state space

`space.rs`, for `State space.md`; none of it writes the database.

- `pnpm arena tiny [--count 60] [--lone 30] [--lone-taps 20] [--cap 3e6]` writes `scenarios/tiny`: one to three normal upgrades with every plan triable, and lone upgrades with 20 taps left.
- `pnpm arena exhaust --scenarios research/optimizer/scenarios/tiny [--block 10] [--out file.jsonl]`: every plan and free-tap order on the exact metric, against the best streak plan, the annealer and `ascend`. About 10 minutes at block 1.
- `cargo test --release -p hf-arena lone_exact -- --ignored --nocapture` (and `lone_dump`, `lone_moves` with `DUMP_OUT=<file>`): lone upgrades whose best plan is not a streak plan, scored with the evaluator and `monte_carlo::exact_single`.
- `pnpm arena ascend [--set name] [--tuning ...] [--out file.jsonl]`: from each best known state, and from it emptied, each upgrade takes its best plan in turn, of streaks only and of all plans.
- `pnpm arena landscape --filter text --x 0f --y 0b --out file.tsv`: the metric over two streak lengths of each normal upgrade; `python research/optimizer/landscape_plot.py file.tsv out_dir` draws it.

## Looking inside a run

`Probe` (`crates/core/src/probe.rs`, filled only with the `trace` feature): `count(Counter::X)` (add a name to `counters!`), `put`/`put_text` rows at the iteration of the last `at(..)` (tables `trace`, `trace_text`), per-iteration rows only under `if probe.detail()` (`--detail`). `pnpm arena trace <run id> [key]` prints rows as CSV; `pnpm arena compare [variants] [--session N]` a session's tables. Counters and tuning are JSON columns (`json_extract`).

`arena income` (`income.rs`) is the random-income study: `Forecasting/Income variance.md`.

## Traps

- **A seed must repeat exactly**: no global `rand::random_*`, no float sums in hash-map order (`brute.rs` uses fixed hasher seeds). `a_seed_repeats_exactly` guards it.
- **CPU time needs `--jobs 1`** (many workers inflate it about threefold; Windows counts thread time in 15 ms ticks). `--jobs` defaults to half the logical cores.
- **Monte Carlo samples normal honing from the upgrade's own tap distribution**, so it does not check that distribution; it reads the bands and free-tap budget of the given chest state, so `resolve_chests` has its own unit test.
- **Read medians, the 90th percentile and hit rate, not a mean gap over flow**: a few near-zero-flow payloads rule the mean. Where everything is owned the true metric is zero and gaps are noise.

## Don't try

More: `research/optimizer/TRIED.md`, "From the Arena note".

- Don't read a hit rate across days: the best known moves. Compare with a frozen snapshot.
- Don't keep results of generated payloads across an evaluator change: regenerating `explore` moved the owned amounts of two thirds of the singles and sweeps, and everything was run again.
- Don't trust `ReferenceUs` on a session under 5 minutes (only opening readings; one read 2.24 s against about 0.9 s), and don't read it as more than a correction: 8 to 16 jobs slowed solves x1.70, the reading x1.83. Heat and boost move `cpu_s` by 10% or more within a run.
- Don't copy a new driver over the one a run is using.
