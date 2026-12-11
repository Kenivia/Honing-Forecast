# Combat power target: research

Proofs of concept for "reach combat power (CP) X". Nothing here is a working model.

Earlier research (CP law, ark grid, astrogems, loseii) is in `ignored/astrogem/FINDINGS.md`; it moves here later.

## Framing (decided with the user, 2026-12-09)

- **The user gives a gold budget and a CP target.** We show the chance of reaching the target within the budget, and maximise that chance. CP is a hard gate, so the chance is the right objective; a mean-gold objective cannot express "0.1% short fails as badly as 10%".
- **Each system gets a suggestion with a frozen plan inside it**, and its cost and reward are modelled under that plan. Examples: a block of honing upgrades; cut these astrogems or leave them; buy core exchange boxes.
- **No shadow prices.** They failed as the optimizer's guide, so honing blocks are costed by the full pipeline, never by per-material marginal prices.
- **The cost distribution is the Monte Carlo `gold_samples`** (`crates/core/src/ui/gold_dist.rs`). The user may later look at doing it without sampling.
- **Bracelets are out of scope**: they are removed in Part 2.
- **Reframed later on 2026-12-09: maximise mean CP gain within budget B.** The answer is an ordered list of items (name not settled; "step" suggested): a honing upgrade, a sub-system upgrade, each with its own instructions (juice these taps; aim for this roll). The plan is frozen: it does not change with how earlier steps went. The two PoCs below predate this and score the chance of a target.

## Files

| Path | What |
| --- | --- |
| `game_data.json` | Client tables a CP model needs (`scripts/game_files/combat_power.py`) |
| `honing_poc/` | Honing-only proof of concept: `src/main.rs` (its own cargo workspace on `hf-core`), `poc.py`, `results/` (gitignored) |
| `crates/core/src/combat_power/`, `crates/core/examples/cp_order.rs` | Prescribed-order proof of concept; `poc.py order-input` writes its input |
| `frozen_dp/` | Exact adaptive DPs against frozen plans, for mean CP within a budget and for least mean gold: `src/main.rs`, `src/bin/owned.rs`, `prep.py`, `results/` (gitignored) |
| `gem_pack/` | Ark grid packers compared in CP: Airplaner's branch and bound, a loseii-style greedy, brute force; the exact one-gem cutting DP (`src/cut.rs`) the two-gem joint (`src/cut/two.rs`, `two_summary.py`) and lookahead candidates plus a paired simulator (`src/cut/two/look.rs`, `look_summary.py`; making it cheap in `src/cut/two/look/fast.rs`, `fast_summary.py`); an exact incremental packer (`src/pack.rs`); `results/` (gitignored) |

## Honing-only proof of concept

`honing_poc/`. Run `cargo build --release` there, then `python poc.py run` (about 5 minutes) and `python poc.py report`.

- **Character.** Kenicards from `tests/V14 config.json`: Serca, +19 on all six pieces, CP 4576.06 (read in game).
  - Owned materials: bound, roster-bound and tradable.
  - Bound gold: 380k.
  - Free taps: 390 Serca special leaps.
  - NAE prices from the save.
- **Gold is cash.** Materials bought beyond what is owned, plus the gold fee, under plan [Worthless ×3]. Tradable gold is left out; it is the budget.
- **CP from honing.** Today's route, not Part 2's:
  - Honing level n gives item level 1675 + 5n, which gives that piece's weapon power or main stat (client `ItemLevelOption`).
  - Base attack = √(main stat · weapon power / 6) · (1 + bonus%). This is checked against Paroxysmal's lostark.bible page to 5 digits.
  - So ln CP moves by ½ Δln(main stat total) + ½ Δln(weapon power total).
  - The parts of the totals that honing does not give (main stat 219k, weapon power 50k) come from Paroxysmal's page. They are a stand-in for Kenicards' own.
- **Sets.** Weapon +19..+25, times armour levels +19..+25 (3,234 sets). Armour levels are non-increasing in each piece's main stat per level: gloves > shoulders > helmet > pants > chest.
  - This loses nothing, because armour pieces share cost tables and here all start at +19. Moving a level from a weaker piece to a stronger one keeps the cost the same and raises CP.
  - Each set is solved by the site's optimizer for mean cash, then sampled 100k times.
