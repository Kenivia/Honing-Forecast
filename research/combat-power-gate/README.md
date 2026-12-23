# combat-power-gate

Reach a target combat power (CP) for the least gold on average, for a DPS or a support under Part 2 (live in Korea since 2026-12-23, in the West from 2027-01-20). What is next, and how: `PLAN.md`. The game systems: `AI notes/Part 2 update.md`.

## Scope (user, 2026-12-23)

- **DPS and supports,** and only systems with data, filled in as well as it allows.
- **Counted as upgrades:** honing, skill gems, relic engraving books at market price, astrogems (uncut ones can be bought), infusion, accessory scrolls, and polishing as far as owned gear copies and tuning stones go (they can't be bought).
- **Left out:** engraving slot levels, base attack from companions, seal scrolls (can't be bought), infusion controllers.
- **Every scroll of a grade holds the same.**
- **Korean market prices,** tests also with shuffled ones.
- **CP past the target is worth nothing,** as before.

## The CP model

`crates/combat_power` (`hf-cp`), for DPS and supports. Everything a character has is a `Part`, parts add up, and CP is a function of the sum, so an upgrade is one part off and another on, and any state scores exactly. The weights are the client's own (`data/weights.json`), nothing is fitted.

CP = 246 / 10⁶ × level factor (2.6983 at 70) × (base attack + the core "Attack"'s flat attack) × the factors below + orb.

- **Base attack** = (√(main stat × weapon power / 6) + flat) × (1 + amplification / 14,000) × (1 + attack %).
  - Main stat is (gear + lines) × (1 + avatar %), weapon power likewise with its own %.
  - Amplification comes from honing alone: +76.5% with all 8 slots at 25.
  - Attack % is skill gems, infusion phases and companions. Pages don't show the companions, so `Character::total` takes what is left over from the base attack shown: 2.0% at the median, 0.2 to 4.1% for nine in ten.
- **Factors, in 1/100 %.** Those in one row add up first; rows multiply, and so does each engraving and each core:

| | |
| --- | --- |
| Skill gems, either slot, level 1-12 | 102, 148, 197, 248, 301, 357, 416, 477, 542, 610, 682, 719 |
| Infusion lines, skill power and skill damage in one sum | by slot, line grade and phase; for its percentage, skill power counts for more than skill damage |
| Crit, specialization, swiftness, prowess | 3 a point |
| Engraving, relic step 0-4 | 1500, 1575, 1650, 1725, 1800, and 75 more per slot level (525 at 7); a step is 5 books. Some engravings count half or less |
| Attack nodes (650 at 120) and the core "Attack" | DPS only |
| Additional damage nodes (970 at 120) and the core "안정적인 공격" | DPS only |
| Boss nodes | 1300 at 120, DPS only |
| Ally damage / brand / ally attack nodes | 630 / 970 / 1300 at 120, each its own factor, supports only |
| Grid core | by core, grade and points. The core "Weapon" adds weapon power instead |
| Cards | 1500 for a full set, less for lower ranks |
| Special polishing lines | 2 a point: 극대화 and 숙련도 for a DPS, 가호 and 성흔 for a support |

- **Supports** use the same formula with their own engravings, cores, cards and nodes. There is no HP part any more.
- **The Paradise orb is a plain sum on top:** 10.8 CP + 3.6 (너른너울, 등걸들녘) or 4.32 (천둥채움, 햇빛향기) per million of its power.
- **No CP from** mana, HP, defence and stagger lines.

### How good it is

Characters off public pages of the first day, from what they wear to the CP shown (`cargo test --release -p hf-cp -- --nocapture`):

| | Characters | Exact (within 0.01%) | Page up to 2.3% lower | Further off |
| --- | --- | --- | --- | --- |
| DPS | 318 | 200 | 92 | 26 (-23 to +13%) |
| Support | 41 | 29 | 9 | 3 (2.4 to 6.2%) |

- **Pages slightly lower** mostly show a base attack with a temporary bonus in it, which CP doesn't count.
- **The rest is unexplained.** The worst are Destroyers.
- **Special polishing lines are untested:** one character has them, who also wears an Esther weapon.
- **One in-game infusion screenshot showed +0.388%** for an earring's first lines (main stat 1,410, skill damage 0.14%), about twice what the formula gives. Unexplained.
- **Gap: Esther weapons.** What they add to CP is not known; the crate leaves it out. The one character with one shows 9.4% more than the model.

### CP in the client

`BattlePoint`, read by `data/weights.py`. `PrimaryKey` is 1 for DPS, 2 for supports; `Type` is the kind of factor, in bp:

| Type | What | Keys |
| --- | --- | --- |
| 1, 2 | Base, level factor | |
| 3 | Engravings | B = 20 × slot level + 1-4 below relic, 5-9 for relic step 0-4. Ids 3000-3003 are the special polishing lines, a row per point |
| 4 | Skill gems | A tier, B level |
| 5 | Crit, specialization, swiftness, prowess, per point | |
| 6 | Cards | A = `DominatCardEffectGroupId`, B = rank, both from `SeasonCardBook` |
| 8 | Grid cores | id, step 1-6 at 10 / 14 / 17 / 18 / 19 / 20 points |
| 9 | Grid nodes | 2003 boss, 2011 ally damage, 2012 brand, 2013 ally attack |
| 12 | Stats 3 (attack) and 7 (additional damage), 100 per 1%, DPS only | |
| 13 | Card sets, all 0 | |
| 14 | Paradise orbs | flat / 10⁴, per million / 10⁶ |
| 16 | Infusion lines | option (11007 / 11006 relic and seal, skill power / damage; 11017 / 11016 accessories), grade 1-5, phase 1-11, bp in D |
| 10, 11 | Unknown | |

## The systems so far

In `crates/combat_power/src/`, for both roles; `cargo test --release -p hf-cp` checks them all (under a minute).

- **`system.rs`**: market prices with a shuffle, owned stock, a step's cost, and `Rest`, the gold still to pay by ln CP.
- **`honing.rs`**: the best juice at each tap, exactly, and how an upgrade goes, as a `Step`. `Upgrade::ways` lists 3-5 ways from no juice to all of it, to choose from when materials are owned.
  - Artisan's is full once the failed taps' rates sum to 21,500 bp, juice included (client); the sure tap needs no juice.
  - All 8 slots from 0 to 25 take 4 ms at one set of prices, and cost 88M gold at the first day's.
- **`astrogems/`**: `Pack`, the exact best grid of some gems and the gain from one more; `Cutter`, the best cutting of one gem by an end table.
  - **Cutting odds and effects are Part 1's** (client). What changed: no extra reroll can be bought any more (the ticket is gone from the Korean client; it was worth 9% of an epic gem), and every gem costs 900 gold a process, none silver. The West may differ.
  - **Gap: reset tickets.** One can be used per gem while cutting (two on some event gems): by its tooltip it resets the cutting under way, keeps the effects given and draws the options anew; what exactly is kept isn't checked. A roster gets a few, from shops and events. Not modelled, so a gem is worth a little more than the cutter says to someone who has one.
  - **Exactness:** ln CP is concave in what a grid gives, so its tangent plane bounds every layout, summed factors and stat cores included. Matches brute force on 30 small grids and, with Part 1 weights, the old packer.
  - A grid takes 4-8 ms, an epic cut 0.3 s.

## Data

| `data/` | What |
| --- | --- |
| `tables.json` | Every number of the systems, each part marked client, official, datamined, derived or community |
| `weights.json` | The CP weights, written by `weights.py` from a client snapshot (`AI notes/Screen scanner/Game files.md`). Run it again after a patch |
| `prices.json` | Korean prices, written by `prices.py` from what the site's collector stored in D1 (read only; needs wrangler signed in). First-day prices: they still move a lot |
| `characters.json` | 381 characters without names, with every infusion and polishing line by slot, written by `profiles.py` from `ignored/part2_kr/chars` |

- **Infusion lines:** all lines and phases on the pages add up exactly with the table.
- **Accessory scrolls** of grade 6 to 1 are phase 1, 3, 5, 7, 8, 9, with the same lines on every accessory. Seal scrolls have 21 grades, phase 1 to 11.
- **A scroll sets the slot's phase and lines and clears its xp,** so it is a starting point: buy it before infusing, never after.
- **Gaps, left open (user, 2026-12-23):** Esther weapons, Consecration, and the coins.

## What 1% CP costs

Rough, at first-day prices, for a mid character, nothing owned, single steps. Only to see which systems compete; plans are never chosen this way.

| | Million gold per 1% CP |
| --- | --- |
| Weapon +10 / +17 / +21 / +24, next level | 0.3 / 1.0 / 2.6 / 5.5 |
| Vambrace +10 / +17 / +21 / +24 | 0.8 / 1.0 / 1.6 / 1.6 |
| One armour slot +10 / +17 / +21 / +24 | 0.3 / 1.2 / 3.1 / 6.5 |
| Skill gem to level 7 / 8 / 9 / 10 / 11 | 0.1 / 0.4 / 1.0 / 3.0 / 9.3 |
| Ring scroll of grade 5 / 4 / 3 / 2 / 1, over grade 6 | 0.04 / 0.2 / 0.7 / 1.2 / 2.2 |
| 5 relic books | 0.3 to 1.0, by engraving |

Everything competes with everything. One infusion costs about 7k on an accessory and 16k on a treasure.
