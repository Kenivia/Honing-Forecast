# Maxroll rule (a reference point, no UI)

`crates/core/src/optimizer/maxroll.rs` (payload `maxroll`, lab `algo=maxroll`) plans like maxroll.gg's upgrade calculator. Evaluation stays the band metric. `algo=simple` (`optimizer/lab/simple.rs`) is the plainer form of the rule: every material at its buy price.

**This is not dead code.** The user sometimes compares against it (`algo=maxroll`, `algo=simple`). It has no UI because it cannot represent Maxroll accurately; don't re-add the UI (override radios, special-leap checkbox, annotation, Introduction demo) unless asked. The payload field and store fields are kept.

Numbers: `research/optimizer/LAB RESULTS.md` (prototypes, `simple`) and `research/optimizer/lab/iteration4/simple/report.md`. `plan_costs` and the player simulation also plan by `simple` (`Forecasting/Market model.md`).

## Checking against the site

On maxroll.gg's calculator: select "Optimal materials", press Recalculate, tick "Show material values", expand a row for per-tap values. Checked 2026-11-18: its expected gold matched an independent DP to 1 gold (Serca weapon +20 with and without juice, T4 weapon +12 with books), and its data tables match ours. Its logic is a client-side wasm DP.

## How the site differs from our model

- Silver is not valued.
- Partial juice on the last juiced tap is allowed (about 0.007% gain; our all-or-nothing cannot express it).
- A free tap's value per special leapstone is base chance × expected remaining gold (with juice and books, without unlock) / special cost. That is not `greedy_order` (which drops juice cost and picks by the band metric), so `maxroll.rs` orders free taps by the site's value.

## What `maxroll.rs` adds

Own buy prices; silver priced like any material; one pool (juice or books) can be taken by the rule with the other kept as given, independent of the order the options were picked in. Normal honing only. Owned juice and books (a departure from the site): charged taps ranked by gold saved a unit if reached, books included, only bound and roster-bound stock as free, worst case affordable; the plan is those taps joined with the buy-price plan, values from one pass. Reach-weighted ranking was slightly better (4.05% against 4.21% of flow on `real3na`), but "if reached" is easier to explain in one line.

## Don't try

- Don't count tradable juice and books as free in the owned stock rule: the metric values a used tradable unit at its sell price, so 70 of 724 `real3na` cases got worse than ignoring owned stock (worst 52% of flow).