- **Chance of reaching X within B** = the best, over sets reaching X, of P(the set's cash spend ≤ B).

### Results (`honing_poc/results/report.md`)

- **The cheapest-on-average set is usually also the best-chance set.** In 8 targets × 6 budgets it differs in 10 of 48 cells.
  - Where it differs, the best-chance set gains 0.6–4.8 points of chance.
  - In budget terms: at 90–99% confidence it saves 0.2–1.3M gold, up to 11% (targets 4750, 4800, 5000).
- **The differences go the way theory predicts.**
  - With a generous budget, the best set spreads levels over armour instead of the weapon. More, smaller upgrades give a narrower total cost: for 4750, W21 + more armour beats W22.
  - With a budget far below the mean, it gambles on the weapon (W24 at 4850 and 4900).
- **How much budget a confidence level needs.** 90% needs about 1.25–1.35× the mean for large sets and up to 2.7× for small ones. Small sets are skewed: owned materials and free taps often cover them outright.

### Caveats

- **Fixed sets only.** A player who re-plans after bad luck does at least as well, so the chances are lower bounds.
- **Each set's frozen plan is the mean-optimal one.** The plan that maximises the chance within a set may differ; how much is not measured.
- **Noise.** Chances come from 100k samples per set (standard error about 0.1 point), and the optimizer is a seeded search. Gaps under about half a point between sets are noise.
- **Today's tables.** Today's honing tables and CP route stand in for Part 2, where honing moves to slots (`AI notes/Part 2 update.md`, gap 10).

## Prescribed-order proof of concept

This flips the question. The budget is fixed, so the CP reached is what's random.

- **The order.** A prescribed honing order (for example W20 G20 G21 S20 …) is followed until the cash spent passes the budget. An upgrade the budget runs out during gives nothing, and the order stops there.
- **What comes out.** A distribution of the CP reached. It can be scored by mean CP, by the chance of reaching a target, or by expected shortfall below the target.
- **Plans inside the order.** Juice plans are frozen from one optimizer run over every upgrade in reach: here 36 upgrades, +20..+25 on six pieces, solved in under a second.
- **Special leaps** go to the order's upgrades from the front until they run out, as in the core's free tap model.
- **Code.**
  - `crates/core/src/combat_power/`: `CpModel` and `order.rs`.
  - `order.rs` holds the sampler, which shares each upgrade's random draws across orders so that orders are compared on the same luck.
  - It also holds a greedy start order (CP per market-price gold) and a local search that moves one upgrade at a time.
- **Running it.** Run `python poc.py order-input`, then `cargo run --release -p hf-core --example cp_order -- "research/combat power/honing_poc/results/order_input.json"`.
  - Searches use 20k samples, and the reported scores use 50k held-out ones.
  - All five cases take about 45 s.

### Results (`honing_poc/results/order_run.txt`)

Cases are cells of the fixed-set report.

| budget, target | greedy | mean-opt | chance-opt | shortfall-opt | best fixed set first | best set, fixed-set PoC |
| --- | --- | --- | --- | --- | --- | --- |
| 2.42M, 4700 | 24.2% | 51.5% | 52.3% | 51.5% | 53.8% | 54.1% |
| 4.94M, 4750 | 52.5% | 40.2% | 52.9% | 45.7% | 52.9% | 53.2% |
| 7.42M, 4750 | 81.9% | 78.0% | 81.9% | 85.0% | 87.1% | 87.2% |
| 10.41M, 4850 | 52.1% | 49.1% | 52.1% | 34.9% | 52.1% | 52.2% |
| 23.84M, 5000 | 46.7% | 46.6% | 51.9% | 45.2% | 52.1% | 52.0% |

Every cell is P(CP ≥ target). The full output also has mean CP, expected shortfall and the 5th, 50th and 95th percentiles.

- **Frozen plans from one solve over every upgrade are fine.** An order that hones the best fixed set first matches that set's chance from the fixed-set PoC to within 0.3 points.
  - So one optimizer run can serve every order and budget.
  - After that, scoring an order is pure sampling: milliseconds at 20k samples.
- **The objective matters.** The order that's best for mean CP can cost 13 points of chance (4.94M: 40% against 53%).
  - Shortfall sits between the two.
  - Mean CP moves by under 10 CP across all these orders, while the chance moves a lot. The probability metric is where the choice of order shows.
- **The local search is the weak part.**
  - At 7.42M it stops at 81.9%, while seeding it with the best set gives 87.1%. Chance is a step function, and moving one upgrade at a time rarely crosses a step.
  - Better starts (seeds from sets, or the shortfall optimum) or block moves would fix this.
- **For the chance of one target, an order is no better than the best fixed set.** It never beats the set here, because reaching the target only depends on the prefix up to it.
  - What the order adds is the rest of the distribution: what happens after the target is reached, and how far short a player falls when unlucky.

### Caveats

- **Same stand-ins as the fixed-set PoC:** stat totals from Paroxysmal's page, and today's tables.
- **No re-planning.** The order is fixed in advance and doesn't react to luck.
- **Frozen plans assume every upgrade in reach is done.** Owned juice is spread over all 36 upgrades even when the budget reaches a few. The seeded match suggests this costs little here.
- **Search cost grows with the order.** The search moves one upgrade at a time, so a step costs about n² evaluations. +1 to +25 over 8 slots (about 200 upgrades) needs the search narrowed to the part of the order the budget can reach.

## Frozen plan loss

`frozen_dp/`. How much a frozen plan (order and per-tap juice fixed in advance) loses against the exact adaptive policy, for today's honing. Run `cargo build --release` there, then:

- `python prep.py synth` and `python prep.py real <real3 scenario>...` write inputs; `target/release/frozen-dp.exe results/input_<x>.json > results/<x>.jsonl`; `python prep.py report` gives `results/report.md`. Everything takes about 15 minutes; the full DP keeps an f32 ring of budget layers (about 2.6 GB at most) and reads actions from the pieces' tables.
- `python prep.py owned`, `target/release/owned.exe results/input_owned.json > results/owned.jsonl`, `python prep.py owned-report` (20 s).

### Model

- **Mean CP within budget B**: maximise E[CP] where taps stop once the next one is unaffordable. An unfinished upgrade gives nothing, and leftover gold and artisan are worth nothing.
- **`frozen-dp`: market prices only.** Nothing owned, no special leaps, no events. Tap cost (plus juice, plus the unlock on the first tap) is rounded to a unit of about 1/40 of the cheapest tap. Both sides use the same rounded costs, so the comparison is exact within the model.
- **Policies, best first:**
  - *full*: exact DP over budget × every piece's (level, failed taps capped at 10, artisan), any piece at any tap. The largest run is 12.8M joint states (W +19→+21, G and H +19→+20, unit 2000 gold, 3 minutes); 3 pieces at +21 took 3 minutes at 6.4M. Larger cases are skipped.
  - *commit*: an upgrade once started is tapped until it succeeds or the budget stops it. Order and juice adapt to the budget.
  - *commit+drop*: commit, plus abandoning the current upgrade for good (that piece is done for this budget). A real policy, so a lower bound on full; its state is commit's times a dropped-pieces mask, small even for 6 pieces.
  - *order+juice*: the best frozen order, juice chosen from budget and tap state.
  - *frozen*: order and per-tap juice fixed. Every interleaving of the pieces' levels is scored with least-mean-gold juice plans; the best 800 (all but one real set; all synthetic ones) are then tuned by coordinate ascent. Each step is the exact best juice plan of one upgrade given the others: a DP over (tap state, gold spent so far). E[CP] = CP₀ + Σᵢ ΔCPᵢ·P(spend through i ≤ B), by convolution. Each frozen plan is also replayed through the MDP solver as a check.
  - *frozen/mean juice*: the best order with each upgrade's least-mean-gold juice plan, which is today's optimizer under market prices.
  - *frozen+skip*: the frozen plans (CP-tuned and least-mean-gold) under a skip rule: when the current upgrade's next tap is unaffordable, drop that piece and go on down the order. Evaluated exactly; the plans are not re-tuned for the rule, so it is a lower bound.
- **`owned`: two upgrades with owned materials** (leftovers worthless, the rest bought at market). The exact state is each upgrade's (taps, juiced taps, done), which fixes what has been used. It solves both objectives: the least mean gold to finish both (today's fixed goals) and mean CP within B. With nothing owned it reproduces `frozen-dp`.
- **CP**: `honing_poc`'s model. Pieces not in the set sit at the set's average start level (+19 for synthetic sets).
- **Sets**: 5 synthetic ones on Kenicards' NAE prices (W and G +19→+20/21/22, G and H +19→+21, W and G +23→+25). 13 real3 multi-piece Serca sets with their own prices: 2–8 upgrades from +12 to +25, no stock. Budgets are 0.1–1.5× the set's mean cost.

