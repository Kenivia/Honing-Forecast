# combat-power-gate

Reach a target combat power (CP) for the least gold on average, for a DPS or a support under Part 2 (live in Korea since 2026-12-23, in the West from 2027-01-20). What is next, and how: `PLAN.md`. The game systems: `AI notes/Game/Part 2 update.md`. Why this problem first: CP gates content in Part 2.

## Status

- **Ongoing.** Last checked against code and data 2026-12-25. Research code, not used by the site. Research and learning come before a usable product (user).
- **Can be relied on:**
  - The CP formula and weights, as far as "To recheck" says they were tested.
  - **The score,** for comparing honing and infusion policies within this model.
  - **The planner's figure** to about half a percent: 0.4 to 0.7% too cheap on average, more next to a big step of cost.
  - **Owned stock has to be counted,** cores as part of the state; one order of turns does; replanning by streaks adds under 1%.
- **Recheck before building on it:** the CP model against game data ("To recheck", the user asked for it), astrogem gains behind a whole plan (gap 1), every section marked "Older code", and anything resting on first-day prices.
- **Several sessions may work here:** re-read this file before writing, and check a claim against the code or data before relying on it.

## How to test a method

- **Test where owned stock runs out partway** (user: "a very important weakness we must address"). A method right with nothing owned and with plenty owned can be badly wrong between, neither mostly using nor mostly buying. Sweep owned / needed through 0.25-3 and report that range by itself, not only pooled. One price for owned cores looked fine at both ends and lost 11-12% in the worst tenth of small exact cases between ("Middling stocks"). The old juice optimizer had the same weakness, handled there.
- **Solve small cases exactly** when there is a gap to a bound, to tell a bad policy from a loose bound ("Middling stocks").
- **Judge by the score** (`Paid::score`, "Judging a policy"), never by planned cost alone.
- **Set the number of plays beforehand,** give each case its own luck, and compare policies of a case on the same luck.
- **Say plainly when an earlier claim turns out wrong:** several have.

## Scope (user, 2026-12-23)

