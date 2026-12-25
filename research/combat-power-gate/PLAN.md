# Plan: the rest of combat-power-gate

Sections 0-6 are done, 7 in part (user's go 2026-12-24: research first, learning over a product). Sections are cut so that a subagent can do each from its brief here and `README.md`.

## What is new against Part 1

1. **Infusion:** luck in the gain, no end to the retries, nothing saved is ever lost. Its scrolls, what is in them known exactly, are a sure start.
2. **Uncut astrogems are sold** (epics 4-12k on the first day). Part 1 research had a fixed stock of them. With buying, cutting is a retry without end too.
3. **Honing is simpler:** fixed rates, one juice, no free taps, books or shards.

So the proof that gems go first (`../theory/`, Proposition 6) covers neither 1 nor 2 as used here, and the astrogem results must be redone with buying. Theory itself is out of scope for now (user, 2026-12-23).

## DPS and supports

One formula, so one optimizer: only what a `Part` is worth depends on `Role`. The two differ in:

| | DPS | Support |
| --- | --- | --- |
| Astrogem effects | attack and additional damage join sums with a core each, boss its own factor | ally damage, brand, ally attack, each its own factor and worth more (630 / 970 / 1300 bp at 120) |
| Cores that give stats | "Weapon", "Attack", "안정적인 공격" | "Weapon", which also has a factor |
| Relic books | the common ones 37-125k each | mostly under 2k, but 각성 and 전문의 about 31-33k |
| Special polishing lines | 극대화, 숙련도 | 가호, 성흔 |

Honing, skill gems, infusion and scrolls are the same for both, in the client's weights too.

## How the sections fit together

Each system is one file in `crates/combat_power/src/` and talks to the others only through this:

- **What it gives is a `Part`,** scored by `cp.rs`. Nobody writes another CP formula.
- **What is still to pay is a curve:** `rest(c)`, the least mean gold from ln CP `c` to the target, 0 past it.
- **A system where luck only changes the cost** (honing, purchases) gives steps: a `Part`, and a distribution of materials used.
- **A system where luck changes the gain** (infusion, astrogems, polishing) gives `solve(state, rest) -> value and next action`. For a price G instead of a target, `rest` is a straight line.
- **Owned stock** is an amount per material that is used first and worth nothing left over, as in `../experiments/combat_power_target/README.md`, "Owned stock".

## Sections

| # | Section | File | Who | Needs |
| --- | --- | --- | --- | --- |
| 0 (done) | Shared types above: `Stock`, `Step`, `Rest`, prices with a shuffle | `system.rs` | main session | |
| 1 (done) | Honing | `honing.rs` | sonnet, medium | 0 |
| 2 (done) | Astrogems: port, new weights, both roles | `astrogems/` | sonnet, medium | 0 |
| 3 (done) | Infusion and scrolls | `infusion.rs` | sonnet, medium | 0 |
| 4 (done) | Purchases and polishing | `purchases.rs`, `polishing.rs` | sonnet, medium | 0 |
| 5 (done) | Test accounts, both roles | `data/accounts.py`, `accounts.json`, `accounts.rs` | sonnet, medium | 0 |
| 6 (done) | Buying astrogems | `astrogems/buy.rs` | opus, medium | 2 |
| 7 (first part done) | Everything together | `gate.rs` | main session | 1-6 |
| 8 | Experiments and write-up | `results/` | main session; sonnet for summaries | 7 |

**Order:** 7; 8. At most 2 sonnet or 1 opus at a time (user's limit). The main session checks each result before the next starts.

**Rules for every subagent:**

- Read `CLAUDE.md`, `README.md` and this file. Write only in your own files, plus one line each in `lib.rs` and `Cargo.toml`.
- Brief code, `unwrap`, no abstractions for later. `rustfmt --edition 2024` on your files.
- No git, no Avon, nothing over 10 minutes on this PC, no new numbers: a number missing from `data/` is reported, not guessed.
- Where the brief and the data disagree, say so; don't pick one quietly. Game rules are checked against the client's tables (`AI notes/Screen scanner/Game files.md`), not memory.
- Finish with the checks named below, and report their output, what was simplified and what is unsure. The main session writes the notes.

### 0-6. Done

README, "The systems so far" and "Test accounts".

### 7. Everything together

Done (README, "Everything together"): the sure sets with stock, all systems of luck through `Need`, orders compared, the bound, gold really paid. The order is settled: fixed.

Owned materials are counted too, owned cores as part of the state, and tested from nothing to 30 times the need.

Honing is played in the game's streaks and planned again when one ends; the real CP is checked before a slot is left. Growth coins and selection chests are split by a simple rule before planning (README, "Growth coins and selection chests"); when to open one is not looked at. Next: section 8.

Left out of the stocks, known since 2026-12-24 (`data/sources.json`):

- **Infusion controllers** can be bought: 3 of each kind a week per roster for 35 (accessory) or 100 (treasure) crystals. Still ignored (below).

### 8. Experiments

What each simplification costs on the test accounts, the two roles apart, worst cases first; prices shuffled by 1/4 to 4; the held-out accounts once, at the end. Avon runs only with the user's go each time.

Before them, run `data/prices.py` again: first-day prices still move a lot.

## Decided (user, 2026-12-23)

- **Polishing** is no upgrade option (2026-12-24): copies that drop are used, its gold is negligible.
- **Owned stock** is swept over a wide range (2026-12-24): it must work at the start of the update and later.
- **Buying uncut astrogems** is in scope.
- **Infusion controllers** are ignored for now, owned ones too.
- **Theory** is out of scope for now.
- **Supports** are in, beside DPS.