### Results (`frozen_dp/results/report.md`, `owned_report.md`)

Shares are of the best gain known. That is the full DP where it ran (9 synthetic and 6 real sets); elsewhere it is the best of commit, commit+drop and frozen+skip.

- **Commit+drop is the adaptive optimum, for practical purposes.** It is within 0.005 points of full in all 105 cells where both ran, the 12.8M-state set included. Resuming a paused upgrade is worth nothing measurable. It is the reference to use where full cannot run.
- **Commit alone is not a good stand-in for the optimum at small budgets.** It gets as little as 84.9% of full at 0.1× and 97.8% at 0.25×, against ≥ 98.8% at ≥ 0.5×. What it lacks is the drop: walking away from a weapon upgrade whose next tap is unaffordable.
- **Fixed goals, least mean gold: freezing loses nothing at market prices, exactly.** Costs add up across upgrades, and inside one upgrade the path is fixed until it succeeds, so a per-tap plan already is the adaptive optimum.
- **With owned stock (two upgrades), the adaptive policy saves 0 to 0.015%,** except G+H at +20 on Kenicards' stock, where it saves 6.6% (6k of 98k gold).
  - **Why G+H.** The stock makes taps nearly free until it runs out, then they cost about 19k. Whether a bought breath (4.4k) is worth it flips at that point, and when the stock runs out depends on how many taps the first piece took. The adaptive policy knows that; a per-tap plan does not.
  - **The gap needs both parts.** It is 0 with only one material owned (any of the five) and 0 with unlimited breath. It is 7.3% (12.5k) with no breath owned.
  - **The 6.6% is large only because the denominator is small.** The set costs 2.07M at market, so 6k is 0.3% of that.
- **CP within budget, frozen as specified (stop at the first unaffordable tap): ≥ 98.3% of the gain at budgets ≥ 0.5× the set's mean cost.** At small budgets the worst cells are:
  - 97.4% at 0.25× (W +12–13, P +13);
  - 84.8% (W +12–13, H +14–15), 88.8% (6 pieces at +12), 88.9% (W, G +19→+20), 91.4% (6 pieces at +15) and 91.7% at 0.1×.