- **DPS and supports,** and only systems with data, filled in as well as it allows.
- **Counted as upgrades:** honing, skill gems, relic engraving books at market price, astrogems (uncut ones can be bought), infusion, accessory scrolls, and polishing as far as owned gear copies and tuning stones go (they can't be bought).
- **Left out:** engraving slot levels, base attack from companions, seal scrolls (can't be bought), infusion controllers.
- **Every scroll of a grade holds the same.**
- **Silver isn't counted.**
- **Korean market prices, held constant for now,** tests also with shuffled ones. The cheapest listing, however many are bought: only gem listings could run thin, and there pheons are nearly the whole cost (user, 2026-12-24).
- **Pheons count as gold.** Buying an uncut astrogem takes 3 / 6 / 12 by rarity (uncommon, rare, epic) and an accessory scroll 35, whatever its grade (`ItemTradeCharge` in the client; a player's post agrees for scrolls). Nothing else here has a fee. A pheon is 8.5 crystals (user), about 2,020 gold at 23,800 for 100 crystals (Korea, 2026-12-24; NAE about 24,000), so a scroll is 71k over its listing. `system.rs` adds it. For a newer price: the Korean one from https://loatool.taeu.kr (LOSPI, by hand), else NAE's.
- **CP past the target is worth nothing,** as before.

## State and gaps (2026-12-25)

**What there is:** a planner for one account, a target and owned stock (`Sure`, `plan`), the policy it stands for played for real (`play`), and a scorer proved unbiased that tells two policies apart in tens of plays (`Luck`, `Paid::score`). Charts of the results for the user: https://claude.ai/artifact/AeN6sbqHTPWcWijdTjtvvZ (made by a script that is not in the repo).

Average gold for the full plan, with the stock of a Western account like it, cheap infusions (1M a % CP) done first:

| Account | +1% CP | +4% | +8% |
| --- | --- | --- | --- |
| DPS, 1,979 CP | 13k | 53k | 166k |
| DPS, 3,590 CP | 40k | 636k | 2.0M |
| Support, 5,003 CP | 101k | 808k | 2.2M |
| Support, 7,550 CP | 509k | 3.2M | 8.6M |
| DPS, 11,227 CP | 313k | 3.3M | 9.2M |
| Support, 13,195 CP | 1.4M | 6.3M | 15.5M |

The table came with the charts; no command here prints it. It is within a few percent of the "western" stock, infused to 1M, in `results/stocks.jsonl`.

**Gaps in what is measured:**

1. **Astrogem luck (the largest).** 16 played runs of buying an account, the same ones for the plan and for the plays. More plays don't help, and neither the score nor plan against paid can show an error. Needs runs of their own for each.
2. **The tables of 2026-12-24 are out of date** (Everything together, Owned materials, Owned uncut astrogems, Middling stocks on whole characters, Growth coins): made by the planner before its two faults were dealt with, and their ± on gold paid, pooled over accounts, are too small, as the cases shared their luck (2.4% where 1.0% was given, on the one cell looked at). Large effects should stand, differences of a percent or two may not. The coins' plans had the better search in part (`Sure::more`), not the rest.
3. **The scorer is checked least on infusion:** exact walks reach 2 infusions in a row, in 14 cases on 3 accounts. The large check of whole plays (16,000) is at +4% without planning again only.
4. **Nothing tested yet** with prices shuffled or newer than the first day, nor on the held-out accounts.

**Gaps in the planner:**

5. **How far from the best is not known** on whole characters. The bound is 5 to 17% under in most cases, but loose; only small cases are solved exactly.
6. **Just short of a big step:** about 2% of plays at +4% still pay over 5% of the plan more at the last slot (0.24% of the plan on average, 0.56 before). The plan prices near sets of lines as one group.
7. **Planning again after every tap saves less than by streaks** at +4 and +8%, though it can do all that streaks can: it is planned worse.
8. **Slots are left for good** once the next is begun, and when to open a chest is not looked at.

**Gaps in the model of the game:**

9. **Not modelled:** reset tickets for astrogems, infusion controllers, Esther weapons in CP, Consecration, cards below a full set, character levels but 70.
10. **Coins and chests** are partly covered ("Growth coins"): the split is made by `gate coins` only, `plan` and `play` take plain stock. No other chest is defined. The rate of loose Destiny Shards is assumed (3 per 1,000); what karma and quality give is not known in full, and the test accounts own none of it, though it may be the most.
11. **The West** may have other cutting odds and prices; everything here is Korea's first day. Every scroll of a grade is taken to hold the same.
12. **Test accounts** are first-day characters infused by a rule, not how players will really look in some weeks, and few are supports (11 rosters).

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
| Cards | 1500 for a full set, less for lower ranks. The model gives everyone 1500 (`parts::cards`) |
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
- **The rest is unexplained.** The worst are Destroyers. The user takes characters far off the model for errors of the website.
- **"Exact" is given the base attack shown:** `Character::total` puts what gear and gems don't explain into attack %. So the factors are tested exactly, the base attack only as far as that remainder is small (0.24 to 4.1% for nine in ten DPS).
- **Special polishing lines are untested:** one character has them, who also wears an Esther weapon.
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

`weights.py` reads types 1-6, 8, 9, 14 and 16. The attack and additional damage nodes come from `ArkGridGemOption`, the cores that give stats from `ArkGridCore` and `ArkGridCoreOption`.

### To recheck

The user wants the CP model on game file data checked again. What stands on what:

| Checked (2026-12-25) | How |
| --- | --- |
| The accuracy table above | `cargo test --release -p hf-cp` (all pass, about 1.5 minutes with the build) |
| The 60 test accounts, to 0.0005% | The same run |
| Formula, factor table and orb here match `cp.rs`, `parts.rs` and `weights.json`; the type table matches `weights.py` | Read side by side |
| Exact packer against brute force (30 grids); polishing against the exact best (2-3 lines); sure sets and replanning against brute force | Tests of the same run |
| Tables of "Everything together", uncut astrogems, coins and "Judging a policy" | Their summary scripts, run again on the files in `results/` |

Not checked:

- **`weights.json` and `tables.json` against the client:** neither was made or read again. `weights.py` picks rows by ids and by assumptions (gems of tier 4, one value for every Order core of a place).
- **The meaning of types 10, 11 and 13,** and whether any CP source is missing from the model.
- **What an upgrade adds:** only whole characters of one day have been matched. No character before and after an upgrade (Part 1 had that).
- **The unexplained characters,** special polishing lines, Esther weapons, the few supports.
- **Costs, chances and cutting odds** (the odds are Part 1's), pheon charges, the coins' rate.
- **The West:** everything is the Korean client and pages of its first day.
- **Other tables here:** owned materials, middling stocks, infusion, buying astrogems, polishing, "What 1% CP costs", the group widths. `results/*.jsonl` is gitignored, so results are on the user's PC only; the infusion and astrogem figures have no result files (their examples print them).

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

  - **`buy.rs`**: uncut gems bought without end (below).
- **`luck.rs`**: every random step of a play, with its luck taken off ("Judging a policy").
- **`chests.rs`**: growth coins and selection chests (below).
- **`infusion.rs`**: one slot, exactly, against a `Rest` (below).
- **`purchases.rs`**: skill gems (a jump of several levels is one purchase, as each sale costs 5%) and relic books; `frontier` is the exact cheapest set for every gain.
- **`polishing.rs`**: rerolls of opened lines with owned tuning stones (four kinds: weapon with vambrace, armour, treasure, accessory), and the worth of a step with an owned copy.
  - Rule: each line is solved exactly with a price per stone, set again after every reroll so that expected use fits what is left. Up to 1% under the exact best on 2-3 lines; not known for all lines of a kind (5-11% under a loose bound on 10).
  - Steps are cheap: 15k gold for 0.33% CP on weapon power pieces, 4.5k for about 0.1% on others, plus the line. So take every one there is a copy for.
  - **The special lines matter:** if they were worth nothing against what the client says, following it would waste 28-69% of what the stones give. Check on the first character seen with them.
  - A `Rest` enters by its slope over the next 1% CP only. That is wrong next to a tall stair: `gate.rs` uses `Need` instead.

### Infusion

*Older code: the figures were not run again after `infusion.rs` last changed (`cargo run --release -p hf-cp --example infusion_check`).*

**How it works.** Relic and seal (treasure slots) and the 6 accessories each have a phase, 1-11, and 3 saved lines; both stay with the slot. One infusion (about 16k gold on a treasure slot, 7k on an accessory) does two things:

- **Rolls 3 lines.** Each has its own kind (4 of 7 kinds give CP: 40%) and grade (5, the best 5.5%), and kinds can repeat. They replace the saved 3 together, or are dropped.
- **Moves the phase on,** at once with 1-2.7%, otherwise by xp: 56 to 190 infusions a phase at most, 516 on average from 1 to 11. A phase adds 15% to all lines and some base attack %.

**What it is to the model.** Luck in the gain, nothing ever lost, no end to it:

- **Saving is no decision:** keep the better three. A real choice there is worth 139 gold of 10.6M at most.
- **So a slot is (phase, infusions since it rose, saved lines),** and the only choices are infuse, stop or use a scroll. Solved exactly in 7-13 ms, or in 1-1.5 ms with near-equal lines merged (`Chain::coarse(2e-4)`, at most 11 gold lost).
- **It is worked at in stretches:** a slot is worth leaving soon after a phase or a good roll, hardly ever just before a phase that is sure to come.

**Scrolls** set phase and lines at once. For accessories but the bracelet they are the start, not a competitor:

- **Buy first, then infuse, if at all.** Infusing before a scroll loses nearly all it costs. A second scroll later is never worth it, but one over poor lines already there is.
- **Relic, seal and bracelet have none for sale,** so there it is infusions from what they have.

What is best from an empty slot, by G (gold per 1% CP; median DPS, first-day prices; a support is within a few percent):

| G | Relic: infusions, gold, phase, CP | Ring: scroll, then infusions, gold in all, phase, CP |
| --- | --- | --- |
| 0.1M | 3, 45k, 1, +0.8% | grade 5, 0, 90k, 3, +1.0% |
| 0.3M | 11, 173k, 1, +1.5% | grade 5, 0, 90k, 3, +1.0% |
| 1M | 139, 2.2M, 5, +4.5% | grade 4, 0, 325k, 5, +1.7% |
| 3M | 520, 8.4M, 11, +8.6% | grade 3, 299, 3.5M, 11, +3.5% |
| 10M | 656, 10.6M, 11, +9.0% | grade 2, 251, 4.7M, 11, +3.8% |

**Two slots at once:** one after the other loses 351 gold at most, if the first is solved against a `Rest` that knows the second will be worked at too. Without that, up to 18% of the net gain.

Gaps: controllers, owned cores (one gold figure an infusion).

### Buying astrogems

**Pheons are most of the price:** 3 / 6 / 12 for an uncommon / rare / epic, so 6k / 12k / 24k gold on top of listings of about 0 / 0.1k / 4-12k. An opened gem can be thrown away without a process, and the first four options can't be rerolled (user, 2026-12-24; the cutter has both).

Uncut gems are sold by kind and rarity; the two effects show only once a gem is opened (client). Results are for accounts that are not held out.

**The rule: cut at the break-even price, not at G.** The break-even price is the least gold per 1% CP at which the best buy just pays, at the grid as it is. Buy that kind, cut it at that price, work it out again when the grid changes, and stop once it passes G. For a target, go on while `Curve` (that price against % CP still to gain) says it is cheaper than `rest`.

- **Why not at G:** that keeps mediocre gems which better ones soon replace. On one small game solved exactly, of what the best policy saves:

  | | Cut at G against the grid | Break-even | `Place::next` |
  | --- | --- | --- | --- |
  | 1M a % | 1.7% lost | 1.2% | 1.0% |
  | Behind a tall stair | all of it (never starts) | 20% | 8% |

  On real grids `next`, which looks a little further, is no better than break-even. The ten prices of the old rule add nothing once gems can be bought.
- **On real grids at 1M a %** (12 plays, luck taken out): break-even, `next` and cutting at the present grid all save the same within noise (0.62 / 0.57 / 0.64M on DPS 5716, 1.69 / 1.74 / 1.64M on support 5003). Cutting at a tenth of G loses 37-70%. Buying epics alone loses nothing.
- **Behind a stair on real grids** (0.3M a % up to the target and 6M for reaching it; 12 plays, luck taken out, in million gold saved):

  | | Break-even | `next` | Cut at the present grid | What the curve promised |
  | --- | --- | --- | --- | --- |
  | DPS 5716, +4% | 2.80 ± 0.10 | 2.89 ± 0.14 | 0 (never starts) | 3.25 |
  | Support 5003, +4% | 4.73 ± 0.05 | 4.77 ± 0.05 | 0 | 4.85 |
  | Support 5003, +6% | 1.61 ± 0.27 | 1.57 ± 0.24 | 0 | 2.19 |

  DPS 5716 rightly doesn't start for +6%. So the choice between the first two is within noise here, but looking at the target is a must. The curve promises too much, by 0.1-0.6M, most for a far target: don't trust it for a close call. Play it up to a price far over G (`most` of `Place::run`), or the target looks out of reach.
- **Time:** `Place::next` or `break_even` take about 1 s on 14 threads: once per decision, not in an inner loop. Section 7 wants a `Curve` per account: `Curve::rising` is instant but 0.6-2 times right; from played runs it takes 1-2 minutes.

What it gives (8 plays each, so a few tenths of a % are noise):

| G | DPS 3590 | DPS 5716 | DPS 10875 | Support 5003 | Support 7939 |
| --- | --- | --- | --- | --- | --- |
| 0.3M | +0.4%, 80k, 5 gems | nothing | nothing | nothing | nothing |
| 1M | +3.1%, 1.6M, 48 | +2.0%, 1.2M, 31 | nothing | +4.0%, 1.9M, 52 | +0.2%, 0.15M, 4 |
| 3M | +5.3%, 5.5M, 153 | +5.3%, 7.3M, 193 | +0.5%, 1.0M, 29 | +6.2%, 4.9M, 134 | +1.0%, 1.5M, 42 |

- **What to buy:** epics nearly always, 안정 and 침식 (8) first, then 왜곡 and 견고 (9); 불변 and 붕괴 (10) are at most 5% of the gold at 10M a %. 안정 and 침식 rares and a few uncommons only on weak grids, below 0.3M a %.
- **Against honing:** the first % CP costs 0.03 to 6M, 0.5M on the median DPS account and 0.4M on the median support, against 0.3-1.0M for a weapon from +10 to +17. So it is on par with honing, not clearly cheaper; only weak grids (under about 25% CP) get it for under 0.1M. It doubles about every 2% CP.
- **Prices matter little, pheons more.** Mean % CP gained at 1M a % (24 DPS / 10 supports):

  | | DPS | Support |
  | --- | --- | --- |
  | As it is | 3.5 | 4.3 |
  | Listings at a quarter / four times | 3.9 / 2.8 | 4.6 / 3.5 |
  | Pheons at half / twice | 4.3 / 2.5 | 5.1 / 3.2 |

  At four times the listings, rares become worth buying beside epics.
- **What cutting an owned gem is worth** at 1M a % (five accounts, mean over the effects it can have), epic / rare / uncommon: 20-59k / 5-24k / 0.4-5k on the present grid with none for sale; 6-20k / 1-6k / under 1k while buying goes on, as better gems will replace it. So an owned epic is worth less than the 28-36k a new one costs, and a tradable one about what it lists for.

Limits: the exact game with rares and epics behind a stair was stopped after 9 minutes, so not checked; the market never runs out and prices hold; core grades stay; fusion is left out (client: three rares give an epic 9% of the time and a rare otherwise, so an epic from bought rares is about 280k against 28-36k to buy); the cutter doubles the process cost without a cap (user, 2026-12-10) while the client says at most +100%, which changes values by under 0.1%.

To redo: `cargo run --release -p hf-cp --example astrogem_buy -- <prices|stock|time|rules> <plays> <accounts by CP>`; on Avon about 15 minutes for all 34 accounts and 8 plays.

## Everything together

`gate.rs`: the least mean gold to a target, all systems but reset tickets.

**Method.** ln CP is close to a sum over systems, so a plan only needs to know how much CP is still needed:

- **`Need`** is the gold still to pay by % CP needed, so one serves every target.
- **`Sure`** makes the first one, from honing, skill gems and books with owned stock: exact sets at material prices tuned to the stock, each scored at its real mean cost. Honing only adds up amplification, so this takes about 1.4 s with stock. It is the brute-force best with nothing owned.
- **A system of luck turns one `Need` into the next** (`Slot::over` for an infusion slot with its scrolls, `Runs::over` for buying astrogems); the last applied is played first. Gems use played runs of buying, stopped by a rule that knows gains come in jumps and never the run's own luck.
- **`bound`** is under any order and any replanning: every system at one price of CP, the best such price. The gems' part is not proved.
- **`play`** pays for it on the whole character.

**Test** (older code: 2026-12-24, before the planner's faults were dealt with; first-day prices, 40 accounts, 5 stocks; owned cores still planned badly, as free ones). Characters are of the patch's first day, when nearly half of all infusion slots were empty and most others in phase 1, so each is also taken **infused** wherever 1% CP cost under 1M or 3M. That is what they will look like in some weeks, and the case to go by.

Mean gold over the 200 cases of each, and how much dearer it gets when something is left out:

| | As they are, +1 / 4 / 8% CP | Infused to 1M | Infused to 3M |
| --- | --- | --- | --- |
| **Mean gold** | 72k / 554k / 1.8M | 144k / 1.1M / 3.4M | 185k / 1.8M / 6.5M |
| No infusion | +191 / 296 / 331% | +45 / 102 / 134% | +13 / 22 / 23% |
| No relic and seal | +38 / 45 / 42% | +3 / 9 / 10% | 0 / 7 / 10% |
| No accessories | +21 / 27 / 39% | +5 / 9 / 40% | +11 / 14 / 11% |
| No scrolls | +12 / 14 / 17% | +1 / 1 / 1% | 0 / 1 / 4% |
| No astrogems bought | +1 / 3 / 5% | +13 / 11 / 13% | +21 / 14 / 15% |
| Gems last, or between relic/seal and accessories | within 0.3% | within 0.2% | within 1% |
| Infusion slots the other way round | +3 / 2 / 1% | +1 / 1 / 1% | 0 / 0 / 1% |
| The bound is under it by | 30 / 11 / 8% | 23 / 11 / 8% | 24 / 12 / 9% |

- **Infusion comes first in worth, not in time.** On first-day characters it is most of the plan, for supports even more than for DPS. Once done up to 3M a %, only four accounts over 10,000 CP, where 1% costs more than that, still use it when no cores are owned.
- **The order hardly matters,** gems included. A fixed one will do: gems, relic and seal, then the accessories. Treasures before accessories is the only part worth keeping.
- **Astrogems are worth 11-21%** once the cheap infusions are gone, and little before.
- **Little is left to gain with nothing owned:** 3-7% over the bound at +4 and +8%.

### Owned materials

*Older code: the test below was made before the planner's two faults were dealt with ("State and gaps", gap 2).*

**Method:**

- **Sure systems** use the stock exactly: material prices are tuned until what is owned is used, and the set is scored at its real mean cost.
- **Owned infusion cores are part of the state** (`Chain::owned`): an infusion is cheap while cores last and dear after, so each slot is solved for every number of cores left, exactly. They are followed in at most 48 steps, wider ones only when that many don't cover what is used.
- **Never count them at one price,** not even a tuned one that is set again as they run down: that is right with few or many cores and wrong between (below).

**Test** (2026-12-24, before the planner's faults were dealt with; 40 accounts, 32 plays each, 2,760 cases). 23 stocks, from nothing to 30 times a need of about 6 honing levels and 300 cores of each kind: honing materials only, cores only, both, lopsided, and the saved states of Western accounts. Accounts infused to 1M a % CP:

| Owned | Gold paid, +4% CP | Dearer when the stock is ignored, +1 / 4 / 8% | Plan against paid, +4% |
| --- | --- | --- | --- |
| Nothing | 1.86M | | +1% |
| Both, 0.3 times the need | 1.43M | +45 / 9 / 3% | +2% |
| Both, 1 | 912k | +114 / 46 / 19% | +5% |
| Both, 3 | 557k | +143 / 99 / 61% | 0% |
| Both, 10 | 369k | +144 / 146 / 108% | +3% |
| Both, 30 | 357k | +150 / 137 / 136% | +2% |
| Honing materials only, 10 | 587k | +128 / 131 / 102% | -3% |
| Cores only, 10 | 841k | +58 / 67 / 32% | +5% |
| Western | 1.11M | +52 / 33 / 13% | +2% |
| Western rich | 780k | +106 / 77 / 39% | +4% |

- **The stock must be counted,** at every size: next to never clearly worse than ignoring it (2 of 8,280 are over 2 sigma, fewer than chance gives).
- **Honing materials matter for everyone, cores only early on.** Infused to 3M, 30 times the cores saves 17% at +4%, 10 times the honing materials 61%.
- **Planning honing again saves little** ("Judging a policy"); the most in a case was 4.3%, at +1% with honing materials that about cover the need.
- **The bound** is 5-7% under what is paid at +4% with nothing owned, 10-17% with honing materials (20-32% with 30 times the need), 6-16% with cores. How much of that can be gained is not known.

### Owned uncut astrogems

*Older code: the figures are from before the planner's two faults were dealt with (gap 2).*

In `plan` (`Pile`): the pile is cut first, before anything is bought, and buying goes on from what it gave.

**Cut each gem against what is really still to pay,** by the needed CP left once the gems after it have given what they do on average (`gate piles`, "real"). The simpler rule is one price of CP for the pile: what the last 1% CP of the plan costs, worked out once more with the pile's own gain taken off the need.

Gold saved by a pile (34 accounts with a core, infused to 1M, 12 piles each, 1 epic to 2.5 rares to 6 uncommons), real / by the rule:

| | Nothing else owned, +1 / 4 / 8% | Western stock |
| --- | --- | --- |
| 12 gems | 5 / 5, 2 / 2, 1 / 1% | 6 / 6, 2 / 2, 1 / 1% |
| 60 gems | 18 / 13, 7 / 8, 4 / 4% | 19 / 15, 9 / 8, 4 / 5% |

- **They differ only where the pile nearly reaches the target by itself.** There the rule can decide to cut nothing, trusting the pile to do it.
- **One fixed price is bad:** at 1.5M a %, a pile of 60 makes +1% dearer, by up to 48% with nothing owned and 119% with a Western stock.
- **Buying after a pile** costs what it does in the played runs from the same gain on, within 3% (`gate after`: 34 accounts, 4 piles of 60 each, really bought on for up to 1% CP). Without counting what the pile gave, it would look 25% too cheap.
- Cutting 60 gems costs 9k to 166k and gives 0.6 to 1.3% CP, at 30k to 4M a %. Past 300k a % little is added.

**Pooled means lean on the dearest accounts,** the few over 12,000 CP. Known faults: "State and gaps".

**Polishing is no choice to optimize** (user, 2026-12-24): copies that drop are used, the gold is negligible.

To redo, with `gate` = `cargo run --release -p hf-cp --example gate --`, times on 48 cores:

- `gate runs 16 5e6 > results/runs.jsonl` (24 minutes), first
- `gate stocks results/runs.jsonl 8 32 > results/stocks.jsonl` (55 minutes; `paid` is the score since 2026-12-25), `python summary_stocks.py results/stocks.jsonl`
- `gate owned 30 > results/owned.jsonl` (32 minutes), then `OWNED=results/owned.jsonl gate piles results/runs.jsonl 12 > results/piles.jsonl` (35 minutes), `python summary_piles.py results/piles.jsonl`; `gate after 4 1.5e6` (9 minutes)
- The first test's `orders.jsonl` was made by a mode that is gone; `summary_orders.py` still reads it.

### Judging a policy

**A play is mostly luck:** its gold varies by about 30 / 25 / 17% of the mean at +1 / 4 / 8%. So `play` gives a **score** beside the gold: the same mean with the luck taken off. Proved for any policy in `../theory/` (section 7, `Measuring.lean`); built 2026-12-25.

**How:** at every random step, what the plan says is still to pay after the result that came, less the mean of that over all results, is taken off.

- **`Luck::pick` (`luck.rs`) does the draw and the mean from one list of chances,** which is what the proof asks for. Every random step has to go through it: a streak's tap, an upgrade, a phase rise, a roll of lines, a gem run. The guess may be bad, it only leaves more noise.
- **Luck is by what it is for** (a piece's level, a slot's nth infusion), not by when it is drawn, so policies compared on one case meet the same luck.
- **Every case has its own luck** (`Luck::new(case, play)`), so errors of cases add up as independent.

**Checks** (`play_check every`: every way a play of some steps can go, up to 12,096 ways; 2,983 cases of honing by all four ways of planning again, infusion of both kinds and gems, 10 accounts):

- The mean score is the mean gold to rounding (1e-10 at worst), with the plan's guesses and with senseless ones.
- Chances wrong by 2% in the mean are caught, except in 36 gem cases where no result differs in the guess.
- Rolls of lines are thin: up to 2 infusions in a row in 14 cases on 3 accounts, one in more.
- Whole plays at +4%, the present code, 400 on each of 40 cases, set beforehand: gold less score +0.19 ±0.25%, no case over 2 standard errors off. Earlier runs, on partly the same luck, hinted at 1 to 2%; it did not come back on fresh luck.

**Noise,** 40 accounts by 4 stocks, half of the 160 cases, 8 plays or more each (`play_check noise`), median case (older code, `results/play_noise.jsonl`; `play_noise_after.jsonl` gives much the same):

| | +1% | +4% | +8% |
| --- | --- | --- | --- |
| Gold of a play varies by, % of the mean | 30 | 24-27 | 16-17 |
| Score, first plan kept | 0.0 | 0.5 | 0.7 |
| Score, planned again by streaks | 0.1 | 2.1 | 1.0 |
| The same, worst tenth of cases over | 7 | 7 | 3 |
| Difference of streaks to the first plan, on the same luck | 0.0 | 0.9 | 0.4 |

So a case at +4% by streaks takes about 100 plays for 0.2%, where gold alone takes 15,000.

**What it already shows** (the stocks are 0, 0.3, 1 and 3 times "enough", so not comparable with the sweep above):

- **Planning again saves** 0.2 / 0.7 / 0.4% (±0.12 / 0.12 / 0.04) by streaks at +1 / 4 / 8%, 0.2 / 0.3 / 0.2% by upgrades, 0.3 / 0.5 / 0.3% by taps; 1.3 / 1.2 / 0.6% by streaks before the first plan was made better (next section). `saved`, the sum by the plans' means, gives the same within 0.02 points. By taps can do all that streaks can, so it must be planned worse where it saves less.
- **The plan was too cheap** by 0.2 / 0.8 / 1.1% (±0.2 / 0.15 / 0.1) against the first plan really kept. `Paid::along`, the score so far and what the plan says is still to pay after every turn, shows where a plan is wrong: it was the bracelet, the last slot (next section).

**When using it:** set the number of plays beforehand (never by time or by what came out), and play a policy picked as the best of many again on other luck.

To redo: `cargo run --release -p hf-cp --example play_check -- every results/runs.jsonl` (`TURNS`, `MOST` seconds a case) and `noise results/runs.jsonl 8` (`EVERY`, `CP`, `LUCK`, `NEED`, `WAY`; 3 minutes), then `python summary_plays.py every|noise|saved <file>`.

### The search for sure sets, and the steps before them

Two faults of the plan, dealt with on 2026-12-25.

**More stock could make a plan dearer** (23 of 2,720 cells with 1.25 times the stock, up to 15%). A sign of a search that missed cheaper sets everywhere, by 1 to 4% pooled, 30% at worst: which sets come up jumps about with the prices, so what counts is how many prices are tried near good ones.

- `Sure` now tunes prices as before, then tries prices near those of the best plan of every need (5 passes, ever nearer), then swaps levels and juice about the best sets.
- **On accounts it was not chosen on** (340 cases): plans 0.3 to 0.5% cheaper pooled from +1% on, 3% below, by up to 21%; none dearer; more stock never dearer.
- It takes 1.4 s instead of 0.7, though a set of prices is tried 3.5 times faster (joined uses by piece, one pass for all needs).
- **Prices by the chance that the owned run out,** the true marginal cost, did not help: worse than tuning by use, and hardly better after it.
- Planning again takes prices at least 0.5 apart in ln, or all would be nearly the same: 0.02 to 0.1% cheaper.

**Just short of a step looked nearly free.** What sure upgrades cost goes up in steps, for one account by 4.8M within 0.02% CP. Two things blurred them:

- **The groups of near sets of lines (the larger part).** The last slot was left or not by the mean of the group a set is in. Where a step runs through a group, its mean can be over the step and the set itself under it. More than half the plays shown of that account paid the whole step so, and it shows in `along` at the bracelet: +2.9M on a plan of 4.1M.
- **A line drawn across each step** in the curve of what is still to pay. It shows at honing: +0.3 ±0.3% of all plans at +4%, so hardly measurable.

This bent decisions and the plan's own figure, never the score: the curve is only the guess there, and a bad guess leaves noise, not bias. What each of the two changes below saves was not measured apart.

- What sure upgrades cost is now kept every 0.001% CP and never read too low (`Need`, second part).
- **A slot is left by its real lines,** and one more infusion is valued by what may really come. Both or neither: against the mean of the group a set is in, a set a little under it is infused for ever.

**Both together** (`play_check noise`, 80 cases, the same luck before and after):

| | +1% | +4% | +8% |
| --- | --- | --- | --- |
| Gold paid saved, first plan kept | 1.0 ±0.1% | 1.0 ±0.6% | 0.8 ±0.1% |
| Planned again by streaks | -0.1 ±0.2% | 0.5 ±0.7% | 0.6 ±0.1% |
| Plan over what is paid (first plan kept), before / now | -0.2 / -0.4% | -0.8 / -0.4% | -1.1 / -0.7% |

- **With planning again there is less to gain:** it made up for much of the poorer first plan. At +1% nothing is gained.
- **What is left of the optimism** is again the last slots: near sets of lines are one group to the plan. Groups a third as wide (`WIDTH`) save 0.15% at +1% and settle nothing at +8%. Pricing a group by its sets' mean cost turned the plan too dear instead and was no cheaper to play. Neither is kept.
- **The groups are worth keeping.** Time by width, 8 accounts, one thread; gold paid at +4% is the same within 0.2 to 0.3% at every width (13195 not among them):

| Width, % CP | Groups a slot | Planning, nothing owned / stock | A play with stock |
| --- | --- | --- | --- |
| 0.1 (now) | 44 | 0.5 / 2.2 s | 0.06 s |
| 0.03 | 117 | 1.0 / 5.2 s | 0.08 s |
| 0.01 | 283 | 3.2 / 24 s | 0.25 s |
| None | 1,400 | 15 / 279 s | 1.9 s |

- **If it matters later:** split only the groups that a big step runs through. Not tried.
- One account (13195, near the top) makes most of the noise at +4%. Its largest step within +8% is 7M; for most accounts it is under 0.2M.

### Growth coins and selection chests

*Older code: the test is from before the last slot was fixed (gap 2).*

`chests.rs`. A chest is owned stock that turns into one of its options, so it is split before anything is planned; when best to open one is not looked at. Coins are chests of fractions: 20 coins I give 6 destruction, 60 guardian, 1 fusion, 0.16 accessory or 0.053 treasure cores; 150 coins II give 3 accessory or 1 treasure core.

**The rule** (`splits`): plan with a handful of splits, 17 on average, and keep the cheapest plan.

- All for one option, each option once.
- What honing would use if it brought 1/4, 1/2, 3/4 or all of the needed CP: shortages filled by gold worth, the rest to either core.
- The same uses scaled up until the coins are spent. Without these the rule piles coins on cores where far more honing pays, up to 61% dearer.
- Once more from the best plans found.

**Test** (`gate coins`, 2026-12-24, before the last slot was fixed; 40 accounts infused to 1M, 6 stocks, 3,000 to 100,000 coins I and what the Western states' own materials give, 800 cases, 32 plays). Gold really paid saved by the coins, and how much dearer the plan is with every coin put into guardian stones (worth most on the market):

| Owned | Coins I | Saved, +1 / 4 / 8% | All guardian, +1 / 4 / 8% |
| --- | --- | --- | --- |
| Nothing | 3,000 | 20 / 5 / 2% | +2 / 0 / 0% |
| Nothing | 30,000 | 45 / 21 / 11% | +35 / 9 / 3% |
| Western | their own | 12 / 6 / 3% | +10 / 5 / 2% |
| Western rich | their own | 7 / 11 / 7% | +10 / 12 / 8% |
| Western | 30,000 | 19 / 14 / 9% | +16 / 12 / 6% |
| All cases | | 21 / 14 / 10% (±0.7 / 0.4 / 0.2) | +15 / 10 / 6% |

- **Coins matter,** about 12,000 (the median of the Western states) save 3 to 12%.
- **The rule is as good as the best of all 70 splits into quarters:** within 0.1% pooled. Over 5% dearer in 6 of 2,400 plans, the worst 16%, all on accounts under 2,700 CP. It takes about 33 s a case on one core.
- **Guardian stones only while few coins and few stones are owned.** With more, most go to destruction and fusion, about a fifth to accessory cores, next to none to treasure cores.
- **Coins II go to accessory cores:** all of them there is within 0.1% pooled of the best split (720 cases). At +4% on a Western stock 30,000 save 8%, 100,000 18%. Karma alone was seen to give 48,000 and 122,800 (`AI notes/Game/Part 2 update.md`, Gaps); the test accounts own none.
- **A coin saves far less than its market worth of 33 gold** once there are many: at +4% with nothing owned 25 gold at 3,000 coins, 14 at 30,000, 7 at 100,000.
- **Assumed:** loose Destiny Shards give 3 coins per 1,000, as character-bound pouches do. The notices say they become coins, but no rate was found. Tradable coins, which sell at a fixed 10 gold, are treated as bound ones.

`Sure::more` also looks at the prices of the plans without the coins, so that coins never make a plan dearer.

To redo: `gate coins results/runs.jsonl 4 32 > results/coins.jsonl` (75 minutes on 40 cores), `COIN=2 gate coins results/runs.jsonl 10 32 > results/coins_two.jsonl` (27 minutes), `python summary_coins.py <file>`.

### Middling stocks

*Older code: both the small cases and the whole characters are from before the planner's two faults were dealt with.*

The hard case: enough owned to change the plan, not enough to finish it (user, 2026-12-24: don't trust success at the two ends). Solved exactly on small cases, to see what is lost and where.

**Cores** (`gate_small`: 2-3 real slots, several infusions as one step, line sets in 9 bins, the phase rising twice at most; 1,440 cases, every number of cores up to 600 infusions' worth). Gold over the best play in any order, pooled / worst tenth of cells:

| Cores owned, of what would be used if free | One price for cores (the old rule) | Cores in the state, slots in a fixed order | The old plan | The bound |
| --- | --- | --- | --- | --- |
| None | 0 / 0% | 0 / 0% | 0% | -7% |
| 0.3-0.5 | +3 / 11% | +0.2 / 1% | -3% | -10% |
| 0.5-0.75 | +3 / 12% | +0.3 / 2% | -4% | -11% |
| 0.75-1 | +3 / 11% | +0.3 / 2% | -5% | -12% |
| 1-1.5 | +2 / 7% | +0.2 / 1% | -3% | -11% |
| Over 3 | +0.2 / 2% | +0.1 / 1% | 0% | -7% |

On whole characters (`gate stocks`, 160 plays, the 4 middling stocks with cores: 480 cases), cores in the state against one price (both by an older `play`, which counted gems about 1% wrong; with the present one the plan is within 0.6% of what is paid at every target):

| Target | Gold really paid | Plan against paid, before / now | By stock and how far infused |
| --- | --- | --- | --- |
| +1% | -3.7% (±1.1) | -9 / +2% | up to -8% |
| +4% | -1.3% (±0.7) | -4 / +1% | up to -5%; infused to 3M nothing to gain |
| +8% | -1.0% (±0.5) | -3 / 0% | up to -4% |

Clearly dearer (2 sigma) in 4 of 1,440, cheaper in 108.

- **The price was the fault, not the order.** Going back to a slot or changing over at any time saves next to nothing.
- **The bound is loose, most at the kink.** Don't read the gap to it as something to gain.
- **Merging near sets of lines is fine to plan by, not to play by:** with sets within 0.1% CP taken as one, a slot can seem to reach the target and fall just short, and the next sure upgrade cost one account 1.4M more. `play` sorts the sets anew at each slot's turn by what they are worth on the character as it is, never one that reaches the target with one that doesn't (`Slot::turn`), and decides every infusion on that. The site must check the real CP too before it says stop.
- Two treasures at +1 and +4% are the worst: 5-7% lost by the old rule.

**Honing** (`honing_small`: three real upgrades of 12% or more a tap and purchases, any order, juice or not, giving up at any time; 80 cases a cell).

**A plan is played in streaks,** as the game's consecutive honing (`AI notes/Game/Part 2 update.md`) lets a player: one piece, no juice or all of it, until it succeeds or something owned runs out. Only then is it planned again (`Within::Streak`).

- **The button itself costs nothing.** A failed tap tells nothing new, Artisan's rises by a fixed amount, so streaks of chosen lengths can play any plan by taps. Only the number of choices matters.
- **No juice or all of it is enough:** at most 0.3% dearer than the best mix of any level from +8 on at market prices, 1.9% with juice at a quarter to twice its price.

Gold over the best play by taps, pooled:

| Materials owned, of the need | Best, chosen again when a streak ends / only at a success | Planned again when a streak ends / after each tap / each upgrade |
| --- | --- | --- |
| **One upgrade's worth of CP:** none | 0.1 / 0.1% | 0.1 / 0 / 0% |
| 0.25 | 0.2 / 2.6% | 1.8 / 1.7 / 2.4% |
| 0.5 | 0.3 / 6.0% | 4.3 / 4.0 / 5.7% |
| 1 | 0.7 / 5.1% | 1.9 / 1.3 / 4.2% |
| 1.5 | 0.9 / 4.6% | 1.7 / 1.1 / 3.1% |
| 3 | 0.1 / 0.1% | 0.1 / 0 / 0.1% |
| **Two or so:** 0.25 | 0.1 / 2.4% | 0.2 / 0.2 / 2.0% |
| 0.5 | 0.2 / 3.2% | 1.5 / 1.3 / 2.7% |
| 1 | 0.5 / 2.8% | 0.8 / 0.6 / 1.7% |
| 1.5 | 1.6 / 3.0% | 2.1 / 1.1 / 2.1% |
| 3 | 0.2 / 0.8% | 0.7 / 0.1 / 0.5% |
| **All three and more:** any | 0 / 0.3% | 0.1 / 0.1 / 0.3% |

- **Stop when something owned runs out,** not only at a success: it takes a plan from 1.0-2.0 choices to 1.1-2.3 and most of the loss away.
- The cases are small (11-200k gold for one or two upgrades).
- **Giving a piece up** is only looked at after a tap on it. Allowed at once, two pieces can be given up for each other for ever.
- **Swapping levels and juice about** near the best sets is part of `Sure` now.

To redo: `cargo run --release -p hf-cp --example gate_small -- 2` (and `3`), `EVERY=5` for every fifth case, then `python summary_small.py <files>`; `--example honing_small`, then `python summary_honing_small.py <file>`.

## Data

| `data/` | What |
| --- | --- |
| `tables.json` | Every number of the systems, each part marked client, official, datamined, derived or community |
| `weights.json` | The CP weights, written by `weights.py [tag]` from a client in the game files' history (`AI notes/Game/Game files.md`). Run it again after a patch |
| `sources.json` | What requests, compass, Paradise, Guardian Frontier, Ark Booster and the shops give, written by `sources.py [tag]` from a client. Run it again after a patch |
| `prices.json` | Korean prices, written by `prices.py` from what the site's collector stored in D1 (read only; needs wrangler signed in). First-day prices: they still move a lot |
| `characters.json` | 381 characters without names, with every infusion and polishing line by slot and every astrogem worn, written by `profiles.py` from `ignored/part2_kr/chars` |
| `accounts.json` | The test accounts, written by `accounts.py`, read by `accounts.rs` (below) |

- **Infusion lines:** all lines and phases on the pages add up exactly with the table.
- **Accessory scrolls** of grade 6 to 1 are phase 1, 3, 5, 7, 8, 9, with the same lines on every accessory. Seal scrolls have 21 grades, phase 1 to 11.
- **A scroll sets the slot's phase and lines and clears its xp,** so it is a starting point: buy it before infusing.

### Test accounts

40 DPS (CP 1,031 to 13,259) and 20 supports (1,288 to 13,195), a third of each held out by whole rosters: for the last check only. `cargo run --release -p hf-cp --example accounts_check` lists them.

- **Real:** the whole character, exact in CP (0.0005% off at worst). Its astrogems add up to the grid shown on all 381 pages, 4 a core at most, so up to 24. The exact packer finds at most 0.19% CP more in them than the player did.
- **Seven stocks each:**
  - **Two real ones** (`western`, `western rich`): saved states of Western accounts, the honing level the same or as near as there is (2-3 off on average, 12 at most, since a third of the accounts are honed less than any state). Converted as the patch does. Three states with amounts that look typed in (over 15M gold) are left out. They hold no infusion cores.
  - **Made up from a need:** half, just enough, double, each material 0.1-10 times, and nothing. The need is 2 more levels on 3 slots, half without juice and half with all of it, and 300 cores of each kind.
- **Made up, as pages don't show them:** 1-8 tuning stones of each kind, copies for 2-5 slots, 6-30 uncut astrogems.
- **Targets:** 1, 2, 4 and 8% more CP, the next raid and the next reward tier, up to 60% more.
- **Only 11 rosters have a support** that can be used, so what holds for supports is less sure.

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
