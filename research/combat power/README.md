# Combat power target: research

Proofs of concept for "reach combat power (CP) X". Nothing here is a working model.

Earlier research (CP law, ark grid, astrogems, loseii) is in `ignored/astrogem/FINDINGS.md`; it moves here later.

## Framing (decided with the user, 2026-12-09)

- **The user gives a gold budget and a CP target.** We show the chance of reaching the target within the budget, and maximise that chance. CP is a hard gate, so the chance is the right objective; a mean-gold objective cannot express "0.1% short fails as badly as 10%".
- **Each system gets a suggestion with a frozen plan inside it**, and its cost and reward are modelled under that plan. Examples: a block of honing upgrades; cut these astrogems or leave them; buy core exchange boxes.
- **No shadow prices.** They failed as the optimizer's guide, so honing blocks are costed by the full pipeline, never by per-material marginal prices.
- **The cost distribution is the Monte Carlo `gold_samples`** (`crates/core/src/ui/gold_dist.rs`). The user may later look at doing it without sampling.
- **Bracelets are out of scope**: they are removed in Part 2.

## Files

| Path | What |
| --- | --- |
| `game_data.json` | Client tables a CP model needs (`scripts/game_files/combat_power.py`) |
| `honing_poc/` | Honing-only proof of concept: `src/main.rs` (its own cargo workspace on `hf-core`), `poc.py`, `results/` (gitignored) |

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

## Next

- Measure the loss from the mean-optimal frozen plan inside a set, against plans tuned for the chance.
- Re-planning: how much a policy that switches sets after each finished level beats the fixed set.
- Sets for large ranges (+1 to +25 over 8 slots) when slots no longer start level. The dominance argument breaks there, so the enumeration needs a heuristic.
- Other systems as suggestions with frozen plans (astrogem cutting, core boxes), combined with honing by convolving their CP gains.