- **Those small-budget losses are mostly leftover budget.** At 0.1× the budget is a handful of taps, and a weapon tap costs 3–6 armour taps.
  - Example, W and G +19→+20 at 207k: two juiced weapon taps (plus unlock) take 151k. The 56k left is two glove taps, which the frozen plan, stopped at the third weapon tap, never spends.
  - The gains at these budgets are 3–8 CP, so wasting ~1 CP is 10–15%.
  - The skip rule recovers it: 84.8 → 99.8, 88.8 → 100, 88.9 → 100, 91.4 → 100, 91.7 → 100 (0.1×).
- **With the skip rule, a frozen plan gets ≥ 98.6% in every cell of every set**, and ≥ 99.1% at ≥ 0.5× the mean cost.
- **The optimum can want a tap cap, not a whole upgrade.** Example: 6 pieces at +15 with 148k, where the stop rule gets 91.4%.
  - A weapon tap is 73.7k at 4%, or 98.4k at 12% with breath and book. That is 57 CP per million gold, against 35 for a plain glove tap.
  - The optimum is one fully juiced weapon tap, then gloves with the ~50k left: 7.38 of the optimum's 7.48 CP by hand. Gloves alone get 5.49.
  - The stop rule cannot say "one weapon tap": after it fails, the next one is unaffordable and the plan stops. With the weapon last, there is rarely 98k left for it.
  - The skip rule with the weapon first does exactly this. So does an explicit "at most N taps" instruction on a step, which a user can follow without counting gold.
  - The same cell first read 91.4% even with the skip rule, because orders were ranked under the stop rule and the weapon-first order missed the top 12.
- **Juice must be tuned for CP, not reused from the gold optimizer.** Without the skip rule, least-mean-gold juice loses up to 15 points against CP-tuned juice. The worst is W +12–13 and H +14–15 at 0.25× (217k): 83.9% against 98.9%. It is the same leftover effect.
  - The least-gold plan uses both juices on every weapon tap, 56.7k each, so three fit in 217k.
  - In the ~60% of runs where all three fail, the remaining 47k buys nothing.
  - CP-tuned juice makes the taps fit the budget.
