# Wasm contract

How the frontend talks to Rust for the calculator. Scanner operations share the worker file (`Screen scanner/`).

## The boundary

- The frontend imports `crates/wasm/pkg`; Rust changes need `pnpm run wasm`.
- **No generated types**: `PayloadBuilder.ts` hand-mirrors Rust's `Payload`, result types are hand-written or untyped. A rename on either side breaks silently. Rust ignores unknown fields.
- The main thread imports `WasmTypes.ts` and `Overrides.ts` (no side effects), **never `WasmWorker.ts`** (it would pull the wasm into the main bundle).
- Rust hash maps arrive as JS `Map`s.
- The frontend never recomputes a tap: it reads `tap_artisan`, `fail_chances` and `normal_rate` (`Calculator core/Domain model.md`).

## Building the payload

One assembly, in `PayloadBuilder.ts`: `payload_for` (profile plus budgets, chests, prices; plain JSON, hashable), and `states_payload` which adds an optimizer result's states and the user's overrides. `build_payload` (calculator), `snapshot_payload` (Income) and `store_payload` (Choices) are thin users. **Never build it a second way.**

- **Upgrades** get the fed-back state only when the result has one for them and its own `juice_info`. A stored state of `[]` (reset by the user) is sent empty and then cleared to `null`; building writes nothing else to the store.
- **Materials**: a label-keyed map of bound, roster-bound, tradable, plus buy and taxed sell price per unit.
  - Serca gets T4 stock added at `CONVERTS_FROM`'s ratio (`merge_lower_tier`; T4 roster-bound and tradable both become roster-bound), Part 2 from both older tiers (`PART2_SOURCES`). Rust knows nothing of T4.
  - The buy price is the cheaper of buying and converting. The taxed price is the **bundle's** after the 5% fee, floored, divided by size, and never above the buy price.
  - A disabled material is sent with zero prices, no tradable stock and bound stock at `MAX_AMOUNT` (on every page, snapshots too).
  - Tradable gold is sent as owned. Every gold total shown is `metric - tradable_gold`.
- **`plans`**: index 0 is always the all-worthless plan (gross spend). The user's plan is clamped to be non-decreasing across bands here, since Rust asserts it.
- **Chests**: after `process_chests`, keyed by stack; every label must be of the tier (Rust panics). `chest_states` are fed back.
- `dist_plan` (which plan gets a gold distribution) is set only in `start_eval_hist`, so it never enters Income's or Choices' hashes.
- Every advanced upgrade is sent with `double_balls` (`ADV_ALWAYS_DOUBLE_BALLS`).
- `maxroll` overrides are dead code: the UI no longer offers them (`Calculator core/Maxroll rule.md`). `quick` is set only on Choices' options (`Calculator core/Optimizer.md`, "Chained runs").
- `crates/wasm/build.rs` precomputes the advanced-honing distributions of a fresh start with the core's own code, and `add_fresh_adv` puts them in the optimizer's payload.

## What must stay aligned with Rust

- **Material row order**: `ALL_LABELS`, derived from `MATERIAL_TABLE` by tier, sent as `material_labels`. It is the only place the order is declared: a reorder mismatches the tier's cost tables. Part 2 is padded with two non-materials (`RUST_LABELS`).
- **Piece order and counts** (which index is weapon and vambrace).
- **Advanced-honing strategy tables**, duplicated in `Constants.ts` and Rust.
- **Band order**: char bound, roster bound, tradable.
- **Juice ids**: the first two are juices, the rest books or scrolls.

## Workers

- Each character has bundles (`WorkerBundle.ts`, in the runtime store): **optimizer** (debounced; a new run terminates the old, every run a fresh worker), **histogram** (throttled, latest payload wins, never cancelled, worker reused), and **marginal** (shelved: `Calculator core/Marginal value.md`).
- While optimizing, Rust posts messages itself: progress (tops out at 67.67% until the final result) and at times the best state, with an empty `adv_cache` on purpose.
- **Errors**: the worker catches anything an op throws, panics included, and posts `{type: "error"}`; the bundle terminates it and calls back with `null`. Every callback must handle `null`.
- Income and Choices use `OptimizerJobs.ts`: two bundles, workers kept between runs. A hash is queued once, and a finished result is stored into every job with that hash.

## Flow

1. An input change starts the histogram (current state) and, with auto start, the optimizer. Each optimizer message stores the state and runs the histogram again.
2. **The gold distribution is asked only while the optimizer is idle** (the graph keeps the last one, faded).
3. Overrides ("compare with simple strategies") rerun only the histogram, and instructions show its `state_bundle` (`get_relevant_result`).
4. The panel caps progress at 99.99% while the histogram is busy, so 100% means the final gold is shown.
5. **Every gold number shown is the histogram's** (`metric_per_plan`, `Tuning::reference()`). The optimizer's `metric` is from a cheaper evaluator: never compare the two.
6. Leaving the calculator or switching character cancels every worker.

## Saved results

Key: `payload_hash` (`OptimizerJobs.ts`), the stateless payload hashed with `__BUILD_COMMIT__`, so another build misses. A state is saved slim (`CachedState`): only what `states_payload` feeds back; `fed_state` restores it.

- **Calculator**: `optimizer_cache`, the last **final** result. On a hit `start_all_workers` runs one histogram and no optimizer, for every trigger. `Calc.vue`'s watch must include the region's prices and bundles, or a late market fetch leaves the hash on old prices.
- Choices shares `optimizer_cache`; Income keeps its own results.

## Don't try

- Don't tax the per-unit price (`floor(0.95 * unit)`): Blue at 0.1 is not taxed and Red loses 7.3%.
- Don't leave taxed sell above buy: a tradable leftover was then worth more than at market price.
- Don't write `double_balls` or clear reset markers on stored upgrades outside `build_payload`.
- Don't append a "Full" juice override's ids to the tap's: replace them, or an id appears twice.
- Don't ask for the gold distribution on every histogram (runs 5-6x longer). Don't give `start_eval_hist` a parameter: `@change` passes the event in.
- Don't let an op throw unhandled in the worker: a wasm panic never reaches `onerror` and the bundle stays busy.
- Don't queue a hash twice (both ran and one slot never freed), or store a result into only the job that ran (the others re-run).
- Don't let an interim state replace `runtime.adv_cache`.
- Don't post progress from a timer per chain or only with states (jumps and long stalls), nor show 100% when the optimizer returns: the gold lands later.
