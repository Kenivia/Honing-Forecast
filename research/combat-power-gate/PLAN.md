# Plan: the rest of combat-power-gate

Awaiting the user's go. Sections are cut so that a subagent can do each from its brief here and `README.md`.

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
| 0 | Shared types above: `Stock`, `Step`, `Rest`, prices with a shuffle | `system.rs` | main session | |
| 1 | Honing | `honing.rs` | sonnet, medium | 0 |
| 2 | Astrogems: port, new weights, both roles | `astrogems/` | sonnet, medium | 0 |
| 3 | Infusion and scrolls | `infusion.rs` | sonnet, medium | 0 |
| 4 | Purchases and polishing | `purchases.rs`, `polishing.rs` | sonnet, medium | 0 |
| 5 | Test accounts, both roles | `data/accounts.py`, `accounts.json` | sonnet, medium | 0 |
| 6 | Buying astrogems | `astrogems/` | opus, medium | 2 |
| 7 | Everything together | `gate.rs` | main session | 1-6 |
| 8 | Experiments and write-up | `results/` | main session; sonnet for summaries | 7 |

**Order:** 0; 1 + 2; 3 + 4; 5; 6; 7; 8. At most 2 sonnet or 1 opus at a time (user's limit). The main session checks each result before the next starts.

**Rules for every subagent:**

- Read `CLAUDE.md`, `README.md` and this file. Write only in your own files, plus one line each in `lib.rs` and `Cargo.toml`.
- Brief code, `unwrap`, no abstractions for later. `rustfmt --edition 2024` on your files.
- No git, no Avon, nothing over 10 minutes on this PC, no new numbers: a number missing from `data/` is reported, not guessed.
- Finish with the checks named below, and report their output, what was simplified and what is unsure. The main session writes the notes.

### 1. Honing

One upgrade: the distribution of taps and materials for a juice amount at each tap, and the best juice for given material prices, partial juice included. State: slot, level, Artisan's.

- **Checks:** mean taps and costs against a separate simulation (1M plays, within its noise); juice choice against trying every plan on a short upgrade; Artisan's against a real case from the first-day pages if one is found.
- **Size:** all 8 slots to +25 solved in under 10 ms at fixed prices, since section 7 asks thousands of times.

### 2. Astrogems, port

Copy `cut.rs`, `packer.rs` and `mod.rs` from `../experiments/combat_power_crate/src/astrogems/`; keep both roles; take node and core values from `parts.rs`; replace the old `CpModel`. Cores that give stats are worth what the character makes of them, so theirs comes from `Part`. A DPS's attack and additional damage nodes add up with a core before they multiply; the old packer took every effect as a factor of its own.

- **Checks:** its five existing tests pass; with Part 1 weights put in, gains equal the old crate's on 20 grids; node levels off the real pages give the same `Part` as `Character::grid`, for both roles.

### 3. Infusion and scrolls

One slot first, exactly. Alterations (controllers) are left out (user, 2026-12-23), which makes this much smaller than it was:

- **State:** phase (1-11), infusions since the last phase, worth of the saved lines. Without alterations xp is only a count: 56 to 190 infusions a phase, 1,121 in all.
- **Saving is not a decision:** lines keep their worth against each other as the phase grows (within rounding), so the better three are kept.
- **Actions left:** infuse, stop, or use a scroll (accessories but the bracelet; seal scrolls aren't sold).
- **Scrolls:** phase and lines are exact, for 1 gold (grade 6) to 6-9M (grade 1). The notes say to use one before infusing, never after. Test that: infusing first may save buying it at all.
- **Slots together:** skill lines of all 8 slots add up into one factor, so a slot's worth falls a little as the others grow.
- **Deliver:** the exact value of a slot at a price G and against a `rest` curve; the policy in words (when to stop, which scroll to start from, by G); a quick rule with its loss measured, if the exact one is too slow for section 7.
- **Checks:** simulation of the solved policy gives its value; mean infusions from phase 1 to 11 are 516; saving by a lookahead gains nothing over saving the better; two slots together on a coarse version, to see what treating them one at a time loses.

### 4. Purchases and polishing

- **Skill gems:** next level at market price less what the old one sells for (5% fee). Tradable gems are 11 for the whole roster; for now the character has them to itself.
- **Relic books:** 5 a step, steps 0-4, at each worn engraving's price and weight (full, half or small). Books already read towards a step aren't on the pages: assume none.
- **Scrolls** come from section 3.
- **Polishing:** steps while owned copies last, then rerolls while stones last. A reroll replaces the line, so it can lose; a flash keeps its place at the best value. Special lines count 0.02% a point, so a flash on a weapon (45 points) is 0.9%. That weight is the client's but untested on characters: report how often the choice changes if they are worth nothing.
- **Checks:** polishing against simulation; gains against `Part` by hand for one character.

### 5. Test accounts

From `characters.json`: 40 DPS and 20 supports spread over CP, a third of each held out, all exact in CP (200 DPS and 29 supports are), no Esther weapons. Each with honing, infusion, polishing, gems, engravings and its real astrogems (21 on each page, `ArkGrid`; extend `profiles.py`).

- **Stock:** Korean stock is not known. Real stocks of Western accounts at about the same honing, converted by `conversion` in `tables.json`, and made-up ones as before: half, just enough, double, lopsided.
- **Targets:** the next raid and reward CP thresholds of `tables.json`, and 1, 2, 4 and 8% over what they have.
- **Checks:** every account loads in the crate and its CP is that of `Character::total`; its astrogems pack to at least the points shown.

### 6. Buying astrogems

The best cutting when another uncut gem can be bought at any time, of six kinds and three rarities. Then a gem is worth its cut result less its price, and stopping early is cheap.

- **Deliver:** for each role, which gems to buy, how many, and what cutting a stocked one is worth, by G; whether the rule "cut against what is left to pay, later gems at the best of ten prices" still holds.
- **Prices are thin:** epics of one kind were listed from 2.5k to 50k and more on the first day. Report how the answer moves at 1/4 to 4 times the price.
- **Checks:** never worse than the port of section 2 without buying; exact on a small case (one core, 4 gems).

### 7. Everything together

1. Sure steps: the cheapest set for `rest` with owned stock, by tuned prices and swaps (method and code: `combat_power_crate/src/target.rs`).
2. Systems of luck in the gain against that `rest`: which comes first, and when to leave one for another. Compare fixed orders with a free one, as in "Gems and honing in one order".
3. Replanning after every step, looking ahead and bail-outs, as before.

**Checks:** the bound from prices is never passed; the exact optimum on a toy of one honing slot, one infusion slot and one gem; gold paid in play against the estimate.

### 8. Experiments

What each simplification costs on the test accounts, the two roles apart, worst cases first; prices shuffled by 1/4 to 4; the held-out accounts once, at the end. Avon runs only with the user's go each time.

Before them, run `data/prices.py` again: first-day prices still move a lot.

## Decided (user, 2026-12-23)

- **Buying uncut astrogems** is in scope.
- **Infusion controllers** are ignored for now, owned ones too.
- **Theory** is out of scope for now.
- **Supports** are in, beside DPS.