- **With owned stock (two upgrades), CP within budget** gets ≥ 99% at ≥ 0.25× and 95.2% at 0.1× (W, G +20 on Kenicards' stock, frozen without skip).

### Caveats

- **A hard end makes the loss look larger than it is.** Leftover gold and artisan carry over to next week in the game, so the end-of-budget loss is smaller there.
- **`frozen-dp` has no stock and no special leaps.** `owned` covers stock only for two upgrades.
- **Both sides are bounds.** The frozen side is a lower bound: coordinate ascent finds local optima, the 8-upgrade real set tunes 800 of its 2520 orders, and skip plans are not tuned for the rule.
- **Where full did not run, commit+drop stands in for the optimum.** It matched full everywhere it was checked, but no set of 4 or more pieces could be checked.
- **The 3-piece pilot sets use coarse units:** 1000 and 2000 gold, against an armour tap of about 19k.
- **The real3 sets come from the 2026-11-09 analytics pull.**

## Ark grid packing

`gem_pack/`. Which packer to build the astrogem work on, judged on the in-game CP factor of the grid (core and node rows of EFTable_BattlePoint, DPS). `cargo build --release`, then `gem-pack check` (brute force) and `gem-pack bench [reps]` (writes nothing; redirect to `results/`).

- **Airplaner** (github.com/Airplaner/lostark-arkgrid-gem-locator-v2, `src/lib/solver/`). Per core, list every gem set of up to 4 that fits the willpower and meets a minimum point goal. Per side (order, chaos), a branch and bound over the three cores, with bounds from how much a set's node levels can move the floored node factor. Then the exact cross product of the two sides' surviving packs. Its CP model matches the client table.
  - With every goal at 0 and one bug fixed, it is exact: it matched brute force on 900 small pools.
  - The bug: listing stops at the first gem whose leftover willpower is under 3, so later single-gem sets are dropped. Missed the optimum in 3-24% of mixed-grade pools (epic/legendary cores), by up to 0.5%. All relic/ancient: no effect.
  - The default goals (17 for relic/ancient) usually have no answer at all, since random gems rarely put every core at 17; the app then asks the user to lower them.
  - Time natively: median under 10 ms for the equipped 12 + up to 15 new gems per side, 46 ms with 30 new (max 0.25 s), 77 ms median for 60 fresh (max 0.7 s). JS is slower.
- **loseii-style greedy** (rebuilt from ark-grid.md; their code is not public). Per core, an exact DP (gems, willpower, points) on core value plus node levels at a linear weight; cores filled one at a time, best of the 6 orders; 2 passes re-weighting at the result's levels. Without loseii's sub-17 tax (their damage model, not CP): mean loss 0.1-2.1% of the grid factor, worst 3-7%, exact in 5-57% of cases. Their tax makes it worse in CP. The losses come from the greedy fill (the first core takes points the others needed); the per-core DP is checked against brute force.
- Gems for the tests are cut every turn (50% epic, 35% rare, 15% uncommon), effect pairs from the client's option groups. "Equipped" = the exact best 12 per side out of 40.
- **Unequipped cut gems** (`gem-pack inventory [reps]`, `results/inventory100.md`). 100 accounts per setting cut 200 gems per side; the exact best 12 per side are equipped; then 5/10/20 new gems per side. Against repacking the whole inventory:
  - Keeping only the equipped 24 loses on average 0.01-0.07% of CP (worst 2.2%), loses something in 24-65% of accounts, and keeps 75-89% of the gain the new gems are worth. The new gems are worth 0.08-0.5% on average for these large accounts.
  - Exact prune: a gem with 12+ dominators on the same side (no worse on willpower cost, points and the three DPS stats) is never in an optimal grid; checked against the unpruned packer. It only removes ~40% (about 115 of 200 per side survive).
  - Keeping the top 100 by fewest dominators lost nothing in all 900 runs. Top 50 and top 30 by that ranking are worse than keeping the equipped 24 (mean 0.05-0.7% and 0.8-4%), because they drop equipped gems: dominator count is a poor measure of promise.
  - Exact packing of ~115 gems a side takes about a second natively; masks allow 256 gems a side.

### Incremental packer (`src/pack.rs`)

Exact, built for adding gems one at a time; `terms()` (every grid table, so the cutting DP and the simulator) runs on it. The supplied grid's packer is built once; timings below start from it. Commands:

| Command | What it does | Output |
| --- | --- | --- |
| `gem-pack pack-check` | Against brute force and Airplaner | `results/pack_check.txt` |
| `pack-chain` | 30-gem `with` chains against Airplaner | `pack_chain.txt` |
| `pack-prof [tol]` | Times against Airplaner | `pack_prof.txt` |
| `pack-use` | Grid tables against the old `terms_old()`, and the `pair` matrix against Airplaner | `pack_use.txt` |
| `pair-time` | `pair` time and error by tolerance | `pair_time.txt` |
| `airplaner-prof` | Where Airplaner's time goes: ~80% in its per-side branch and bound | — |

- **Bound:** ln(node factor) lies under its concave hull over integer levels, so the line touching the hull at the current stat totals caps it. With that line, a layout's cap is a sum of per-core set values (ln core factor + slope · stats).
  - Tangent point: the additive optimum's totals, up to 4 re-sorts.
  - Branch and bound in the additive value. A side's completion is capped by the best disjoint pair of its other two cores.
  - Every layout whose cap beats the best exact score is scored exactly.
  - Identical cores (sun/moon, the two chaos cores on all-ancient and all-relic grids) list one of each mirrored pair, and a new gem goes in the first of identical cores only.
  - One layout is kept per side summary (stat totals, core factor), since near-identical gems tie.
- **`Pack`:**
  - `new(cores, gems, tol)`: per-core set lists by value (u128 masks, < 128 gems a side: prune first), shared through `Arc` with packers built from it. Also holds the optimum, and side layouts down to a small margin below the bar.
  - `gain(g, side)`: exact %CP of adding g. It only searches layouts holding g, via core sets grouped by point total (the rise from g is fixed within a group, so each group stops at its first miss). Each set's best completion is cached in the lists, shared by every gain on that packer.
  - `with(g, side)`: the packer for grid + g. It merges the sets holding g into side g's lists and keeps the tangent. Optimum, side bests and stored layouts come from the layouts holding g.
  - `gains(pack, keys, side)`: a grid table with the usual dominance skip.
  - tol > 0 bounds the loss by tol (ln units). At 1e-4 `pair` is 15-35% faster and a mean B gain moves by ≤ 1e-3 %CP; at 1e-5 nothing changes. `pair` uses 1e-4 (`fast::TOL`); grid tables for the DP stay exact.
- **Exact:**
  - 0 differences on 900 brute-force pools and 4800 Airplaner grids (equipped + 0-30, fresh 40/60, three core sets) for full solves, one-gem gains and `with`.
  - 0 differences on 4500 steps of 30-gem `with` chains. The bound's gap grows from ~6e-5 to ~1.2e-4 over a chain, so the tangent needs no moving yet.
  - Tables equal `terms_old()` to 1e-14. The simulator reproduces `baseline 5 ... mid` play for play (4e-15).
- **Speed** (one thread; first number new, second Airplaner):

  | Case | Build from scratch | `with` | `gain` |
  | --- | --- | --- | --- |
  | Equipped + 0, ancient / relic / mixed | 0.37 / 0.14 / 0.09 vs 0.52 / 0.19 / 0.07 ms | 52 / 25 / 17 µs | 12 / 3 / 2 µs |
  | Equipped + 30, ancient | 15 vs 34 ms | 0.64 ms | 0.24 ms |

  - Grid table: mid accounts 153 → 2.4 ms (ancient), 164 → 1.6 ms (relic), 14 → 1.3 ms (mixed). Strong accounts 869 → 32 ms, 437 → 13 ms, 38 → 1.9 ms.
  - `pair` (900 A keys × the distinct finishes among 50 B samples, same type, 200k), mid accounts: 0.97 s (ancient), 0.18 s (relic), 0.11 s (mixed); Airplaner 3.4-28 s. Strong accounts: 0.88 s, 2.9 s (relic, 39 distinct Bs), 0.11 s.
  - Where `pair` time goes (ancient mid): `with` 4%. The rest is the gains on each new grid: half finding the best layout holding B (each grid's completion cache starts empty), half collecting the near-ties that must be scored exactly.
- **Open:** an exact two-gem search from the supplied grid (layouts holding A and B, with the base's warm caches) would avoid rebuilding caches per A. Full builds from scratch are only 1-2× faster than Airplaner, but they are only needed once per supplied grid.

## Cutting one gem (myopic, priced gold)

`gem_pack/src/cut.rs`. `gem-pack cut-check` (exactness checks), `gem-pack cut-time [seeds]` (single-threaded timing, 4 min for 2), `gem-pack cut-prof` (one solve, then 20k gems played with the advice).

- **Score per raw gem** = %CP gain (100·Δln of the grid factor, repacking the equipped 24 plus this gem exactly) − gold / G, G = gold per 1% CP. Stopping before the first process = leaving it raw (0).
- **Mechanics** as `ignored/astrogem/cut/cut_dp.py`, plus the cost stack (user, 2026-12-10): n starts at 1, a process costs 900·2^(n−1) gold, 0 at n = 0; +100% adds a stack (no cap), −100% removes one and is not offered at 0. Rerolls free (the paid one included), at most 5 held (changes values by under 0.02%).
- **Exact DP** over (4 levels, both effect slots, turns left, cost stacks, rerolls). After seeing the 4 options: process (mean of the 4 children − cost), reroll (same state, one reroll fewer) or stop. One solve covers a gem type (rarity, willpower cost, side) against one grid and G; every later decision is a lookup.
- **What makes it fast** (all exact; `cut-check` compares with plain enumeration, the unmerged state space and full repacking):
  - A 4-option draw's chance depends only on its 4 weights and the total: 8 weights, about 200 totals, so one 8⁴ table per total (32 KB) replaces a per-state list of up to 8855 subsets.
  - E[max(X, K)] = K + E[(X − K)⁺] = E[X] + E[(K − X)⁺]: list only the draws on the smaller side, walking options in sorted value order with early breaks (about 30% of draws listed).
  - States merged under swapping the two effects and swapping the two support options (rerolling an effect lands on one of the two options neither effect holds, so only which labels are held matters): 3.7× fewer.
  - A state stops at once when the best gem it could still reach doesn't pay for the next process.
  - Grid table: gem value is monotone, so a gem dominated by one that gains nothing gains nothing; evaluated best first. Plus the 12-dominator rule.
- **Timing, natively, single thread** (`cut-time 2`, 12 accounts, 6 gem types, one real start each):
  - Epic: median 0.24-0.51 s, max 0.70 s (≈200k states). Rare: 0.07-0.15 s. Uncommon: ~0.02 s.
  - Grid table per gem type: median 0.04 s (best 24 of 40) / 0.39 s (best 24 of 200); once per account and gem type.
  - Advice after the solve: 0.4 µs mean, under 0.2 ms max. Playing 20k gems with it reproduces the DP's value within noise.
  - Memo: 20 MB dense (2250 gem classes × turns × rerolls × stacks); 215k states used.
- **Simple rules** ("give up if points ≤ x after step n"), measured before the cost stack was modelled: they can't express rerolling, which is most of the exact policy's gain (always-process gets 40-60% less with free processing). Dropped by the user in favour of the exact DP.

### Caveats

- Myopic: each gem against today's grid alone, no other gems on hand or coming (see two gems below for what that costs).
- Synthetic accounts (always-process cuts); DPS only; the paid reroll counted as free.
- WebAssembly is untested; typically 1.5-3× slower than native.

## Cutting two gems (lookahead)

`gem_pack/src/cut/two.rs`. `gem-pack two-check` (eval mode against the DP; 40k pairs played against the joint and myopic values, 10 min), `gem-pack two [seeds]` (writes `results/two.csv` and `two.log`; 5.5 h on 16 threads for 2), `python gem_pack/two_summary.py` → `results/two.md`.

- **Setting** (user, 2026-12-10): A is cut to the end (or left raw), then B; A's decisions may use knowing B comes next. Rarity of both is known; start effects assumed known, plus a check of planning with B's averaged.
- **Exact joint:** a finished A is worth its own gain plus B's exact DP value against the grid holding it. B is solved once per distinct grid table a finished A gives it: 12-593 tables per case (an A worth nothing alone can still change B's table; an A with 12 equipped dominators can't). About 200 s per case on 16 threads.
- **Baseline:** myopic A (the one-gem DP), then B solved exactly against the grid holding the A it got. Scored exactly by the DP's eval mode: the second value channel (gold otherwise) carries the policy's score under another end table.
- **Start effects up to symmetry:** 4 classes, chances 2/4/4/2 of 12.
- **Results** (`results/two.md`; 12 accounts × 4 pair kinds × both orders × 4 G, all 16 start combinations; % of the joint gain):
  - Gems on different sides: nothing (0.00%); they only share the near-linear node factors.
  - Mid accounts (best 24 of 40), same type: myopic loses 7% (free), 9% (1M), 14% (200k), 80% (50k); worst cases to 93-100%. Same side, different type: 1.3-3.3%. Rare then epic, same type: like same type.
  - Strong accounts (best 24 of 200): gains are small (≤ 0.04 %CP) and myopic loses ≤ 0.1%.
  - Choosing the better order instead of a fixed one: mean ≤ 0.4% except at 50k (1-8%); the worse order loses up to 52% in single cases.
  - A planning against B's start effects averaged (rarity only): mean ≤ 0.03%, worst 4% (cases gaining > 0.02 %CP). A universal per-rarity lookahead is viable.
- **Reading:** lookahead is worth a lot whenever gems compete for the same cores, and 2 gems is the low end: with 20-30 uncut the bar rises further. The exact joint costs minutes, so the product needs an approximation, checked against this.

### Cheap lookahead candidates and the paired simulator

`gem_pack/src/cut/two/look.rs`. `gem-pack look [seeds]` (exact scoring → `results/look.csv`, 2 h for 2), `python gem_pack/look_summary.py` → `results/look.md`; `gem-pack look-sim [plays]` (simulator against exact, `results/look_sim.txt`).

- **Candidates** for A's end table: A's own gain plus what B then adds, minus what B adds to a raw A (without that offset A processes just to collect B's value). B's finished gems are 20k samples under B's myopic policy against today's grid, start effects averaged.
  - *subst*: A and B rivals for one place, E[(t_B − t_A)⁺] (same side only).
  - *pair*: the pair packed exactly, B's policy held fixed. Needs B's table per finished A, so as slow as the joint's tables (not its B solves).
  - *pairpos*: pair, packing only an A and a B that each gain alone.
- **Exact scoring** (12 accounts, same type and same side, both orders, free / 200k / 50k; % of joint gain lost, mid accounts):
  - subst is no better than myopic, often worse.
  - pair: ≤ 0.2% at free and 200k (recovers 98-100% of myopic's gap), but 1.2% (same side) and 49% (same type) at 50k: when gold is dear, B's own adaptation (stopping early behind a good A) matters.
  - pairpos recovers only 30-67%: a finished A that gains nothing alone still changes B's value (two gems reaching a core point step together), so those pairs can't be skipped. It is also slow: median ~5-20 s, max 186 s single thread.
  - Strong accounts: everything within 0.5%, gains are tiny.
- **Paired simulator** (any number of gems): each gem's draw randomness keyed by (play, gem, turn, draw at that turn), so policies share luck; plays at the same grid share one solve. It also reports the *expectation-replaced* score: per gem, its exact expected gain against the grid it starts from minus expected gold (eval mode), summed; each replaced term has mean zero given that grid, so it is unbiased, and luck only enters through the grid. Both match the exact values on the 2-gem cases (`results/look_sim.txt`, `look_sim_cv.txt`).
- **Noise and cost** (`gem-pack sim-noise [plays] [max gems]`, `results/sim_noise.txt`, `sim_noise_cv.txt`; myopic, G 200k, random raw gems; sd/mean per play, realized → expectation-replaced):
  - Mid account: 2 gems 1.5 → 0.01; 5 gems 1.8 → 0.8; 10 gems 1.2 → 0.7; 30 gems 0.33 → 0.54. The raw gems differ from the baselines, which give lower values at 5 gems.
  - Strong account: 2-10 gems ~6 → 0.0-0.55; 30 gems 2.0.
  - Plays for a standard error of 1% of the gain ≈ (sd/mean / 0.01)²: ~5k for 10 gems (mid, replaced). Paired differences of two policies are only slightly less noisy (2-gem same type: 0.0051 vs 0.0057).
  - Cost 0.4-8 CPU-s per gem solve, rising with gems cut because each grid table repacks the growing bench (no prune yet); about 1-2 h on 16 threads per policy for one 10-gem scenario at 1% precision.
- **Simulator details:** the bench is pruned (12 dominators, exact) before every repack. With many gems the replaced score can be noisier than the realized one (30 gems, mid: 0.54 vs 0.29): a lucky gem also raises the bar for later ones, so luck partly cancels in the realized score. Both are unbiased, so use `realized − c·(realized − replaced)` with c fitted from the plays; keep both per play.
- **Reference runs** (`gem_pack/queue.sh`, ~8-9 h on 16 threads, log in `results/queue.log`):
  - `gem-pack anchors [seeds]`: exact 2-gem anchors (12 accounts; same type, same side, rare + epic, rare + rare; both orders where the kinds differ; G free / 1M / 200k / 50k). `results/anchors/<file>.bin` holds A's grid table and the joint end table per B start class (5 × 10000 f64 LE); `index.csv` has each start pair's exact joint, myopic and averaged-B value and vb0. A candidate table W scores as `solve(a, start i, W, eval = table j) + vb0`: seconds per case, no B solves.
  - `gem-pack baseline <gems> <plays> <G> [scenario]`: myopic N-gem runs (scenarios mid, mid mixed, strong; 5, 10, 30 gems; G 200k, plus 10 gems free on mid). Per play realized and replaced score in `results/baseline/n<N>_<G>.csv`; raw gems in `scenarios.csv`. A later policy run with the same raw gems and simulator seed (`BASE_SEED`) shares the luck play by play.
  - The pair name "same type, rare + epic" holds a comma: parse index.csv by joining the middle fields.
- **Making `pair` cheap** (`gem-pack fast-prof [all]`, `src/cut/two/look/fast.rs`, mid accounts by default, ~50 min; `python gem_pack/fast_summary.py` → `results/fast.md`): per anchor case B's gain against eq + A is packed for every A key × sampled B key (900 × ~900, 8-28 s on 16 threads, 0.2-0.6 ms per pack on all-ancient grids). Variants read off it are scored exactly against the anchors. Same seeds as `look`, and `pair` reproduces `look.csv`.
  - % of joint lost, same type at free / 1M / 200k (myopic 7 / 9 / 14%): pair 0.03 / 0.04 / 0.23; 200 B samples 0.08 / 0.07 / 0.41; 50 samples 0.16 / 0.30 / 0.56; 20 samples 0.30 / 0.48 / 1.2; skip B gaining 0 alone 0.18 / 0.20 / 0.50; skip A gaining 0 alone 2.1 / 3.5 / 4.3; top 40 B by chance 0.5 / 0.6 / 1.5. Rare + epic and rare + rare follow the same pattern; same side: every B reduction stays ≤ 0.3%.
  - B can be cut to tens of samples. A can't: an A that gains nothing alone still changes B's gain (pairs reaching a core point together), so all 900 A keys need packing. The packs for 50 samples are about 40k per decision (~10-20 s single thread on mid grids with Airplaner, 0.1-1 s with the incremental packer).
  - At 50k pair itself recovers only 39% (same type), 14% (rare + epic) and 2% (rare + rare) of myopic's gap: B's policy has to react to A there.
- **Anchor results** (start classes weighted 2/4/4/2; % of joint gain myopic loses, mid accounts, free / 1M / 200k / 50k):
  - Same type, epic + epic: 7-7.3 / 8.5-9.5 / 11-17 / 63-94. Rare + epic: 5-7 / 7-11 / 10-27 / 70-96. Rare + rare: 4-7 / 6-13 / 10-38 / 80-99 (smallest gains, ~0.1 %CP, so the biggest share lost). Same side: 0.8-1.6 / 1.2-2.2 / 2.3-4.2 / 1.4-4.7.
  - Strong accounts ≤ 0.13% everywhere; at 50k nothing gains.
  - Averaged B start ≤ 0.05% except rare + rare at 50k (0.2-0.5% of a tiny gain).
- **Baseline results** (myopic; mean %CP gain ± SE, using the fitted-c score; sd/mean per play realized → fitted-c):

  | Scenario | 5 gems (3000) | 10 gems (1500) | 30 gems (500) | 10 gems free |
  | --- | --- | --- | --- | --- |
  | mid | 0.1446 ± 0.0007 (1.8 → 0.26) | 0.743 ± 0.016 (1.5 → 0.82) | 3.32 ± 0.05 (0.42 → 0.33) | 1.048 ± 0.016 (1.1 → 0.60) |
  | mid mixed | 0.3788 ± 0.0017 (1.7 → 0.24) | 1.217 ± 0.008 (0.9 → 0.24) | 2.636 ± 0.031 (0.6 → 0.26) | |
  | strong | 0.0088 ± 0.0000 (7.9 → 0.00) | 0.0430 ± 0.0001 (2.8 → 0.07) | 0.108 ± 0.002 (2.1 → 0.32) | |

  - c fits ≈ 1 (the replaced score alone) everywhere except mid 30 gems (c 0.36). Realized − replaced is within 1.7 SE of zero in every run.
  - Wall time on 16 threads: mid 5 / 10 / 30 gems 11 / 18 / 73 min, strong 30 gems 79 min. Mid mixed and strong at few gems are faster (more gems pruned or left raw).

## Next

- Measure the loss from the mean-optimal frozen plan inside a set, against plans tuned for the chance.
- Re-planning: how much a policy that switches sets after each finished level beats the fixed set (for mean CP within a budget, see Frozen plan loss: little).
- Sets for large ranges (+1 to +25 over 8 slots) when slots no longer start level. The dominance argument breaks there, so the enumeration needs a heuristic.
- Other systems as suggestions with frozen plans (astrogem cutting, core boxes), combined with honing by convolving their CP gains.
