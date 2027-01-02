# combat-power-gate

Reach a target combat power (CP) for the least gold on average, for a DPS or a support under Part 2 (live in Korea since 2026-12-23, in the West from 2027-01-20). What is next, and how: `PLAN.md`. The game systems: `AI notes/Game/Part 2 update.md`. Why this problem first: CP gates content in Part 2.

## Status

- **Ongoing.** Last checked against code and data 2026-12-28, gems and the score 2026-12-31. Research code, not used by the site. Research and learning come before a usable product (user).
- **Can be relied on:**
  - **The CP model, costs and odds,** checked against the client and on characters before and after upgrades ("To recheck").
  - **The score,** for comparing policies within this model: any policy, not only the planner's ("The game apart from the policies").
  - **The planner's figure** to under a percent: right on average at +1% CP, 0.6 to 0.7% too cheap at +4 and +8%, more next to a big step of cost; 1% too dear on average where something is owned (gap 7), up to 10% with very many owned cores (gap 5b); 0 to 2% too dear for large targets.
  - **How near it is to the best any policy can do:** within 2% with nothing owned and no gems bought, proved. Over six stocks 6 / 5 / 3% are open at most at +1 / 4 / 8% CP without gems, 9 / 7 / 5% with gems bought by our three rules, 20 / 11 / 7% by any ("How far from the best").
  - **The order of play:** worked out for each player by one rule from measurements, with nothing learned from accounts, within 0.3 to 0.4% of trying orders out in full ("In which order"). On the systems as they are the order hardly matters: one plain fixed order is only 0.2 to 0.3% dearer. One system after another costs next to nothing, if honing on owned stones is a part of its own.
  - **Owned astrogems,** free or for gold to cut, are part of the plan ("Owned astrogems").
  - **Bought astrogems from any starting grid,** bare to perfect: three rules without learned numbers, the best for a target taken; a book of cuts and a packer that serve all of them ("Buying astrogems"). Until 2026-12-31 one rule and a book made on the test accounts, up to twice too dear on weak grids.
  - **Owned stock has to be counted,** cores as part of the state. Honing with owned materials is played by tables of its own, which saves 0.5% over replanning by streaks on average, 1 to 2% where the materials about cover the need, up to 15% on single accounts, more where juice is dear ("Honing with owned materials").
  - **Owned scrolls, books, manuals and skill gems,** bound or for sale, by fixed rules and prices ("Owned things bought whole").
  - **Boxes to choose from, growth coins, token shops and bundles for gold,** opened as late as possible ("Chests and other sources").
  - **All this at other prices too:** those of 2026-12-25 and four shuffled sets ("Other prices").
- **Every figure with bought gems made before 2026-12-31** is by the old rule and book. On the test accounts little changes ("Buying astrogems"), on weaker grids a lot.
- **Tables of 2026-12-27** ("Owned materials", "Other prices", and "How far from the best" without gems) are by the planner of then, which tried orders out by plays and chose between two ways to buy gems. The present one is simpler and about 0.5% dearer in all: 0.4% for the order, 0.1% for the gems.
- **Recheck before building on it:** every section marked "Older code", and anything resting on first-day prices.
- **Several sessions may work here:** re-read this file before writing, and check a claim against the code or data before relying on it.

## How to test a method

- **Made-up cases first, the player accounts once at the end** (user, 2026-12-28). Don't chase gains on the accounts: players had just moved to the new systems, and what holds for them won't once they have settled in. Make up what is owned, how far each system has come and prices, and whole systems with the game's pattern: cheap, quick and sure at first, dear, slow and random later.
- **Fewer learned constants count for more than a better figure** (user, 2026-12-28). A rule tuned to today's players and prices is not what is wanted. There is no goal for how near the best a policy has to be, and how long it takes matters only once it goes into production.
- **Test where owned stock runs out partway** (user: "a very important weakness we must address"). A method right with nothing owned and with plenty owned can be badly wrong between, neither mostly using nor mostly buying. Sweep owned / needed through 0.25-3 and report that range by itself, not only pooled. One price for owned cores looked fine at both ends and lost 11-12% in the worst tenth of small exact cases between ("Middling stocks"). The old juice optimizer had the same weakness, handled there.
- **Gem rules on the whole ladder of grids,** from none to perfect (user, 2026-12-31: "covering typical player range is not enough"): `gem_score cost`. The test accounts showed nothing of a rule that was up to twice too dear.
- **Solve small cases exactly** when there is a gap to a bound, to tell a bad policy from a loose bound ("Middling stocks").
- **Judge by the score** (`Paid::score`, "Judging a policy"), never by planned cost alone.
- **Set the number of plays beforehand,** give each case its own luck, and compare policies of a case on the same luck.
- **Say plainly when an earlier claim turns out wrong:** several have.

## Scope (user, 2026-12-23)

- **DPS and supports,** and only systems with data, filled in as well as it allows.
- **Counted as upgrades:** honing, skill gems, relic engraving books at market price, astrogems (uncut ones can be bought), infusion, accessory scrolls, and polishing as far as owned gear copies and tuning stones go (they can't be bought).
- **Left out:** base attack from companions, infusion controllers. Engraving slot levels and seal scrolls can't be bought either, but count where owned ("Owned things bought whole").
- **Every scroll of a grade holds the same.**
- **Silver isn't counted.**
- **Korean market prices, held constant for now,** tests also with shuffled ones. The cheapest listing, however many are bought: only gem listings could run thin, and there pheons are nearly the whole cost (user, 2026-12-24).
- **Honing materials may have several prices** (user, 2026-12-31): what is owned but could be sold counts at what it sells for, and listings by how many there are at each price ("Several prices for a material"). No data on listings is loaded yet, so all figures here are with one price.
- **Pheons count as gold.** Buying an uncut astrogem takes 3 / 6 / 12 by rarity (uncommon, rare, epic) and an accessory scroll 35, whatever its grade (`ItemTradeCharge` in the client; a player's post agrees for scrolls). Nothing else here has a fee. A pheon is 8.5 crystals (user), about 2,020 gold at 23,800 for 100 crystals (Korea, 2026-12-24; NAE about 24,000), so a scroll is 71k over its listing. `system.rs` adds it. For a newer price: the Korean one from https://loatool.taeu.kr (LOSPI, by hand), else NAE's.
- **CP past the target is worth nothing,** as before.

## State and gaps (2026-12-25)

**What there is:** a planner for one account, a target and owned stock (`Sure`, `Rule`), the policy it stands for played for real (`play`), and a scorer proved unbiased that tells two policies apart in tens of plays (`Luck`, `Paid::score`). Charts of the results for the user: https://claude.ai/artifact/AeN6sbqHTPWcWijdTjtvvZ (made by a script that is not in the repo). The policy as a whole for the user, on four recorded plays: https://claude.ai/artifact/Ktq56i3BVSqJNdL3j46gpc (2026-12-28). How a play is scored: https://claude.ai/artifact/7nruQmG4EnscB4ZkJdk6Re (its order of play and its honing are those before 2026-12-27). The sources of both are only there; the plays were recorded with logging that is not in the repo.

Average gold for the full plan, with the stock of a Western account like it, cheap infusions (1M a % CP) done first:

| Account | +1% CP | +4% | +8% |
| --- | --- | --- | --- |
| DPS, 1,979 CP | 13k | 53k | 151k |
| DPS, 3,590 CP | 37k | 623k | 1.9M |
| Support, 5,003 CP | 89k | 785k | 2.1M |
| Support, 7,550 CP | 492k | 3.1M | 8.6M |
| DPS, 11,227 CP | 292k | 3.3M | 9.2M |
| Support, 13,195 CP | 1.5M | 6.3M | 15.5M |

Honing by tables, 200 plays: `CP=1979,3590,5003,7550,11227,13195 ONLY=21 GROWN=1e6 gate stocks results/runs.jsonl 8 200` (15 minutes on 16 threads), `paid` in what it prints.

**Gaps in what is measured:**

1. **Astrogem luck is small now, not gone.** A plan was off by 0.2% (mean square) from the luck of its gem runs, under 0.4% for nine in ten and 1.1% at most, at every target (`play_check error`, 68 plans, 2026-12-26, one set of runs). Plays are scored over all runs ("Judging a policy"), so there the number of runs decides.
2. **The tables of 2026-12-24 are out of date** (Everything together, Middling stocks on whole characters): made by the planner before its two faults were dealt with and with 16 gem runs an account shared by plan and plays, and their ± on gold paid, pooled over accounts, are too small, as the cases shared their luck (2.4% where 1.0% was given, on the one cell looked at). Large effects should stand, differences of a percent or two may not. Coins, done again on 2026-12-26, came out the same within 1 to 2 points.
3. **The scorer on infusion** is checked by exact walks of up to 13 infusions in a row, from one slot at small needs; longer plays only by gold against score.
4. **Nothing is tested on the held-out accounts** (kept for the end). Newer and shuffled prices change no conclusion ("Other prices"), but what things cost does move. Prices moved a lot in the 36 hours after `prices.json` (to 2026-12-25 06:00 UTC): infusion cores -25 to -35%, needles -35%, embers +22%, skill gems of level 7-11 about -10%, scrolls of grade 4 +35 to +49% and grade 5 up to 3.4 times (before pheons), chaos epic astrogems from a tenth to twice. `runs.jsonl` has the prices in it, so new prices need new runs, not a new `ways.bin`.

**Gaps in the planner:**

5. **How far from the best** is known to 2% only with nothing owned and no gems bought ("How far from the best"). With materials owned 4 to 10% are open at +4% and 3 to 8% at +8%; with gems bought and nothing owned 4 and 3% by our rules, 8 and 5% by any. Much of that is the bound's own looseness. For bought gems alone the best of our rules gets 98% of the best at 1M a % in an exact game with two real cores ("Buying astrogems"): under 1% of a whole plan, as gems save about 14% of one.
   - **5b. With 10 times the cores and more the plan's figure is too dear,** by 2 to 10% pooled and up to 17% on one account (11,227 CP at +8%, 30 times the cores): it follows cores in too few steps ("Owned materials"). What is paid is not touched.
6. **Just short of a big step:** about 2% of plays at +4% still pay over 5% of the plan more at the last slot (0.24% of the plan on average, 0.56 before). The plan prices near sets of lines as one group.
7. **No plan knows that some honing is done early** ("In which order"), so there the plan is as much too dear as that saves. The plan made anew after it doesn't know that honing is played by tables, as the first one does (`Sure::tabled`).
8. **Going back to slots and gems** is part of a play ("Going back"), but no plan knows of it.
   - **8b. Next to the most CP there is, a plan can still pass where a play in a hundred ends short:** the last plan is checked by 64 plays there (over 0.8 of the most), 12 elsewhere. Seen at 1 in 128 for 6,326 CP at +70%.
   - **8c. Owned astrogems are cut at one of four prices of CP,** each a set of runs of its own, the best one taken ("Owned astrogems"). Hardly a gap: cutting each against what is really still to pay, one gem ahead, is no better pooled, though over 2% cheaper on a few accounts.
   - **8d. Three rules for buying gems, the best for a target taken** ("Buying astrogems"). With one core solved exactly 3 to 5% of what gems save is left at 1M to 3M a %. On whole weak grids a plan can still be some percent too dear, as no rule knows the target.
   - **8e. The search doesn't know of several prices** ("Several prices for a material"). Costs, tables, plays and the bound count them right, but what is looked for is as it was for free stock: prices tried go down to a thousandth of the market's even where nothing is free, and are tuned by use over the whole stock, not up to each rise. "Owned stones" of the honing that goes first are all those under the market's price, listed ones too. And the tables follow the whole stock in 8 or 16 steps, so many listed units make them coarse. Not measured rigorously: with "enough" to sell at 95%, plans that see it paid 1% more at +4% than plans that count only the free part, within what 10 plays an account can tell.
   - **8f. Infusion cores have one price,** free until they run out, then the market's (`Slot::over_cores`, `Seen::work`, `measure::infused`, `PARTS` in `bound.rs`). `Market::lots` holds honing materials only, so that none can be given by mistake. Skill gems and books can have several prices (`Market::whole`), scrolls an owned one each. To be taken up again: cores and uncut astrogems. The most there is to gain for who leaves out cores that would sell at 95%: 0.9 / 1.6 / 1.5% at +1 / 4 / 8%, 4% on one account (every core 5% cheaper, 40 accounts infused to 1M, nothing owned, no gems bought). What counting them as free loses isn't measured. Of owned uncut gems only epics have a selling price that matters, 4k to 12k.
   - **8g. Gem runs that end before the target:** one of the runs planned by is enough for `plan_to` to refuse a target that is only dear. Runs to the target don't ("Large targets"). Those of `results/runs.jsonl` end at 5M a % CP, so use them for usual targets only.

**Gaps in the model of the game:**

9. **Not modelled.** By the planner: reset tickets for astrogems, infusion controllers, polishing; `game.rs` has them ("The game apart from the policies"). By neither: Esther weapons in CP (known, not built in) and their polishing, Consecration (not released), cards below a full set, companions, character levels but 70.
   - **9a. Three rules of polishing,** by neither: spare ancient copies dismantled for a tuning stone each (`game.rs` takes them as worthless), special ancient gear (+3 / 6 / 10% of a piece's base effect, passed on by using it as a copy; in CP it lands in the leftover attack %), and a drop of a better grade worn at once, which skips the steps between. `tables.json`, `polishing`. All small next to the rest.
   - **9b. Astrogem fusion and crafting from shards,** by neither (user, 2026-12-26: noted, for later, with the choice of gems). Three gems make one: uncut or finished ones, never mixed, whatever their kind and rarity; odds in the client (`ArkGridGemFusionTable`, `...MaterialFusionTable`, `...FusionLevelPointTable`) and on the official page (`ignored/part2_kr/txt/p_젬_가공_젬_융합.txt`). How a fused gem's points split over its four options and what fusing costs were not looked up. A dismantled gem gives shards: 2 uncut or legendary, 15 relic, 50 ancient; they buy random gems, at a price not looked up. So finished gems nobody wears are worth a little, and the planner throws them away.
   - **9c. Polishing in bundles:** raid extra chests also hold tuning stones and gear copies, which the planner doesn't plan with ("Chests and other sources").
10. **Coins, boxes and shops** are chosen from by `Sources::choose` ("Chests and other sources"). The rate of loose Destiny Shards is assumed (3 per 1,000); what karma and quality give is not known in full, and the test accounts own none of it, though it may be the most.
11. **The West** may have other cutting odds and prices; everything here is Korea's first day. Every scroll of a grade is taken to hold the same.
12. **Test accounts** are first-day characters infused by a rule, not how players will really look in some weeks, and few are supports (11 rosters).

**Gaps before live advice** (user asked, 2026-12-26; times on this PC or Avon, none in a browser):

13. **Gem runs:** 32 to plan by are enough (against 128 or more a plan is 0.02 / 0.01 / 0.02% dearer to play at +1 / 4 / 8%; with 16 0 / 0.13 / 0.10%, with 8 0.02 / 0.25 / 0.17%; 160 cases, 48 plays, by one rule). By all three rules 20 to 60 s of one core. They hold for one grid, one set of prices and one stock of gems only, and with gold-costing gems owned there are four times as many sets. In 41 to 84% of cases gems hardly matter, so those could go without.
14. **`ways.bin` is 43 MB,** too much for a page. 200 ways of the 2,000 (4 MB) are 3.6% of a gem's cost short, 800 2.2%.
15. **All else is quick enough:** the rule for the order adds a few seconds, honing by tables 1 to 3 s a play, 9 at worst, a plan 1 to 5 s (20 at worst, up to a minute for a large target), a slot 1 to 13 ms, more with owned cores, an epic cut from scratch 0.3 to 0.5 s.
16. **The state has to be typed in or scanned:** saved lines, infusions since the phase rose, every gem, the stock. Current prices too.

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

- **Most pages that are off show stats or a base attack that the CP shown was not worked out from:** about 1.8% lower is a temporary 2% base attack; about 3.5% higher is mostly combat stats 160 points short of the usual 3,667. The same character moves between exact and off from one day to the next.
- **The rest is unexplained** (about ten characters, the worst Destroyers). The user takes characters far off the model for errors of the website.
- **"Exact" is given the base attack shown:** `Character::total` puts what gear and gems don't explain into attack %. So the factors are tested exactly, the base attack only as far as that remainder is small (0.24 to 4.1% for nine in ten DPS).
- **Special polishing lines** are exact on the one steady page with them (105 points, 2026-12-25). In game one line of an earring went from no CP to 15 mastery with all else the same: 11,829.75 to 11,864.78, +0.296%, where 2 a point gives 0.300% less what other special points dilute (Memorizer, 2026-12-28).
- **Esther weapons: a factor of their own** (type 13), 400 / 600 / 800 bp for Neo / Giga / Tera, none for the first stage; its rows for higher B are 0. The crate leaves it out. The one character with one is 0.2% off with it, 7.5% without (second page).
- **The season 5 orb (뇌운의 보주) has no CP of its own,** but gives about 4,300 flat attack (4,100 to 4,400 on five characters), 1.2 to 1.9% CP, whatever its power. It lands in the leftover attack %. Where the client says so was not found.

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
| 13 | Esther weapons | A = item, B = 1-6, bp in C, only B = 1 filled |
| 14 | Paradise orbs | flat / 10⁴, per million / 10⁶ |
| 16 | Infusion lines | option (11007 / 11006 relic and seal, skill power / damage; 11017 / 11016 accessories), grade 1-5, phase 1-11, bp in D |
| 10, 11 | Unknown; one row each, DPS only: 1, and 246 like the base | |

`weights.py` reads types 1-6, 8, 9, 14 and 16. The attack and additional damage nodes come from `ArkGridGemOption`, the cores that give stats from `ArkGridCore` and `ArkGridCoreOption`.

### To recheck

The user wants the CP model on game file data checked again. What stands on what:

| Checked (2026-12-25) | How |
| --- | --- |
| The accuracy table above | `cargo test --release -p hf-cp` (all pass, about 1.5 minutes with the build) |
| The 60 test accounts, to 0.0005% | The same run |
| Formula, factor table and orb here match `cp.rs`, `parts.rs` and `weights.json`; the type table matches `weights.py` | Read side by side |
| `weights.json` is what `weights.py` makes of client `kr-2026-12-23` | Made again, identical. The script itself asserts that engravings of a kind, and Order cores of a place and grade, are worth the same; no core or engraving id is left out |
| `tables.json` against that client: honing, infusion, scrolls, polishing, engraving slots, companions; the cutting odds in `cut.rs`; 2,206 numbers | `ignored/part2_kr/scripts/check_tables.py`: all the same |
| What an upgrade adds | Below |
| Exact packer against brute force (30 grids); polishing against the exact best (2-3 lines); sure sets and replanning against brute force | Tests of the same run |
| Tables of "Everything together", uncut astrogems, coins and "Judging a policy" | Their summary scripts, run again on the files in `results/` |

**Characters before and after upgrades** (the same 382 pages on 2026-12-23 and 12-25, `ignored/part2_kr/chars` and `chars_2026-12-25`; 354 can be worked out on both days):

- **149 were exact and then changed; 118 are exact again,** through every system: honing (41 of 53), infusion (55 of 67), skill gems (41 of 49), astrogems (24 of 34), books (6 of 9). Of the other 31, 29 show a base attack or combat stats that moved by themselves, 2 are unexplained.
- **Base attack needs its own test,** as "exact" takes it from the page. Companions are shared by a roster, so the leftover attack % should move as it does for roster mates who changed nothing. Honing: 15 of 21 characters are within 0.003% of that, on gains of up to 10.5%; five others are in a roster where only some moved, one is 0.03% off.
- **Skill gems come out 0.03 to 0.17% of base attack over the model** for a whole set put on. A small flat bonus inside the formula fits better than one attack %, not fully. Too small to matter here.

To redo, in `ignored/part2_kr`: `scripts/refetch.py <folder>` (one page at a time; two lanes take about 17 minutes), `scripts/pairs.py`, `scripts/cpcheck` (cargo, runs `hf-cp` on the pairs), then `scripts/compare.py` or `clean.py`.

Not checked:

- **The meaning of types 10 and 11.**
- **The unexplained characters** and the few supports.
- **Parts of `tables.json` with no client table:** gear base stats, skill gem values, conversion. Pheon charges by item, the coins' rate.
- **The West:** everything is the Korean client and pages of its first three days.
- **Other tables here:** owned materials, middling stocks, infusion, polishing, "What 1% CP costs", the group widths. `results/*.jsonl` is gitignored, so results are on the user's PC only; the infusion figures have no result files (the example prints them), those on buying astrogems are in `avon-run/gems_2026-12-25/` (gitignored too).

## The systems so far

In `crates/combat_power/src/`, for both roles; `cargo test --release -p hf-cp` checks them all (two minutes).

- **`system.rs`**: market prices with a shuffle, owned stock, several prices for a material (`Lots`), a step's cost, and `Rest`, the gold still to pay by ln CP.
- **`honing.rs`**: the best juice at each tap, exactly, and how an upgrade goes, as a `Step`. `Upgrade::ways` lists 3-5 ways from no juice to all of it, to choose from when materials are owned.
  - Artisan's is full once the failed taps' rates sum to 21,500 bp, juice included (client); the sure tap needs no juice.
  - All 8 slots from 0 to 25 take 4 ms at one set of prices, and cost 88M gold at the first day's.
- **`groups.rs`**: honing with owned stones and juice in the state, solved for weapon with vambrace and for the armour ("Honing with owned materials").
- **`astrogems/`**: `Pack`, the exact best grid of some gems and the gain from one more; `Cutter`, the best cutting of one gem by an end table.
  - **Cutting odds and effects are Part 1's** (client). What changed: no extra reroll can be bought any more.
  - **Some gems are free to cut in the West:** roster-bound ones take 100,000 silver a process instead of 900 gold (18 kinds in the Western client of 2026-12-24, none in the Korean one). They come from fusion, which gives tradable gems in Korea (user, 2026-12-28). As fusion isn't modelled, the only difference is whether some of what is owned is free: `Own` in `run.rs` has both kinds.
  - **Reset tickets** are in `game.rs`, not in the cutter, so a gem is worth a little more than the cutter says to someone who has one. The rule (official odds page, `ignored/part2_kr/txt/p_젬_가공_젬_융합.txt`, and `ArkGridGemProcess`): one ticket puts a gem back to how it was right after opening (points, both effects, processes, rerolls, cost) and draws the four options anew. It needs at least one process done and one left. Once a gem, twice on 12 event gems. Tickets can't be traded; a roster gets a few from shops and events.
  - **What a process costs:** 900 gold, 1,800 after +100%, nothing after -100%, never more or less (client and official page).
  - **No reroll tickets:** Part 1 only. `PotentialExtraRerollCount` is 0 on every gem in Korea's Part 2 and the item is gone; it was 1 in the Western client of 2026-12-24. Out of the code too (user).
  - **Exactness:** ln CP is concave in what a grid gives, so its tangent plane bounds every layout, summed factors and stat cores included. Matches brute force on 30 small grids and, with Part 1 weights, the old packer.
  - A grid takes 4-8 ms, an epic cut solved from scratch 0.3 s.
  - **Uncut gems bought without end** (below): `ways.rs` the book of ways to cut, `cap.rs` the prices of finished gems and the most that gems can save, `least.rs` the least that a gain by gems costs, `run.rs` runs of cutting what is owned and then buying; `buy.rs` only what uncut gems cost and can start as.
- **`order.rs`**: which system is next, from measurements of any systems, and **`measure.rs`** those of the real ones ("In which order").
- **`game.rs`**: the game apart from who plays it, and **`policies.rs`** simple ways to play it ("The game apart from the policies").
- **`luck.rs`**: every random step of a play, with its luck taken off ("Judging a policy").
- **`sources.rs`**: boxes, coins, shops and bundles ("Chests and other sources").
- **`infusion.rs`**: one slot, exactly, against a `Rest` (below).
- **`purchases.rs`**: skill gems (`skill_gems.rs`: bought, a jump of several levels at once, or fused, with the old one sold for it at 95%) and relic books; `frontier` is the exact cheapest set for every gain, with what is owned or listed cheaper. `raise_slots`: manuals. **`items.rs`**: what is owned of all these and of scrolls ("Owned things bought whole").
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

**Pheons are most of the price:** 3 / 6 / 12 for an uncommon / rare / epic, so 6k / 12k / 24k gold on top of listings of about 0 / 0.1k / 4-12k. An opened gem can be thrown away without a process, and the first four options can't be rerolled (user, 2026-12-24; the cutter has both). Uncut gems are sold by kind and rarity; the two effects show only once a gem is opened (client). Results are for the 34 accounts with a core that are not held out.

**How they are bought** (`run.rs`, 2026-12-31): the kind of gem that gives most for its gold at the break-even price, the least gold per 1% CP that any buy comes to, until that is more than CP costs elsewhere. What a finished gem counts for is up to a rule, and there are three (`Rule`), none with a learned number:

- **Now:** what it adds to the grid as it is. Blind to a core's next step, which takes several gems, and buys cheap ones that are soon replaced.
- **End:** its price in the end (below), whatever it adds now.
- **Plan** (`plan.rs`): how much better a grid can be finished with it: the best grid of own gems and any number of bought ones, each at what it takes to buy and cut until one as good comes. Exact under the packer's plane, checked by brute force.

**Each has a set of runs, and the plan takes the cheapest for its target.** No rule is good everywhere: by grid and target the worst costs up to twice the best. Test on a ladder of made-up starting grids (`gem_score cost`): cores of every grade or mixed, with no gems, the best of 12 to 200 random ones, and perfect ones less 24, 6, 2 and 0 levels; targets of +1 / 4 / 8%, CP dear enough that gems are worth it. Dearer than the best of the rules tried, mean over cases:

| | All | Weak grids only (none, best of 12) |
| --- | --- | --- |
| Now alone, as until 2026-12-31 | 13% | 25% |
| Plan alone | 5% | 6% |
| Now and Plan | 2% | 5 to 7% |
| Now, End and Plan | not run in full | 3 to 5% |

- **Against the old rule and book** on 77 cases with epic and ancient cores: 8.6% cheaper on average, 24% from middling grids (best of 40), 56% at best, 4% dearer at worst.
- **In whole plans on the test accounts** it is 0.2 / 0.7 / 0.0% cheaper at +1 / 4 / 8% (±0.2, 28 cases by 32 plays), up to 11% in a case, in none clearly dearer. Against the table of 2026-12-27 (240 cases, 64 plays) it is 0.8 / 0.2 / 0.2% dearer (±0.2 / 0.2 / 0.1): that is the simpler planner of 2026-12-28, not the gem rules. On six of the accounts that got dearest, the commit before the gem rules is already 2.1 / 0.5 / 0.3% dearer than that table, and the planner now within 0.1% of that commit (29 cases, ±0.5 / 0.3 / 0.2). Compare with a build of the commit before, not with an old table.
- **The test accounts hide what it is worth elsewhere:** few of them are next to a core's step. So test gem rules on the ladder, not on accounts.
- **A run ends after 24 gems in a row that add nothing** (`PLACES`): End and Plan can go on gathering spares for ever.
- **Tried and left out:** looking ahead with two learned numbers (85% by the price in the end, at 1.5 times the break-even price; "ahead" in older notes): 2% better on weak grids beside the other two. Up to four more typical gems, with the target known: the best at +1% next to a step, but five times as slow. Always buying at one price of CP, or at that at which the plan just reaches the target: dearer nearly everywhere.

**Spares.** Keep what falls out of the grid. Three spares a side, the best by price. With none, 12 to 19% of what gems save is lost where buying stops at 0.6M a %, 5% at 2M, 3% at 5M; two to six are alike.

**Prices of finished gems** (`Cap`). At a price of CP each side of the grid has a price for a slot, a point of willpower and a core point, such that no uncut gem is worth more than it costs. At 1M a % on a middling grid: about 550k, 90k and 155k. They do two things:

- **They cap what gems can save, whatever is done** (`../theory/`, Proposition 8, proved in Lean; `Cap::certain` solves the cuts exactly). About a second for an account and a price on 16 threads. The proof covers what the code computes, not the code. Against the code: a small game with every state solved, and plays on 34 accounts at 3 prices of CP, none of which saves more than the cap.
- **They say what a gem is worth once buying is done** (Proposition 9: exact if all places were alike). Real cores aren't alike, so counting a gem 100% by them loses up to 21% on an account.

**The least that a gain costs** (`least.rs`, `../theory/` section 8.4; `gate least`). At fair prices of finished gems a gain costs at least the cheapest real grid that has it: whole gems, in real cores, with willpower and points. The cap lets a hundredth of a gem give a hundredth of its gain, so it says that a small gain on a weak grid costs nothing.

- **How:** the prices that make a target dearest are climbed to (a bundle method, solver `clarabel`), then scaled down until cuts solved exactly find nothing that is worth more than it costs (`Least::certain`). Ten targets an account from 0.25 to 8%, 5 to 60 s each on a thread; every curve bounds every gain, and so does a mix of two.
- **Least gold for +1% and +4% by gems alone,** new / cap / what the rules pay on average: 1,918 CP 46k / 0 / 101k and 198k / 49k / 398k; 3,072 CP 287k / 231k / 443k and 1.27M / 1.26M / 1.63M.
- **Too low on a few weak grids:** an owned gem may be used in two cores at once here. For two supports of 34 accounts (2,399 and 3,939 CP) that alone gives 1%, so it says nothing there.
- **What else is left is luck that doesn't even out** over the few gems of a small target. Tried, not built in: who ends with the gain owns gems of at least its least cost at the prices, and what each gem brings is a draw, so buying is a walk along one line, solved in 0.1 s. For one fixed target that is 10 to 15% higher (46k becomes 53k, 287k 311k). In a whole plan the target of the gems is not fixed, so what they are told would have to be tuned as for honing, and cuts checked exactly at every point of the line.

**With every state solved** (`gem_small`, 2026-12-31): one core, gems of base cost 9 and 10 in all rarities, real odds, prices and book of cuts, eight kinds of finished gem (willpower, points, boss level each good or not) and three spares, 6,435 states. Saved, % of the best policy, with the rules worked out exactly and stopped when that is best, as plans do:

| Gems at first | 300k a % | 1M | 3M |
| --- | --- | --- | --- |
| None, Now / End / Plan | 50 / 77 / 76 | 62 / 95 / 95 | 80 / 97 / 97 |
| 4 of the worst kind | 30 / 63 / 78 | 58 / 93 / 95 | 77 / 96 / 96 |
| 4 with good points only | 50 / 57 / 70 | 42 / 96 / 95 | 59 / 97 / 96 |
| The cap, % of the best | 214 to 571 | 110 to 114 | 104 to 105 |
| By the least that a gain costs | 162 to 260 | 120 to 140 | 109 to 141 |

- **When to stop matters too:** stopping once the next gem costs more than CP is worth gets 41 to 45% at 1M by Now, 88 to 95% by Plan. Plans look past that (`Played::left`).
- **With two real cores** (75,582 states) at 1M a %, from no gems / 8 of the worst kind / 8 with good points: Now 89 / 89 / 76%, End 93 / 92 / 94%, Plan 98 / 98 / 98%. Older (2026-12-26), with Now as "simple", and "ahead":

  | | 300k a % | 1M | 3M |
  | --- | --- | --- | --- |
  | Ahead | 90 / 89 / 90 | 94 / 94 / 93 | 98 / 98 / 98 |
  | Simple | 78 / 79 / 66 | 89 / 89 / 74 | 97 / 97 / 92 |
  | The cap, % of the best | 161 to 250 | 108 to 110 | 103 to 104 |

  With 7 spares instead of 3 all of this is the same within 0.5 points. At 100k a % there is next to nothing to gain (28k gold from no gems).
- **With three real cores** (490,314 states, at 1M a % only, same three starts): ahead 94 / 93 / 94, simple 92 / 93 / 86, the cap 107 to 109% of the best.
- **An older small game** (`run.rs`, a test: finished gems in a chain, each better in all than the last) gives 98 to 99.4%. It has no choice between kinds, so don't read it as how good the rules are.
- By the book a gem comes to 2.5k to 5k gold less than cut exactly, at first.

**The book** (`Book`, `results/ways.bin`): 2,000 ways to cut, each with the exact chance of every finished gem and its mean gold, the most useful ones first. How a gem can be cut depends on nothing else, not on account, prices or market, so the best way for what gems are worth somewhere is found by sums, a thousand times faster than solving it. Only a change of the cutting odds makes it wrong.

- **Learned over the whole ladder** and the test accounts, by all three rules, half of it at shuffled prices (`gem_score learn`, then `thin`). On grids it hasn't seen it is short by 1.7% of what a gem costs. The old one (`ways_2026-12-25.bin`) had only seen the test accounts: 1 to 10% short on weak grids, 10 to 25% on strong ones and on epic cores.
- **How many ways:** 200 are 3.6% short, 800 2.2%, 1,600 1.8%, 2,500 1.6%. The first 200 (`Book::few`) are enough for the prices of finished gems and for Plan, where a small error only makes a guess worse.

**Time** (one thread, 2026-12-31): a gem that is kept takes 3 to 10 ms by Now and End, 7 to 25 by Plan, whatever the grid; a run to 5M a % 0.1 to 1 s. The prices of finished gems take 0.2 s on 16 threads. `Runs::made` makes all three sets for a character on the spot.

**The packer** (`packer.rs`) is exact and as fast on perfect grids as on weak ones: 2 to 4 ms for a new grid, 1 to 2.5 from a similar one (`Pack::near`), 1.4 for the gains of all 2,700 kinds of gem.

- **What makes it fast:** a table of the best set without any given gems, for up to 16 gems a side (`Lists::free`); equal gems used in a row only. Before that a perfect grid took 40 to 400 ms.
- **An approximate one is not worth it:** taking the best layout under the plane without scoring its rivals saves 0.5 ms and loses up to 0.014% CP, 0.0003% on average.
- **Don't price gems by how many cores want them** (Lagrange): the bound stays 0.1 to 0.3% CP too high however the prices are chosen, and the search is no shorter.

**Tried and no better, don't redo:**

- **Other settings of looking ahead,** 33 of them picked on one half of the accounts and judged on the other: at most 1% more of what gems save. At 0.7 times the break-even price, which the exact game likes better, whole plans are 0.1 to 0.2% dearer. So the exact game is no guide to settings.
- **100% by the price in the end,** which would need no learned number: worse from 800k a % on, by 2 to 30%.
- **A rule that knows the price it stops at,** looking ahead less near it: gives up half of the gain at 200 to 400k.
- **Deciding every buy by what is really still to pay for the target,** from the plan's own runs: within 0.3% of the better of the two rules at every target (19 accounts, 64 plays), up to 5% cheaper on single ones.

What it gives (ahead, 32 plays):

| G | DPS 3590 | DPS 5716 | DPS 10875 | Support 5003 | Support 7939 |
| --- | --- | --- | --- | --- | --- |
| 0.3M | +0.4%, 0.1M, 5 gems | nothing | nothing | nothing | nothing |
| 1M | +3.3%, 1.9M, 54 | +2.3%, 1.6M, 42 | nothing | +3.9%, 2.2M, 59 | nothing |
| 3M | +5.9%, 6.4M, 172 | +5.3%, 6.8M, 180 | +0.5%, 1.2M, 34 | +6.5%, 7.1M, 188 | +1.3%, 2.6M, 69 |

- **What to buy:** epics nearly always, 안정 and 침식 (8) first, then 왜곡 and 견고 (9); 불변 and 붕괴 (10) are at most 5% of the gold at 10M a %. Buying epics alone loses nothing from 0.3M a % on. Below that rares are half and more of the gold, on weak grids.
- **Against honing:** the first % CP costs 0.05 to over 5M, 0.7M on the median DPS account and 0.5M on the median support, against 0.3-1.0M for a weapon from +10 to +17. So it is on par with honing; only weak grids (under about 26% CP) get it for under 0.2M. It doubles about every 1.5 to 2% CP.
- **Prices matter little, pheons more.** Mean % CP gained at 1M a % (24 DPS / 10 supports):

  | | DPS | Support |
  | --- | --- | --- |
  | As it is | 3.8 | 4.4 |
  | Listings at a quarter / four times | 4.1 / 3.1 | 4.7 / 3.8 |
  | Pheons at half / twice | 4.6 / 2.7 | 5.2 / 3.4 |
  | Prices of 2026-12-25 | 3.8 | 4.4 |

  At four times the listings most gems bought are rares, up to 1M a %.
- **What an owned uncut gem is worth** at 1M a %, epic / rare / uncommon (`astrogem_buy stock`): while buying goes on what it would cost to buy, 28-33k / 6-8k / 0 for 안정 and 침식. With none for sale, on the present grid, anything from 0 to 1M, about 20-100k / 5-35k / 0-5k on a middling one.

Limits: the market never runs out and prices hold; core grades stay; fusion is left out (client: three rares give an epic 9% of the time and a rare otherwise, so an epic from bought rares is about 280k against 28-36k to buy). `ways.bin` and `runs.jsonl` were made while the cutter let the cost of a process double without end; that is under 0.1% of a gem, so they were not made again.

To redo, with `buy` = `cargo run --release -p hf-cp --example astrogem_buy --`; on one 48-core node 2 minutes a line, on 16 threads 10 to 15:

- The book, with `score` = `cargo run --release -p hf-cp --example gem_score --`: `score learn <book> <to> 10 2` (2 minutes a round on 16 threads; it goes on from the book there is), `ALL=1 MOST=2000 score thin <books in one file> results/ways.bin <tables>..` (seconds; without `ALL` judged on half of the tables; those of the present book are `results/ways_tables.bin`). Not in git, and everything about gems needs it; again only after a change of the cutting odds
- The ladder: `ONLY="Dps epic,account" score cost results/ways.bin 48` (json lines; `sets` are the three rules, `gold` the one picked), `score time results/ways.bin`
- `buy cap 1e6 48`; `buy prices 32` (`F` times the listings, `PHEON`, `ONLY=epic`); `buy stock 1e6`
- `BOOK=research/combat-power-gate/results/ways.bin cargo run --release -p hf-cp --example gem_small -- 1 3e5 1e6 3e6` (cores, then gold a % CP; a minute and a half for one core, an hour and a quarter for three at one price on 8 threads)
- For other prices set `PRICES` to another `prices.json`; everything in `hf-cp` then uses it. Other data is read at build time, `ways.bin` from `HF_ROOT` at run time: to run on another machine build with `HF_ROOT=../../..` (from the source files) and start it three folders below the one that holds `research/`; `HF_ROOT=.` doesn't build

## Everything together

`gate.rs`: the least mean gold to a target. What it leaves out: gap 9.

**Method.** ln CP is close to a sum over systems, so a plan only needs to know how much CP is still needed:

- **`Need`** is the gold still to pay by % CP needed, so one serves every target.
- **`Sure`** makes the first one, from honing, skill gems and books with owned stock: exact sets at material prices tuned to the stock, each scored at its real mean cost. Honing only adds up amplification, so this takes about 1.4 s with stock. It is the brute-force best with nothing owned.
  - **What is left over of an owned material** comes from the calculator's coarse lattice (`Coarse::sum` in `hf-core`), in `real` for a whole set and in `Later` for planning again, at its own 8 grid points a standard deviation. Costs are 0.005% off 64 points a standard deviation on average, 0.08% at worst (2,560 sets).
  - **Don't use a coarser grid to save time:** 2 points a standard deviation takes 10% off making a `Sure`, nothing off a play, and moves single plans by up to 0.6%.
  - **The calculator's optimizer can't stand in for the search:** it doesn't choose which levels to hone, and it puts none or all of a juice on a tap, where 77% of the planned upgrades have part of it on some tap.
- **A system of luck turns one `Need` into the next** (`Slot::over` for an infusion slot with its scrolls, `Runs::over` for buying astrogems); the last applied is played first. Gems use played runs of buying (`Played`), half of them to plan by and half to be played. When to stop comes from other runs than the one followed, so never from its own luck.
- **`bound.rs`** says what no policy can beat ("How far from the best"). Bounds in tables of 2026-12-25 and before are by an older rule, a little too high with owned stock: it picked the best material prices for each amount of honing by itself, which bounds nothing (`../theory/`, Proposition 12), and rounded gains down.
- **`play`** pays for it on the whole character, in the order of "In which order". Honing is played by tables where stock is owned ("Honing with owned materials"). The plan knows by what part that is cheaper than sets, from asking the tables at six needs (`Sure::tabled`, 1 to 5 s).

**Gains of gems come in jumps:** 0 to 0.5% CP, or about 2.7% when a core reaches its next step. So what a run could have gained is kept in groups that never straddle a jump, and few runs are found at some gains (`Played::ahead` then takes the nearest). Averages over a jump doubled the noise of the score on one account (3395).

**Test** (older code: 2026-12-24, before the planner's faults were dealt with and with the old gem runs; first-day prices, 40 accounts, 5 stocks; owned cores still planned badly, as free ones). Characters are of the patch's first day, when nearly half of all infusion slots were empty and most others in phase 1, so each is also taken **infused** wherever 1% CP cost under 1M or 3M. That is what they will look like in some weeks, and the case to go by.

Mean gold over the 200 cases of each, and how much dearer it gets when something is left out:

| | As they are, +1 / 4 / 8% CP | Infused to 1M | Infused to 3M |
| --- | --- | --- | --- |
| **Mean gold** | 72k / 554k / 1.8M | 144k / 1.1M / 3.4M | 185k / 1.8M / 6.5M |
| No infusion | +191 / 296 / 331% | +45 / 102 / 134% | +13 / 22 / 23% |
| No relic and seal | +38 / 45 / 42% | +3 / 9 / 10% | 0 / 7 / 10% |
| No accessories | +21 / 27 / 39% | +5 / 9 / 40% | +11 / 14 / 11% |
| No scrolls | +12 / 14 / 17% | +1 / 1 / 1% | 0 / 1 / 4% |
| No astrogems bought | +1 / 3 / 5% | +13 / 11 / 13% | +21 / 14 / 15% |
| The bound is under it by | 30 / 11 / 8% | 23 / 11 / 8% | 24 / 12 / 9% |

- **Infusion comes first in worth, not in time.** On first-day characters it is most of the plan, for supports even more than for DPS. Once done up to 3M a %, only four accounts over 10,000 CP, where 1% costs more than that, still use it when no cores are owned.
- **Astrogems matter a lot on weak grids and little elsewhere.** With the present code, infused to 1M, plans without buying any are 14 / 14 / 15% dearer at +1 / 4 / 8% (±0.2; `play_check noise`, 40 accounts by 4 stocks; 20 / 17 / 15% with nothing owned). 84 / 56 / 41% of the cases hardly need them (under 0.5%), the worst tenth is over 32 / 113 / 98% dearer, the worst 8 times as dear (3395, at +8%).
- **Little is left to gain with nothing owned** ("How far from the best").

### In which order

2026-12-28. Theory: `../theory/problem.tex`, section 11. A **system** here is one of: honing, relic and seal (their infusion), astrogems, accessories (infusion and scrolls), and purchases (skill gems, relic books). A play does one after the other. Which one is next is worked out for each player from measurements, by one rule that knows nothing about the systems (`order.rs`); no order, price limit or other number in it is learned from accounts.

**The rule.** Each system is played alone on the player's own state, stock and prices, at 80 prices of 1% CP from 100 gold on (`measure.rs`). Two numbers come out at every price: how much CP it gives on average, and how far that varies from play to play. Then:

1. **Find the going price:** where all systems together give the CP needed.
2. **A system's luck** is the variance of what it gives there. **Its flexibility** is how much more it gives when the price rises. Both are taken between the prices where the luck of all systems is one standard deviation good or bad.
3. **The system with the most luck for its flexibility is next.** The others can make up for its bad luck; it could hardly make up for theirs.
4. **After each system the rule is asked again,** with the CP still needed.

- **What has no luck in its gain goes last** by itself: purchases, and honing on bought stones (its luck is only in gold).
- **Honing is split in two:** on owned stones, until it would begin a level on bought ones, and the rest. How long the stones last is luck that tells how far honing will go, so the first part is measured as a system of its own; the rest is planned anew after it and goes last. Not split with nothing owned.
- **A plan needs a whole order,** not only the next system: it takes the one the rule gives now. Honing on owned stones is told what all else costs in the cheapest of its orders, as one that ends on gems may never get there.
- **`Rule::fixed`** plays a fixed order, to compare with.

**Does every system need a part on owned stock and a part on bought stock?** No, only honing. In made-up worlds splitting none of three systems costs 0.14% on average (17% at worst), splitting the honing-like one alone 0.03% (9%). Owned infusion cores and owned gems are used first within their system, and that is enough.

**How systems behave** (`order behave`; every account's whole gear set to +4 / +13 / +21 and infused to 10k / 1M / 6M a % CP for start / middle / end; astrogems by the CP of accounts, as they are). Medians of 10 accounts (astrogems 6 to 18), so rough:

| | Gold for the first 1% CP | That 1% varies by (standard deviation) | Times as much CP at twice the price |
| --- | --- | --- | --- |
| Relic and seal | 170k / 1.4M / 19M | 0.47 / 0.60 / 0.65% | 1.6 / 4.5 / 1.5 |
| Accessories | 210k / 1.6M / 37M | 0.15 / 0.31 / 0.20% | 3.2 / 5.9 / 1.4 |
| Astrogems | 100k / 490k / 2.3M | 0.55 / 0.32 / 0.23% | 1.6 / 2.4 / 2.0 |
| Honing on bought stones, and purchases | 150k / 820k / 1.2M | 0 | 6.8 / 4.3 / 2.2 |
| Honing on owned stones | 22k / 240k / 1.9M | 0 | 2.5 / 1.6 / 1.4 |

- **They don't keep their character as a player goes on:** each gets 8 to 180 times as dear from start to end, luck grows for some and shrinks for others. Owned cores make relic and seal cheap at the start (30k) and change nothing later. Honing on owned stones shows no luck here, as at that price it is all done; it has some where the stones last for a part of what is wanted. So an order that is right for one stage or one set of prices needn't be for another, which is why it is measured and not fixed.

**Made-up worlds, solved exactly** (`worlds`; 6,000 of them, three systems with the game's pattern: cheap, quick and sure at first, dear, slow and random later; one keeps its best roll, one has gains that compete for places, one has levels with pity; any progress, owned input, prices and need). How much dearer than the best choice at every step, % of its gold over the 5,736 with anything to pay:

| | Mean case | Worst | Over 1% in |
| --- | --- | --- | --- |
| **The rule** | **0.10%** | 25% | 2.2% |
| The same, measured by 100 / 30 / 10 plays | 0.10 / 0.12 / 0.15% | 25 to 30% | 2.1 / 2.7 / 3.4% |
| The same, measured only once | 0.78% | 155% | 9.2% |
| The system with the most luck first | 0.30% | 71% | 5.4% |
| The best of 7 fixed orders (all owned input first, then the rest) | 0.72% | 139% | 8.6% |
| The other 6 | 0.72 to 1.98% | 139 to 223% | 8.7 to 20.5% |

- **Changing over between systems at any time saves nothing more** (0.00%), if owned and bought input are parts of their own.
- **Ten plays of each system are nearly enough** to measure by.
- **By kind of world** (rule / best fixed order): nothing owned 0.00 / 0.09%, one input owned 0.02 / 0.34%, all owned 0.15 / 1.06%; early on 0.14 / 1.07%, late 0.09 / 0.42%; small needs 0.15 / 1.50%, large ones 0.04 / 0.08%. So it matters most with much owned and little needed.
- **Asking again after every system matters most:** measured once it is no better than a fixed order.
- **More doesn't help:** the full formula of the theory for three and more systems (Proposition 20, trying every order) was twice as far off as the ratio, as real costs go in steps.

**Real systems, made-up players** (`order made`; 960 at a time: progress in each system, prices up to 6 times as high or low, stock of every input from none to 10 times "enough", 0 to 120 owned gems with or without free ones, needs of 0.5 to 11% CP, all drawn apart from each other; 48 plays a case on the same luck). How much dearer than the rule three fixed orders are; the rest of honing and purchases always last:

| | All gold pooled | Mean case | Clearly cheaper / dearer | Worst |
| --- | --- | --- | --- | --- |
| **Relic and seal, gems, accessories** (nothing honed early) | +0.21 ±0.05% | +0.13 ±0.09% | 35 / 36 | +65% (2k gold) |
| Honing on owned stones, relic and seal, gems, accessories | -0.06 ±0.06% | +1.11 ±0.15% | 23 / 140 | +65% |
| Honing on owned stones, gems, relic and seal, accessories | -0.01 ±0.06% | +0.95 ±0.12% | 24 / 135 | +44% |

- **So the order hardly matters with the game as it is,** and one simple fixed order does nearly as well as the rule: relic and seal, gems, accessories, then all honing. Where it is worse is with plenty of stones (+1.1 ±0.3% pooled) or over 40 owned gems (+0.7 ±0.2%).
- **What the rule is for** is not having to know that. It gets there with no order picked by hand, and on made-up worlds, where systems differ more, fixed orders lose 7 to 20 times as much as it does.
- **It begins with** astrogems in 42%, relic and seal in 29%, honing in 17%, accessories in 13% of these players; no full order makes up more than 17%.

**Real systems, the test accounts** (`order played`; 945 of 1,080 cases with stones for 0.3, 1 and 3 times the need, 48 plays): nothing honed early is +0.32 ±0.03% pooled and +0.10 ±0.04% in the mean case (34 clearly cheaper, 77 dearer, +9% at worst), honing on owned stones first 0.00 ±0.03% and +1.36 ±0.14% (50 / 207, +34%).

- **Trying orders out in full is only a little better and takes four times as long:** the way until 2026-12-28 planned three orders, picked the cheapest plan and tried honing first by 16 to 80 trial plays. That is 0.38 ±0.03% cheaper than the rule on the accounts it was made for and 0.25 ±0.03% on made-up players, at 104 s a case against 24. (That comparison still had two ways to buy gems on both sides.) Without the trial plays it is 0.25 ±0.04% dearer than the rule.
- **With nothing owned** the rule is 0.03 ±0.02% dearer than the cheapest of the three plans (360 cases, 1.8% at worst).
- **Single cases can still go wrong:** by up to 14% against the old way on the accounts and 23% on made-up players, nearly always with little gold at stake (11k ±5k more on 77k at 4,096 CP).

**What doing one system after the other can lose at all** (2026-12-27). In % of the gold of the best play that may change over at any time, worst case in brackets:

| Solved exactly | Best order of each case | One order for all |
| --- | --- | --- |
| **Nothing owned:** gems, relic, bracelet of 34 real accounts, all else after them; 306 cases at +1 to +4% | 0.03 (0.5) | 0.05 (2.4) to 0.30 (10) |
| **Owned stones for 0.25 to 1.5 times the need:** a weapon, an armour piece, one slot, purchases; 1,920 cases | 0.00 (0.3), honing in two parts. In one: 0.20 (18) | Infusion, then honing: 0.46 (37). All honing first: 1.9 (27) |

- **On whole characters with nothing owned no order can save more than** 5 / 4 / 3% at +1 / 4 / 8% CP (a bound, for gems bought by our three rules: "How far from the best"). Over six stocks, from nothing to 3 times the need: 9 / 7 / 5%.
- **Shared stats hardly matter** (attack % comes from skill gems and infusion phases, skill power and damage lines from all slots): two systems that only add to one percentage act as if CP got 1% dearer with every 1% gained, against 13 to 20% that it does by itself.

**Tried, don't redo:**

- **Limits learned from the accounts** for when to hone first (what infusing costs, how sure its result is, how far the stones last): they described 40 first-day accounts, where 77% of the infusion slots are in phase 0 to 2 and all systems have come about as far (rank correlation of honing with core points 0.87).
- **Always honing first:** 1.4% dearer in the mean case on the accounts, up to 36%.
- **Tables that may only begin levels on owned stones, told what more honing costs after that:** up to 4% dearer where the levels are needed in any case. What the rest of honing costs depends on which levels are done, and one curve by need can't tell.
- **Telling these tables that something can't be done** (a trillion gold), as when gems come last: one chance in 10,000 of it outweighs everything else, in the choice and in the score.
- **Stopping sooner,** before a level that owned stones don't cover to half or in full: no better.
- **Measuring from 10,000 gold a % CP on:** where everything is cheaper than that, honing on owned stones looks done at any price, and the rule could cost up to 4 times the gold.
- **Taking luck of rounding size as luck:** over a flexibility of 0 it is the largest of all. Under 10⁻⁹ counts as none.
- **After honing, setting levels on a character that already carries what other systems gave:** `Character::hone` then counts their attack twice.
- **Choosing again after every level:** 0.03 ±0.03% dearer. **The bracelet before the other accessories:** nothing in real plays.

To redo, with `order` = `cargo run --release -p hf-cp --example order --`; 48-core nodes:

- `cargo run --release -p hf-cp --example worlds -- 6000 11 > worlds.jsonl` (15 minutes on 16 threads), `python -X utf8 summary_worlds.py worlds.jsonl`
- `LUCK=1 TRY=r,tga,htga,hgta order made 960 48 > made.jsonl` (r is the rule, else g gems, t relic and seal, a accessories, h honing on owned stones; `EVERY=5 FIRST=0` to `4` for a fifth each), `python -X utf8 summary_rule.py r tga made.jsonl`. Most of the time goes into gem runs
- `OWNED=1,0.3,3 NEED=8,4,1 GROWN=1e6,0,3e6 LUCK=2 TRY=r,tga,htga order played results/runs.jsonl 48 > played.jsonl` (`EVERY=8 FIRST=0` to `7`), the same script
- `order behave results/runs.jsonl` (minutes)
- What can be lost at all: `order_small > small.jsonl` (80 seconds on 16 threads), `s small small.jsonl` with `s` = `python -X utf8 summary_turns.py`; `order_small results/runs.jsonl > three.jsonl` (5 minutes), `GROWN=0,1e6,3e6 order measure results/runs.jsonl > measure.jsonl`, `s three three.jsonl measure.jsonl`; `TRY=grsnefijb,rsgnefijb,.. order planned results/runs.jsonl` for orders of single slots, `s planned <file>`
- What came out is in `avon-run/turns_2026-12-28/` and `avon-run/order_2026-12-27/` (the latter by code that is only in commit a0c0e00b).

### Large targets

`plan_to` (`gate.rs`) plans for one target of any size, such as a new class of 2,000 CP to 5,000 (+93%). Tried by the example `far`.

**What it needs beyond a usual plan:**

- **Slots don't add up over much CP:** lines of all slots are one sum. All eight at their best give 4 to 11% CP less than one by one. So each slot is planned on the character as the slots before it leave it on average, and honing and purchases on the character as all do. Found by playing the plan 12 times and planning again, twice. Added up as usual, a plan is 7% too cheap at +93% and 19% at +126%.
  - What a slot gave is kept by slot (`Paid::gave`), and "before it" goes by the order of play that the rule gives.
  - These plays hone by the first plan, not by tables, for time. In 16 of 190 cases the slots then give over 0.3% CP more or less than by tables, 1.6 at most. Trial plays by tables saved 0.12 ±0.09% on those 16, for minutes of planning each: not worth it.
- **What is bought last is checked against the real CP** (`Sure::finish`).
- **Honing by tables** where honing materials are owned, as for usual targets (`Sure::tabled`; `far` prints `tables` beside `kept`). Less gold than by the first plan, and how much too dear the plan is (2027-01-02; 20 accounts infused to 1M, no gems bought, 8 plays on the same luck):

  | Target | Western stock | Rich Western stock | Plan against paid by tables |
  | --- | --- | --- | --- |
  | +4% | 2.9 ±1.3% | 5.9 ±0.3% | +0.9 / +3.7% |
  | +8% | 1.7 ±0.1% | 2.9 ±0.3% | +0.9 / +2.2% |
  | +15% | 0.7 ±0.1% | 1.3 ±0.2% | +0.2 / +0.4% |
  | +30% | 0.1% | 0.3 ±0.1% | +0.7 / +0.8% |
  | +50% | 0 | 0 | +0.6 / +0.6% |

  Up to 16% on one account, clearly dearer in none of 190, none short of the target. The larger the target the less the stock matters, and a play takes up to 6 s instead of 0.1. Planning takes 1.2 to 2.7 times as long (42 to 89 s of a thread at +15%, three accounts), as all three plans ask the tables. `Sources::choose` still compares its plans without tables.
- **A play can go back** to slots and gems ("Going back").
- **Curves end at the target.** Asking past the end panics; a slot left worse than it came counts as impossible.

**It says so if it can't be done:** over the most there is (`most_cp`: everything at 25, best lines at phase 11, all purchases, and the best gems that fit the player's own cores, `Wearer::most`, exact), which takes no gem runs; or so near it that plays need over 100,000 infusions in a slot or fall short. For the DPS of 1,979 CP the most is about 9,050 without gems, and 8,000 is already too near.

**Gem runs have to go on to the target, whatever 1% CP costs there:** `Runs::made` with no end to the price, or `far made`. All the way to the best grid a run takes 1 to 3.5 s of a thread and about a billion gold, and by the rules Now and Plan ends within 0.1% CP of it, where all 24 gems are perfect and a core holds two of willpower 4 where a 3 and a 5 are better: the 3 alone is worse, the 5 alone doesn't fit (32 runs traced, 3,590 and 10,875 CP; so in all 23 that stuck). End gives up after 24 spares in a row and ends 0.5 to 1.7% short, though a single perfect gem would still help, so there the plan takes one of the others.

**With nothing sure left** (all at 25, skill gems 12, books full; 2027-01-01, 12 to 32 plays) it works the same, retries without end included: for 10,875 CP with best infusions too, where gems can give 9.34% at most, +2 / 4 / 8 / 9.2% are planned at 8.4 / 30 / 363 / 962M gold, up to 4% over the score, none short, and +9.5% is refused; +1% is planned 8% too dear, by only 24 runs to play. For 3,590 CP with its infusions as they are +35% is 54M; with runs to 5M a % it was 57M.

**Checked** (2026-12-26, older code: gems before relic and seal; gem runs to 20M a % CP, 128 plays; 40 accounts, each with nothing owned and with a Western stock; seconds to a minute to plan):

| Target | Planned / can't be done | Plan against paid, pooled, nothing owned / Western | Median gold paid |
| --- | --- | --- | --- |
| Next raid tier | 33 / 0 | +0.2 / +0.3% | 2.9 / 1.6M |
| Next reward tier | 36 / 0 | +0.4 / +0.4% | 6.7 / 4.6M |
| +15% | 40 / 0 | +0.1 / +0.2% | 5.3 / 4.2M |
| +30% | 40 / 0 | +0.3 / +0.3% | 19.0 / 16.9M |
| +50% | 35 / 5 | +0.5 / +0.5% | 42.5 / 40.4M |
| +70% | 29 / 11 | +1.0 / +1.1% | 66.8 / 65.3M |
| 5,000 CP | 23 / 0 | +2.0 / +2.1% | 33.0 / 32.3M |
| 8,000 CP | 23 / 9 | +1.2 / +1.2% | 66.9 / 66.2M |
| 12,000 CP | 13 / 24 | +1.6 / +1.7% | 102.8 / 102.0M |

- **Targets over 8% CP are planned from 1% too cheap to 3.7% too dear,** but for the account with plays that end short (gap 8b): 8% too dear, and not in the pooled figures. The plan leans to too dear the larger the target. The largest miss of all, 13%, is under 1k gold on a target of 0.14%.
- **Small targets** come out as by a usual plan.
- **With the order by the rule** (2026-12-28, gem runs to 5M a % only, 24 plays): all 96 plans for the next raid tier, 5,000 CP and +30% with nothing owned are made, none ends short, and they are 0.2 / 1.7 / 1.3% dearer than what is paid; the same with a Western stock.

**What it costs,** first-day prices, nothing owned, gems bought:

- **The DPS of 1,979 CP:** +15% 1.6M, +30% 4.8M, +50% 12.7M, +70% 28.1M, 5,000 CP 52.7M, 8,000 CP 220M. The most there is for it is 10,600. A Western stock takes off 1 to 3M.
- **From about 2,000 CP to 5,000 it is anything from 50M to 230M** (ten accounts of 1,602 to 2,399 CP), as astrogem cores stay as they are: six of the ten can't reach 7,000 at all.

Limits: astrogem cores and their grades stay as they are, which a new class would gain by playing; so do engraving slots. So for a new class these figures are too dear, and its "can't be reached" may be wrong.

To redo: `cargo run --release -p hf-cp --example far -- <runs file> 24 5000 +30 raid reward` (`CP`, `OWNED=western`, `GROWN`, `STREAKS`; with a stock `tables` is honing by tables, `kept` the first plan; an empty file buys no gems, `made` instead of a file makes the runs for each target, a minute or two of 8 threads). `kept` is score, its error, gold and how many plays ended short. The runs: `gate runs 256 2e7` and the nine accounts again as under "Owned materials"; 50 minutes of a 48-core node, then 15 to 45 minutes for `far`.

### Going back

At the end of a play, before the sure upgrades, every slot left and the run of gems are solved once more from where they are, against what is really still to pay (`Seen` in `gate.rs`). The one that saves most by itself is gone on with, until none saves. `BACK=0` turns it off; that gives the same plays as before it was built.

**Why that is enough:** all slots in any order have over 10^30 states, but nothing is ever lost by infusing, and slots only meet in the CP still needed. So a slot left matters again only when 1% CP has become dearer than expected as it was left: later slots went badly, a step is just missed, or the target is near the most there is.

**It saves next to nothing** (2026-12-26, 128 plays, the same luck with and without):

| | Gold saved | Plays that go back |
| --- | --- | --- |
| +1 / 4 / 8%, 160 cases infused to 1M | 0.14 / 0.11 / 0.08% (±0.02) | 1.5 / 11 / 18% |
| Large targets, 271 cases with nothing owned | 0 to 0.17% by target | 12 to 28% |

- **Over 1% in 7 of 480 cases, 2.2% at most;** never clearly dearer. That doesn't mean that no order is better, as was concluded here until 2026-12-27: going back only mends what was left too early, not what was done too soon ("In which order").
- **What it is good for is the end of the range:** the plays of 9,183 CP at +50% that ended short no longer do, and two targets that were refused can be planned (5,003 to 12,000 CP, 6,326 at +70%).
- Gems and accessories are gone back to about equally often, relic and seal a third as often. It adds 0.06 s to a play of 0.07 s.
- **The score stays unbiased:** 612 small cases walked in full, and going on with a gem run against the exact cost (`runs_are_worth_what_they_are`).

To redo: `BACK=0 WAY=kept check noise results/runs.jsonl 128`, the same with `BACK=1`, then `summary_plays.py against`; `BACK=0` or `1` for `far`.

### How far from the best

`bound.rs` (2026-12-26): what no policy can beat, however it plans again. Two bounds, both proved for the model that plans are made in (`../theory/`, Propositions 11 to 14):

- **By price:** every system gains what it can at one price of CP and one of each material, the best such prices. Quick (0.3 s an account), loose.
- **In hindsight:** all luck of the slots is drawn beforehand, and the best play for who knows it is found, its luck taken off as in a score. 1 to 40 s a target, minutes with owned honing materials. Plays pick the prices on other luck than they are judged by, so it has an error like a score, and no lean.

Both count owned honing materials and gems like this:

- **Honing materials** in the bound in hindsight at what they really cost: weapon with vambrace and the armour are each solved with their own stock, as in "Honing with owned materials", but so that it can't be beaten (`../theory/`, Proposition 14). By price they still count at one price each.
- **Gems** at the least that a gain costs ("Buying astrogems"), or by the cap, whichever is more.

What is paid (64 plays, honing by tables, the order of "In which order") against them, pooled over the 40 accounts infused to 1M a % CP; the median is over accounts. With gems bought: 2026-12-31. Without: the planner of 2026-12-27.

| Owned, no gems bought | Under what is paid in hindsight, +1 / 4 / 8% | Median account | By price |
| --- | --- | --- | --- |
| Nothing | **1.9 / 1.5 / 1.7%** | 0.3 / 0.1 / 0.5% | 7 / 3 / 3% |
| Both, 0.3 times the need | 13 / 4 / 3% | 8 / 3 / 1.3% | 33 / 9 / 4% |
| Both, 1 | 16 / 9 / 5% | 2 / 9 / 3% | 30 / 18 / 8% |
| Both, 3 | 7 / 10 / 8% | 0.1 / 6 / 8% | 14 / 16 / 13% |
| Western | 5 / 5 / 3% | 0 / 3 / 3% | 15 / 9 / 5% |
| Western rich | 3 / 4 / 4% | 0 / 0.7 / 4% | 12 / 8 / 8% |
| All stocks | 6 / 5 / 3% | 0.3 / 3 / 3% | 16 / 9 / 6% |
| **With gems bought, by any rule:** nothing | 17 / 8 / 5% | 12 / 7 / 5% | 20 / 9 / 6% |
| Both, 0.3 | 27 / 13 / 7% | 16 / 13 / 7% | 40 / 17 / 9% |
| Both, 1 | 24 / 15 / 9% | 11 / 16 / 10% | 35 / 22 / 13% |
| Both, 3 | 15 / 12 / 11% | 3 / 11 / 11% | 21 / 18 / 15% |
| Western | 24 / 11 / 7% | 7 / 10 / 7% | 33 / 14 / 9% |
| Western rich | 15 / 9 / 8% | 0.4 / 3 / 9% | 23 / 12 / 11% |
| All stocks | 20 / 11 / 7% | 10 / 11 / 8% | 28 / 15 / 10% |
| **With gems bought by our three rules:** nothing | 5 / 4 / 3% | 0.5 / 4 / 3% | |
| All stocks | 9 / 7 / 5% | 0.7 / 6 / 5% | |

- **With nothing owned and no gems there is no better policy to look for:** 2% at most are left, for any order, any replanning, any rule for slots and scrolls. The median account has 0.1 to 0.5%.
- **With owned honing materials** what is left is mostly the bound's: its two groups don't know of each other, nor do infusion and honing. Played group by group honing is within 1.5% of the best on small exact cases. Infusion cores count at their real cost and leave little: 0.3 to 1.4% on exact cases of two slots.
- **Gems by our three rules** (`RULES=1`) means one run of buying by any of them, stopped at any time, all of its luck known beforehand. So it is what any order, any planning again and any rule for slots could still save while gems are bought as they are; the rest of the gap above is about other ways to buy them. In a made-up market with one real slot it is 1 to 10% under the better of both orders (`known_runs_are_under_any_order`). The more rules, the looser: who knows the luck beforehand picks among more runs. With the old rule's two sets it was 8 / 6 / 4% over all stocks.
- **By any rule it is luck that doesn't even out:** a small target takes a few gems, and the bound counts them at their mean. On two supports (2,399 and 3,939 CP) it says nothing at +1%, as an owned gem may be used twice in it. In the exact games the best of our rules saves 95 to 98% of what gems can save at 1M a % ("Buying astrogems"), so little of this gap is to be had. New rules can't close it either: those of 2026-12-31 left the bound where it was.
- **Checked on small cases with the answer known** (`gate_small`, 957 cases, no cores): under it by 1.4 / 0.9 / 0.2 / 0.1% pooled at +0.5 / 1 / 2 / 4% for two slots and 0.4 to 2% for three, where the price bound is under by 3 to 24%. Never over it by more than 1.4 errors.
- **What isn't proved:** % CP is added up over systems. Where that is too much, the bounds only get lower; for the orb's plain sum they are taken lower (`sum_for`); a roll that trades one kind of line for another can still make the sum too low, by 0.002 to 0.02% CP on the median account and 0.12 at worst (`bounds sums`). Near sets of lines count as one, a slot takes one scroll at most, and owned gems give what is made of them in the runs.

To redo: `GROWN=1e6 cargo run --release -p hf-cp --example bounds -- whole <runs file> 64 200 > <file>` (an empty file buys no gems; `RULES=1` for our own rules; `EVERY`, `FIRST`, `CP`), `python -X utf8 summary_bounds.py <file>`; `bounds sums 20000` (seconds); `gate_small` as under "Middling stocks". The runs file needs the lines of `gate least` too. **A process a case, one thread each, longest first, on a runs file with only that account's lines:** 240 cases take 24 core hours, 34 minutes on 48 cores at 89% CPU; one process for many cases used 25%. Script, list and results with gems are in `avon-run/bounds_2026-12-31/`, those without in `avon-run/order_2026-12-27/`. With gems by the old rule and nothing owned, 5 / 2 / 2% are left infused to 3M a %, 9 / 4 / 3% on first-day characters.

### Owned materials

**Method:**

- **Sure systems** use the stock exactly: material prices are tuned until what is owned is used, and the set is scored at its real mean cost.
- **Owned infusion cores are part of the state** (`Chain::owned`): an infusion is cheap while cores last and dear after, so each slot is solved for every number of cores left, exactly. They are followed in at most 48 steps, wider ones only when that many don't cover what is used.
- **Never count them at one price,** not even a tuned one that is set again as they run down: that is right with few or many cores and wrong between (below).

**Test** (`GROWN=1e6 gate stocks`, 2026-12-27; 40 accounts infused to 1M a % CP, 64 plays each, 920 cases at 3 targets). 23 stocks, from nothing to 30 times a need of about 6 honing levels and 300 cores of each kind: honing materials only, cores only, both, lopsided, and the saved states of Western accounts. Gold is the score, in the order of "In which order", honing played by tables; its noise is 0.1 to 2% a cell.

| Owned | Gold paid, +1 / 4 / 8% CP | Dearer when the stock is ignored | Plan against paid | Dearer with all honing last, by streaks |
| --- | --- | --- | --- | --- |
| Nothing | 306k / 1.86M / 4.86M |  | 0 / 0 / -1% | 0 |
| Both, 0.3 times the need | 140k / 1.41M / 4.25M | +50 / 12 / 4% | +2 / +1 / 0% | 4.8 / 1.9 / 0.5% |
| Both, 1 | 86k / 898k / 3.21M | +121 / 53 / 20% | +1 / +3 / +1% | 1.8 / 2.6 / 1.6% |
| Both, 3 | 64k / 533k / 1.98M | +161 / 116 / 66% | 0 / +1 / +2% | -0.1 / 1.6 / 2.6% |
| Both, 10 | 60k / 371k / 1.22M | +154 / 151 / 116% | 0 / +2 / +1% | -0.3 / 0.2 / 0.5% |
| Both, 30 | 59k / 356k / 933k | +160 / 148 / 143% | +2 / +3 / +6% | -0.2 / 0 / 0% |
| Honing materials only, 1 | 101k / 987k / 3.41M | +99 / 49 / 18% | +2 / +3 / +1% | 2.7 / 3.2 / 1.9% |
| Honing materials only, 3 | 89k / 654k / 2.34M | +122 / 113 / 59% | +1 / +4 / +3% | 0 / 3.2 / 3.7% |
| Honing materials only, 10 | 87k / 567k / 1.72M | +128 / 144 / 107% | +1 / 0 / 0% | 0 / 0.3 / 0.7% |
| Cores only, 10 | 162k / 846k / 2.88M | +18 / 26 / 9% | +3 / +4 / +2% | 0 |
| Cores only, 30 | 161k / 771k / 1.94M | +20 / 30 / 31% | +3 / +6 / +10% | 0 |
| Western | 134k / 1.09M / 3.45M | +57 / 37 / 15% | +2 / +2 / 0% | 2.7 / 2.3 / 1.1% |
| Western rich | 100k / 784k / 2.59M | +98 / 80 / 43% | 0 / +1 / +2% | 1.5 / 1.3 / 2.6% |

- **The stock must be counted,** at every size. Counting it is clearly dearer than ignoring it by over 1% in 3 of 2,760 plans, 1.6% at most; by less in 101, mostly where the stock changes nothing: a streak has one setting, the ignoring plan picks juice tap by tap.
- **Ignored cores cost less than ignored honing materials,** as a play goes back to its slots at the end and uses them then ("Going back"). Without that, ignoring 10 times the cores costs 57 / 65 / 34%.
- **Honing materials matter for everyone, cores only early on.** Infused to 3M, 30 times the cores saves 19% at +4%, 10 times the honing materials 62% (2026-12-25, honing by streaks).
- **Honing by tables saves** 0.5 / 0.5 / 0.4% over streaks, all cases pooled and all honing last, and 1.8 / 1.5 / 0.9% in the mean case with honing materials for 0.3 to 3 times the need. Clearly cheaper in 437 of 2,760, by up to 15%; dearer beyond 2 errors by over 0.5% in 3, by 1 to 3%, no more than chance gives.
- **The order of "In which order" and a plan that knows the tables** save 1.0 / 0.9 / 0.5% on top, on the same cases and luck: 1.7 / 1.5 / 0.7% where honing materials cover 0.3 to 3 times the need, clearly cheaper in 243 of 2,760 plans and clearly dearer in 1.
- **The plan's figure is 1.2 / 1.2 / 0.8% too dear pooled:** it doesn't know that some honing is done early (gap 7), and with 10 times the cores and more it is up to 10% too dear, as it follows cores in 48 steps (`STEPS`), so many infusions become one. With 192 it is within 1.3% on 4 accounts, for 5 times the planning time. What is paid stays the same, as `play` solves each slot anew.
- **How much of it could still be saved:** "How far from the best".

To redo: that command with `results/runs.jsonl 8 64` (`EVERY=8 FIRST=0` to `7` for an eighth each, 30 to 50 minutes on 48 cores), `python -X utf8 summary_stocks.py <files>`. The results are in `avon-run/order_2026-12-27/`, with all honing last in `avon-run/groups_2026-12-26/`.

### Other prices

The test of "Owned materials" with new gem runs at prices of 2026-12-25 and at four sets with every first-day price times 1/4 to 4 on its own, the crystal price too (2026-12-26, 2,760 cases each, honing planned again by streaks). Accounts infused to 1M a % CP, at +1 / 4 / 8%:

| Prices | Gold paid, nothing owned | Dearer when a Western stock is ignored | Plan against paid, all stocks | Planned again by streaks saves, all stocks |
| --- | --- | --- | --- | --- |
| First day | 306k / 1.86M / 4.87M | +52 / 34 / 14% | +0.7 / 0.6 / 0.5% | 0.2 / 0.5 / 0.3% |
| 2026-12-25 | 257k / 1.63M / 4.28M | +49 / 30 / 13% | 0.0 / 0.4 / 0.2% | 0.3 / 0.6 / 0.4% |
| Shuffled 1 | 291k / 1.66M / 4.56M | +72 / 38 / 25% | +0.4 / 0.7 / 0.6% | 0.2 / 0.4 / 0.5% |
| Shuffled 2 | 238k / 1.73M / 5.09M | +34 / 37 / 24% | +0.8 / 2.3 / 1.8% | 0.4 / 1.7 / 1.6% |
| Shuffled 3 | 211k / 1.50M / 4.42M | +16 / 21 / 10% | +0.1 / 0.5 / 0.5% | -0.1 / 0.4 / 0.3% |
| Shuffled 4 | 221k / 1.35M / 3.73M | +28 / 14 / 7% | +0.4 / 0.3 / 0.5% | 0.2 / 0.2 / 0.2% |

- **Nothing said about owned stock changes.** Counting it is clearly dearer than ignoring it by over 1% in 0 to 94 of 8,280 plans a set, nearly always by under 3% (7 and 55% in two cases with few, noisy plays).
- **Where juice is dear, planning again is worth more:** set 2 has embers at 2.5 times, needles at 1.9 and weapon stones at 3.5. With 1 to 3 times the need owned, streaks save 2 to 7% there at +4 and +8% and the plan is as much too dear, as it doesn't know that it will be planned again. Honing by tables saves 2 to 7% more at such prices ("Honing with owned materials").
- **Honing on owned stones first where that is best saves there too** (2026-12-27, picked by trial plays; honing materials for 0.3, 1 and 3 times the need, gems only at the prices of 2026-12-25): 0.9% of the gold at the prices of 2026-12-25 and 1.3 / 0.9 / 0.3 / 0.1% at the four shuffled sets.
- Accounts were infused by the prices of each set, so gold isn't compared on the same characters.

### Several prices for a material

For honing materials (`system.rs`, 2026-12-31): some of a stock may be free, some at what it sells for, some listed at rising prices, and the market's price is that of all beyond.

- **`Market::with`** takes what is free and the `Lots` (units and price, in any order, none over the market's price) and gives the market and the stock to go with it. The two belong together.
- **A `Stock` is still one number a material:** all units under the market's price. They are used from the cheapest on, so what is left says at which price the next is. No state gets larger.
- **Selling is counted as not sold when used:** a unit that sells for 9 costs 9. What is left over is worth nothing more, as it was never paid for.
- **`rises`** gives after how many units the price rises and by how much; what is paid, `real`, `Later`, the tables and `Stock::worth` (what a stock saves at a price, for the bound) all go by it. A rise more is one more look at a distribution already made: 1 to 8 of them take the same time.
- **A streak of taps ends at every rise,** not only when all runs out.
- **In `game.rs` a chest opened late** gives free units that are used before what is left of the lots.
- **Checked:** a set's cost against every way two upgrades can go; the tables against every order of taps and the bound against the best, both with lots; plays done again by the game, to the same gold. That the bound holds with lots (each unit saves what the price is over its own, at least 0) is only tested, not in `../theory/`. Without lots all is as before, but for ties that rounding decides.
- **What it is for** (honing alone, 5 accounts, 10 plays each, tables; half of "enough" free): with as much again as "enough" listed at half and three quarters of the price, taking it all as free is 9 / 20% dearer at +1 / +4%, not seeing it 2 / 3%. With that much to sell at 95%, taking it as free is 18 / 32% dearer. A few plays, so rough.

### Honing with owned materials

`groups.rs`, played by `Sure::by_groups` in `gate.rs` (`Within::Groups`, 2026-12-27). **Weapon and vambrace use one kind of stone and juice, the six armour pieces another; only fusion is shared,** and it is cheap. So honing is two small games ("groups"):

- **Each is solved with its own stones and juice in the state,** told what is to pay after it by the amplification it gives. The state is the levels of its pieces (armour in order of level, as it doesn't matter which piece has which), Artisan's of the upgrade under way, stones left on a grid, and juice left in steps that fit every tap.
- **Played one after the other,** the first told what the second really costs from every end the first comes to with a chance over 0.2%. Both orders are worked out and the cheaper is taken. Where they say it costs over 2% more than the first plan, honing goes by streaks as before.
- **Fusion counts at the market's price times the chance that it runs out,** by how much the tables themselves use, set again up to three times. What the first group is told after an end includes the fusion that is gone by then.
- **Some of it may go before other systems** ("In which order"): the same tables, told what everything else costs by need, played until they would begin a level on bought stones.
- **By the game's streaks** (user's rule): one piece, no juice or all of it, until it succeeds or something owned runs out or gets dearer; only then is anything chosen. The tables are solved under that rule too.

**What it saves over planning again by streaks,** honing alone, all 40 accounts, 32 plays each on the same luck (% of the gold paid, mean over accounts; best account in brackets):

| Owned | +1% | +4% | +8% |
| --- | --- | --- | --- |
| "Enough" for about 6 levels | 2.8 (13) | 2.0 (7) | 0.7 (4) |
| The same, weapon stones 3.5, embers 2.5 and needles 1.9 times as dear | 7.0 (33) | 7.4 (18) | 1.9 (8) |

Dearer beyond 2 errors in 1 of these 240 cases (5,660 CP at the dear prices, +8%: 2.1 ±0.6%). What it saves in a whole plan: "Owned materials".

On small cases solved in full (`cargo test`, any order of taps, progress always kept) a group played so costs at most 1.5% more than the best there is. **What the tables promise they keep:** plays come out 0 to 2.5% cheaper than that, never dearer, also with little fusion owned (`tables_keep_their_word_without_fusion`).

**What went wrong first, each made some accounts 3 to 140% dearer:**

- **What isn't worked out has to count too much, not too little,** in tables that are played by: levels past a cost cut are closed, and an end whose rest isn't known counts as buying the rest. A guess that is too low draws the play there. For the bound it is the other way round.
- **The cut has to allow for what the stock is worth,** or levels that owned stock pays for are left out.
- **Tables that may change the setting at every tap** see gambles that a streak can't play.
- **One price for fusion from the first plan** is wrong where owned fusion about covers it: 166k was paid that the tables never saw. Nor is it enough to price it by the first plan's use: an upgrade that goes badly eats the fusion, and what is honed instead then has to buy it (34k of 1.07M on one account).
- **Too few states,** 300 with every armour piece told apart: 9% dearer than streaks on one account with many low pieces. Now the 600 cheapest a group, best first; 2,000 save 0.1 points more at 2 to 3 times the time.
- **Playing the tables only where they promise to be cheaper than the first plan** turns down good ones: they come out cheaper than they say, and streaks can't always reach the first plan, which may change juice from tap to tap. Over 1,080 cases played both ways they beat streaks down to a promise of about 3% dearer, and lose below that.
- **These showed only in single cases of the whole sweep,** a mean of 40 accounts hid them. After a change look at the cases that are dearer than by streaks by over 2 errors, and play them again on more luck.

**What it takes** with all 16 threads in use: 0.1 s a play at +1%, 1 to 3 s at +4 and +8%, 9 s at worst (streaks 0.05 to 0.9), as the tables are made anew for every play.

### Owned astrogems

Every owned gem that isn't worn counts as unopened: type and rarity only, 6 types by 3 rarities, each either for gold to cut (900 a process) or for silver, which isn't counted (`Own` in `run.rs`). So they are an owned input of the system astrogems, as stones are of honing.

- **They are cut first, then more are bought,** in one run (`Buyer::run_owned`). Each time the gem is cut next that brings most if 1% CP is worth so much; free ones are always cut. A run may be left at any gem, as with bought ones, so a plan knows what the rest of the owned ones will give on average (`Played::still`).
- **At what price of CP gold-costing ones are cut** has to be set before the runs are made. So there are sets of runs for 100k, 300k, 1M and 3M a % CP, and the plan takes the cheapest for its target. With none or only free ones there is one set.
- **Checked** with every state solved in a made-up market (`owned_gems_are_cut_first`): within 2% of the best, for free and for gold-costing gems, the luck taken off 0 on average.

**What they do to a plan** (2026-12-28 and before, older code that cut them all in one go; 34 accounts with a core, infused to 1M, 1 epic to 2.5 rares to 6 uncommons, all for gold):

| Gold saved, +1 / 4 / 8% | Nothing else owned | Western stock |
| --- | --- | --- |
| 12 gems | 4 / 1.4 / 0.7% | 4 / 1.8 / 0.8% |
| 60 gems | 9 / 6 / 3% | 11 / 7 / 3% |

- **They move the order of play.** Keeping the order that is best without them was dearer by 1.6% at +1% with 60 gems and stones for the need, 10% on the worst account; 0 to 0.3% at larger targets or with 12 gems. The rule ("In which order") sees them, as they are in what it measures: with owned gems it begins with astrogems in 51% (63% with 40 gems and more) of made-up players, without in 12%.
- Cutting 60 gems costs 9k to 166k and gives 0.6 to 1.35% CP, at 30k to 4M a %. Past 300k a % little is added. So free ones count most where CP is cheap.
- **Cutting each against what is really still to pay is no better than the four prices** (2027-01-01; 34 accounts infused to 1M, nothing else owned, none bought after, 48 runs; a test that is not in the repo). One gem ahead, 60 gems save 28.8% at +1% against 29.8, 14.8 against 15.0 at +4% and 9.4 against 9.6 at +8%. Taking whichever is cheaper saves 0.5% of the gold at most, over 2% for 4 of 34 accounts at +1%. The 4 to 6 points that it once saved were against one price for the whole pile.
- **One fixed price for all is bad:** at 1.5M a %, 60 gems made +1% dearer by up to 48 to 119%.
- **Don't join a run bought without them at the gain they gave,** as was done until 2026-12-28: 30 to 80k an account too rosy where the grid isn't weak.

**Pooled means lean on the dearest accounts,** the few over 12,000 CP. Known faults: "State and gaps".

**Polishing is no choice to optimize** (user, 2026-12-24): copies that drop are used, the gold is negligible.

To redo, with `gate` = `cargo run --release -p hf-cp --example gate --`, times on 48 cores unless said:

- `gate runs 256 5e6 > results/runs.jsonl` (by all three rules, 256 to play and 64 to plan by; 36 minutes on 16 threads), then `gate caps >> results/runs.jsonl` (8 minutes on 16) and `gate least >> results/runs.jsonl` (16 minutes). First, and again for new prices; needs `results/ways.bin` ("Buying astrogems"). The file there now has the caps and least costs of 2026-12-26, which still hold; `runs_2026-12-28.jsonl` is the one before, by the old rule and book. `MADE=512 play_check noise` makes the runs on the spot instead
- `gate stocks`: "Owned materials"
- The first test's `orders.jsonl` was made by a mode that is gone; `summary_orders.py` still reads it.

### Owned things bought whole

2027-01-01. Scrolls, relic books, engraving manuals and skill gems, bound or not. `Items` (`items.rs`) is what a player has of them; `Items::used` gives the character and the market to plan with, and everything else works as before: plans, plays, scores and the game. `ITEMS=<json file> far` takes them. It also says which acts of the game that is. Uncut epic astrogems of choice (`epics`) and boxes of them (`boxes`) are in it too, but gem runs have to be made with them (`BOXES=20 gate runs`).

**What there can be.** Scrolls don't renew (`AI notes/Game/Part 2 update.md`), and a slot takes one: so at most five accessory scrolls and a seal scroll are of use to a character, each of any grade. Books 0 to 20 of each engraving, skill gems of any level. Manuals are bound and can't be bought; a slot costs 1,770 and a day brings a handful, so 0 to some hundred, 8,850 at most.

**Fixed rules, before any plan:**

- **Manuals are used at once** (`raise_slots`, to the most CP), they are good for nothing else.
- **A bound scroll goes on at once if it adds CP,** of two slots where it adds most. Solved exactly for one slot and one free scroll (12,240 cases): as good as holding it back until it is best used, 0.2% off at worst. By code that is only in commit ef3fe351.
- **Bound books that fill a step are read.** What is left over makes the next step cheaper: using whole steps only costs 3 to 9% more with 3 of each engraving, 60% in the worst case.
- **The best skill gems owned are put on.**

**Then a matter of prices** (`Market::whole`): a scroll or book that can be sold counts at 95% of its price, which is what not using it brings. For a scroll the 35 pheons (71k gold) fall away, which is most of a cheap one's price. It is offered to the slot it adds most to.

**Skill gems go by four rules** (`skill_gems.rs`; the user's, 2027-01-01):

1. The best owned are worn, and a worn gem never gets worse.
2. Gold stays in gems: an upgrade costs what is bought less what is sold (5% fee), never less than nothing. None is fused or bought to be sold.
3. A bound gem can only be worn. A gem that it replaces is spare: to be fused, or sold towards another tradable one.
4. Bound gems are bought only if the player wants that (`Items::buy_bound`, off by default), and always paid in full.

- **What rule 4 is about:** the gold shop of Part 2 in Korea (`GOLD_SHOP`) has bound gems of level 7 for 20,000 gold from item level 1680, and level 8 for 100,000 from 1750, at 19 and 32% of the market's price. The item level is looked at once, when the plan is made.
- **Why none is made to be sold:** three of a level are at times cheaper than the next one (a level 6 made of low ones comes to 29.5k and sells for 34.4k), so a plan would trade gems until an upgrade is free.
- **Every set is costed exactly,** with listings of several prices, but for over 33 gems of a level fused. Against every way to do it on 96 small cases.

What counting them saves, in % of the gold at +1 / 4 / 8% CP (16 plays, 40 accounts, no astrogems bought, errors 0.1 to 0.2%; with nothing owned 147k / 934k / 2.78M as transferred, 369k / 2.19M / 5.60M infused to 1M a %):

| Owned | As transferred | Infused |
| --- | --- | --- |
| 100 manuals | 64 / 23 / 13% | 65 / 20 / 11% |
| 300 | 100 / 57 / 33% | 100 / 54 / 30% |
| Bound accessory scrolls, all five of grade 3 | 98 / 93 / 81% | 99 / 90 / 56% |
| Grade 4 | 64 / 64 / 42% | 5 / 1 / 0.5% |
| Grade 5 | 60 / 35 / 13% | 0 |
| The same to sell: grade 3 | 0 / 0 / 0.5% | 0 / 0.1 / 1% |
| Grade 4 | 2 / 3 / 4% | 0.6 / 0.2 / 0.1% |
| Grade 5 | 30 / 19 / 7% | 0 |
| A seal scroll of grade 5 | 95 / 86 / 76% | 98 / 89 / 74% |
| Grade 11 | 60 / 58 / 47% | 65 / 58 / 36% |
| Grade 15 | 35 / 29 / 17% | 18 / 6 / 4% |
| 3 bound books of each engraving | 1 / 4 / 3% | 8 / 5 / 3% |
| 8 | 34 / 25 / 14% | 31 / 18 / 10% |
| 20 | 35 / 34 / 28% | 33 / 25 / 20% |
| 20 to sell | 0 / 0.1 / 0.3% | 0.6 / 0.5 / 0.4% |
| 11 tradable skill gems of level 7 | 19 / 12 / 7% | 19 / 8 / 5% |
| 11 bound ones | 8 / 5 / 3% | 5 / 3 / 2% |
| 3 tradable of level 9 | 37 / 24 / 14% | 37 / 19 / 11% |
| 3 bound ones | 35 / 23 / 13% | 34 / 18 / 11% |
| All worn skill gems bound | -0.5 / -0.8 / -0.8% | -1 / -0.9 / -1.2% |
| Some of everything | 100 / 77 / 60% | 100 / 59 / 35% |
| Bound skill gems of the gold shop allowed, all 40 | 3 / 5 / 4% | 7 / 4 / 3% |
| The 5 accounts with most gems at level 6 or 7 | 17-52 / 38-73 / 26-65% | 55-68 / 41-77 / 24-59% |

- **The plan's figure** is as near as with nothing owned: 0.4% too dear at most, 1.6% too cheap.
- **The shop is worth nothing to who wears level 9 or better,** or level 8 below item level 1750. Above it the 4 accounts with mostly level 8 save 0 to 60%: a bound one frees a tradable one to be fused.
- **Every play was done again in the game,** act by act: 86,000, all at the same gold. The table is from just before the gem rules got their present form; of 600 results done again 594 are the same, the others 0.6% dearer at most.
- **What a planner loses that doesn't know how gems are sold** (by ef3fe351, among the sure upgrades, prices as they are to a quarter of that): of fusing 1.1 to 2.6% of all gold, 10% at worst; of listings that get dearer by 2% with each one bought under 0.1%, by 10% up to 0.7%. At today's prices only 5 to 11 of 40 plans buy any.
- **The slot solver must not get a free scroll:** it takes scrolls for unlimited, so it uses one again and again and hardly ever ends.
- **Time:** the gem sets take 5 s for a character without any gem (9 s with the shop), 2 s from level 3, 0.3 s from level 6.
- **Not counted:** silver for engraving slots (8.85M a slot); that tradable gems are shared by the roster, so that selling one takes it from the others.

To redo: `GROWN=1e6 cargo run --release -p hf-cp --example items -- <empty file> 16 > <file>` (6 minutes on 16 threads; `CP`, `ONLY=books`), `python -X utf8 summary_items.py <file>`.

### Judging a policy

**A play is mostly luck:** its gold varies by about 37 / 29 / 20% of the mean at +1 / 4 / 8%. So `play` gives a **score** beside the gold: the same mean with the luck taken off. Proved for any policy in `../theory/` (section 7, `Measuring.lean`); built 2026-12-25.

**How:** at every random step, what the plan says is still to pay after the result that came, less the mean of that over all results, is taken off.

- **`Luck::pick` (`luck.rs`) does the draw and the mean from one list of chances,** which is what the proof asks for. Every random step has to go through it: a streak's tap, an upgrade, a phase rise, a roll of lines, a gem run. The guess may be bad, it only leaves more noise.
- **Luck is by what it is for** (a piece's level, a slot's nth infusion), not by when it is drawn, so policies compared on one case meet the same luck.
- **Every case has its own luck** (`Luck::new(case, play)`), so errors of cases add up as independent, but for the runs of gems, which all cases of an account share (next).
- **Bought gems are scored over all runs at once** (2026-12-31). What a run comes to doesn't depend on the rest of the play, so where a play buys gems its score has the mean over every run on file, from what is needed then to what is still to pay after them, and the play goes on with one of them. Right on average whatever the guess, and good at any strength of grid, where no simple measure of a gem says what the rest will cost: on bare and middling grids 20 to 35% of the gold for gems stays noise by any tried.
  - **Where some run falls short of the target the mean has no end,** so there only the luck gem by gem is taken off: with gems alone a play's score varies by 4 to 6% (13% in the smallest case; gold by 20 to 33%), so 32 plays give about 0.9% instead of 0.3%; 256 plays with a run each are as good as the mean. Same means within their errors.
  - **Plays that share runs share an error,** so take the error from `judged`: that of the plays and that of the runs. `Paid::runs` has what each run came to, to compare two policies or pool cases run by run.
  - More runs make it nearer, more plays don't: with 256 runs 0.2 to 0.4% of the mean is left (mean square over 28 cases), less by one over the root of their number.
- **A policy can buy and cut gems itself in `game.rs`** (`Act::Buy`, `Act::Cut`, by a way in the book), with its luck taken off by the gain and by the price in the end. Option by option (`Uncut`, `Process`) the guesses are still 0, so that luck stays in.
- **A gem run is played beforehand** (`gate runs`), so its luck is taken off gem by gem along it, told in two ways: by what the gain does to what is still to pay, and by the price in the end of the gem that came against the others that could have. Both are 0 on average whatever the weights (Proposition 7), so each is weighted for the least noise, fitted on the runs planned by only (`Played::weights`). `Luck::nth` gives every play of a case another run.
- **The gold of a play is a little too even where gems are bought:** a stretch of buying is charged at its mean number of gems (`Stretch::gold`). Means and scores are right, spreads are not. With the number drawn as well (geometric; 7,550 CP, nothing owned, infused to 1M, 600 plays), gold varies by 48 / 25 / 20% of the mean at +1 / 4 / 8% instead of 36 / 24 / 19%. The luck in what cutting one gem costs is still left out there.
- **Luck of less than one gold gets no weight:** it is rounding, as where what comes after the gems costs the same whatever they gain. A weight fitted to it put what was still to pay trillions below zero in the middle of one play, which then never ended (2026-12-27; none of 2,880 plans made before a play had such a figure).

- **Tried for a better guess, no better:** weights by step instead of by run (a regression on what was still to pay after every gem), and gains, willpower, points and effects of a gem as measures of their own. Fitted on 64 runs they add more noise than they take off.

**Checks** (`play_check every`: every way a play of some steps can go, up to 7,056 ways; honing by all four ways of planning again, infusion of both kinds, gems, honing on owned stones first, and the order by the rule, 10 accounts; 1,853 walks on 2026-12-27, those with gems, honing first and the rule again on 2026-12-28, 267 walks):

- The mean score is the mean gold to rounding (1e-10 at worst), with the plan's guesses and with senseless ones.
- Chances wrong by 2% in the mean are caught, except in 77 gem cases where the first and last result have the same guess, which is what that test shifts by.
- **Infusion** was walked again for longer (2026-12-26, `TURNS=12 MOST=1200`, 45 minutes of a node): 2,123 walks, 1,200 of them of 5 or more in a row, 77 of 13. Mean score off by 1e-12 at worst, every wrong chance caught.
- **The weights of gem runs are not in these walks.** Over all runs on file, at 3 needs and 4 prices of CP, either luck is 0 on average within 0.1% of what is paid.
- Whole plays, 32 on each of 160 cases: gold less score +0.9 ±1.2 / -0.6 ±0.7 / -0.1 ±0.4% at +1 / 4 / 8%. An older check at +4%, 400 plays on each of 40 cases: +0.19 ±0.25%, no case over 2 standard errors off.

**Noise,** 40 accounts by 4 stocks, 32 plays each, median case (`play_check noise`, `results/noise.jsonl`):

| | +1% | +4% | +8% |
| --- | --- | --- | --- |
| Gold of a play varies by, % of the mean | 37 | 29 | 20 |
| Score, first plan kept | 0.0 | 2.1 | 1.8 |
| Score, planned again by streaks | 0.8 | 3.6 | 2.3 |
| The same, worst tenth of cases over | 9 | 9 | 7 |
| Difference of streaks to the first plan, on the same luck | 0.0 | 1.2 | 0.5 |

So a case at +4% by streaks takes about 300 plays for 0.2%, where gold alone takes 20,000. That table is from before gems were scored over all runs, when most of what was left came from them: without any it is 0.3 / 0.6% at +4 / 8%, first plan kept. Since then the error of a mean of 32 plays by tables is 0.21 / 0.43 / 0.18% in the median case and 0.66 / 0.55 / 0.34% in mean square, from 0.21 / 0.60 / 0.31 and 0.88 / 1.35 / 0.51, in the same time (28 cases, 256 runs a rule). At +1% most of what is left is not from gems. Tried for less of it, no better: more measures of a gem's luck, stratified and Latin hypercube draws of runs.

**What it already shows** (the stocks are 0, 0.3, 1 and 3 times "enough", so not comparable with the sweep above):

- **Planning again saves** 0.3 / 0.5 / 0.4% (±0.07 / 0.03 / 0.02) by streaks at +1 / 4 / 8%, 0.1 / 0.3 / 0.2% by upgrades, 0.3 / 0.4 / 0.3% by taps. `saved`, the sum by the plans' means, gives the same within 0.01 points. By taps can do all that streaks can, so it must be planned worse where it saves less.
- **The plan is too cheap** by 0.6 ±0.3 / 0.7 ±0.1% at +4 / 8% against the first plan really kept, and right at +1% (+0.2 ±0.2). `Paid::along`, the score so far and what the plan says is still to pay after the gems and every slot, shows where a plan is wrong: it was the bracelet, the last slot (next section).

**When using it:** set the number of plays beforehand (never by time or by what came out), and play a policy picked as the best of many again on other luck.

To redo, with `check` = `cargo run --release -p hf-cp --example play_check --`, times on 16 threads:

- `check every results/runs.jsonl` (`TURNS`, `MOST` seconds a case; 5 minutes), `check error results/runs.jsonl` (1 minute)
- `check noise results/runs.jsonl 32` (`EVERY`, `CP`, `LUCK`, `NEED`, `WAY`; 40 minutes, 5 with `WAY=kept`); with an empty file no gems are bought
- `python summary_plays.py every|noise|saved <file>`, `against <file> <other>`: how much dearer the other file's plays are, on the same luck

### The game apart from the policies

`game.rs` (2026-12-26) is the game alone: the state of an account, every act there is (`Act`), what it costs, and how its luck falls. A `Policy` (`policies.rs`) is shown the state and names an act or gives up. It never holds the `Luck`, so it can't look ahead, and any policy can be scored, a learned one too. A play that gives up, or takes 20,000 acts, has not `reached` the target and counts as failed.

**What can be done,** by the rules of Part 2 in Korea: tap with any juice; infuse, alter a rolled line with a controller, save, use a scroll; buy skill gems and books; raise an engraving's slot for manuals; open coins and chests; polish with a copy, reroll a line with a tuning stone; buy astrogems and cut them by the book, or cut them option by option, with rerolls and reset tickets; go on with a run of buying astrogems played beforehand. What is not: gap 9.

- **Owned things are free,** what is left over is worth nothing, but honing materials in lots ("Several prices for a material"). Controllers: owned ones first, then 3 of a kind at 35 and 100 crystals.
- **A roll waits unsaved** until the next infusion, and through a scroll. A scroll sets phase and lines and clears the xp.
- **The grade of a line without CP** is drawn too, as its kind can be altered.
- **Buying gems by the book** needs a `Buyer` of the character (`Game::buying`). One gem an act, so the luck in how many it takes is in the gold; that in what cutting one costs is not. The policy `Gems` buys by any of the planner's rules. On two accounts it comes to the same as the planner's runs (within 1.6 errors, 600 plays), and its score needs 2 to 130 times fewer plays than its gold (`policies gems`).
- **Buying runs keep no gems on file,** so after one no gem can be cut by hand in the same play.
- **A flashed polishing line can't be rerolled if it is of the best kind of its place,** the rarest one: seen in game on a normal and a special line (2026-12-28).

**The score** is taken by one guess for all policies: what the cheapest sure upgrades would cost for the CP still needed (`Guess::Sure`), for a tap what the rest of the level costs. Luck is kept by kind (taps, materials, phases, lines, gems), and how much of each to take off is fitted on the other half of the plays (`scores`), between 0 and 2 times: without those ends a few odd plays blew it up. So a policy needs no guess of its own.

**The planner is played again in it:** `gate::play` notes every act (`Luck::done`), and the game has to come to the same gold on the same luck. It did in all of 30,720 plays (40 cases, 3 targets, 4 ways of planning), gem runs and all. So did 2,880 plays in the order of 2026-12-27, and 240 in the order by the rule. Doing so showed two small faults of the planner, both mended: going back to buying astrogems could pay twice for a stretch that gained nothing (3% of stretches), and a level more than needed was honed where the first plan had one.

**Checks** (tests in `game.rs`, half a minute; `policies every`):

- Every way small plays of the eight simple policies can go, with and without something of everything owned: the mean score is the mean gold to 1e-11, by the guess and by senseless ones; chances wrong by 2% show.
- Honing the cheapest level without juice costs what those levels do on average; one infusion slot comes to what `Solved::stats` says, up to 500 infusions a play; a gem cut by the solver's advice to what `Cutter` says (100,000 plays a rarity); controllers follow the official odds; after 300 random acts the character is what its parts add up to.

**Simple policies against the planner** (`policies compare`, 2026-12-26; every test account once, a stock of 0, 0.3, 1 or 3 times "enough" each, 100 plays, the planner's 64, on the same luck). Dearer than the planner's first plan, all gold pooled:

| | +1% | +4% | +8% |
| --- | --- | --- | --- |
| Planner, planned again by streaks | -0.2 | -0.6 | -0.3 |
| Planner, as if sure upgrades cost 0.3 times as much (infuses too little) | +1 | +2 | +2 |
| The same, 3 times as much (infuses too much) | +26 | +19 | +19 |
| Greedy: most CP for its gold right now, as if nothing were owned | +95 | +58 | +65 |
| Cheapest level first, no juice, no infusion | +243 | +288 | +318 |
| Every slot infused to phase 5, then the same | +352 | +263 | +305 |
| One piece to 25 after another, all the juice | +915 | +580 | +460 |
| Greedy, a random act 5% of the time | +1,300 | +470 | +380 |
| The same 20% / 50% | +2,950 / 4,700 | +1,430 / 3,250 | +1,400 / 4,150 |
| Random | +9,000 | +11,100 | +16,700 |

Errors: 0.3 to 1.8 points; with random acts 1 to 6% of the figure.

- **The score orders them as they should be:** the more random acts or the more bent the plan, the dearer.
- **None beats the planner clearly.** Only greedy comes near, once 0.5 ±0.1% cheaper (1,979 CP, 0.3 times enough, +8%), one case in 120: a place to look for what the plan misses.
- **Gold and score agree** in every row, 2.8 errors apart at most, by the crude guess (a price for 1% CP) too.
- **Noise of a play,** gold and score, in % of the mean: planner 30 and 6 to 9; simple ones 15 to 67 and 1 to 7 (the chaser 25 at +1%). Random acts are a policy's own luck, not the game's, so no score takes them off: 45 to 146, as gold.
- **To compare versions of the planner keep to its own score** (`play_check noise`, about 2%): its guess knows the plan.
- **Failed:** one play in 100 of random (13,195 CP, +8%).

To redo, with `p` = `cargo run --release -p hf-cp --example policies --` in this folder: `p every results/runs.jsonl` (`EVERY`, `MOST` seconds), `p again results/runs.jsonl 4` (replays only), `p compare results/runs.jsonl 64` (`EVERY=4`, `ONLY`, `CP`; the planner's part 25 minutes on 14 threads, the simple ones 10), then `python -X utf8 summary_policies.py every|compare <files>`.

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

### Chests and other sources

`sources.rs`, 2027-01-01. Owned boxes, growth coins, token shops, bundles for gold and raid extra chests are all a `Way`: gold for one, the materials (`gives`) and things bought whole (`items`) in it, and what it draws on, each with a limit (boxes of a stack, coins, tokens, purchases left this week). `Sources::choose` says how often to take each for a target, `Sources::open` what is owned then; after that everything is planned as always ("Owned things bought whole"). `SOURCES=<json file> far` takes them. `game.rs` has the same type, `Act::Open` takes a way.

**What there is** (`AI notes/Game/Part 2 update.md`, "Income, events and shops"): nearly all choice boxes choose within one kind of thing. Token shops mix them.

**How it is chosen** (`choose`). Every answer is planned, and the cheapest plan kept:

- **Materials by a linear program:** the ways cover what a plan would use for the least gold, with the market as the last resort; what is over goes to either core. It is asked for what honing would use if it brought 1/4, 1/2, 3/4 or all of the needed CP, for as many times that as the free ways can feed and as all ways can, and for as much as there can be of each material.
  - Without more than the plain use it piles everything on cores where far more honing pays, up to 61% dearer.
  - Without what paid ways could feed too, they are only bought for what would be honed anyway, 1.3% dearer pooled and 5% at worst.
- **Then one way at a time,** things bought whole and materials of which there are few (20 at most): as many more or fewer as there can be, two thirds of that and so on, each time in place of any other, with the materials fitted around them again. In the end single boxes, with the others left as they are.
  - **From the three best answers so far,** as often two ways have to change at once. From the best alone 2 to 13% dearer in a few made-up cases.
  - Rounding the program's answer without this costs 2 to 3% with few boxes.
- All of it twice, the second time by what the best plan uses.

**When they are opened** (`Closed`; `Rule::closed` in a play): what holds things bought whole at once, as those go by fixed rules. Materials as late as possible: a box only when something in it is needed, and before each group of honing and after each level the closed ones are split again for what is still to be honed, if that comes out cheaper. The plan itself knows nothing of that, and counts them as open.

**Tested on made-up choices that are hard on purpose** (`examples/sources.rs`): every split planned, up to 400 a case, and the rule's answer against the best of them. 40 accounts infused to 1M, +3 and +6% CP, 552 cases, first-day prices:

| Case | The best saves | Rule dearer than it, pooled / worst | All in one thing |
| --- | --- | --- | --- |
| Materials of one stack | 25% | 0 / 0% | +5% |
| Two stacks that share some | 37% | 0.01 / 1.6% | +60% |
| Skill gems | 25% | 0 / 0% | +4% |
| Each thing with a limit | 23% | 0 / 0% | +20% |
| Scrolls | 20% | 0 / 0% | 0 |
| Books against a gem | 23% | 0 / 0% | +2% |
| Books and gems that only count as whole steps | 43% | 0.7 / 12.9% | +8% |
| Bundles of several things | 76% | 0 / 0% | +0.3% |
| For gold, each a little under its worth | 26% | 0.2 / 6.7% | +17% |
| All | 28% | 0.02 / 12.9% | +15% |

- **The rule was tuned on 5 of the accounts only.** On the other 35 it finds the best in 466 of 478 cases, 0.03% dearer pooled, over 1% in 8.
- **What is left** are steps where two things have to change at once by different numbers, and things for gold worth hardly more than they cost.
- **A choice takes** about half a minute with five ways and 20 boxes on 2 threads.

**Opening late saves 0.06% (±0.01)** against opening all at the start: 45 of 160 cases cheaper, 1.9% at best, 12 dearer, by less than two of their errors but for one (materials and two stacks, +4 and +8%, 64 plays each, every one done again in the game at the same gold). Knowing all luck beforehand would save 0.7%, so there is little to gain by any rule. Owned materials are honed first, when little is known, and a plan uses up every box it takes.

**The gold shop's ark grid box** (`ARK_BOX`; `Items::boxes` is how many may be bought): 3 epic astrogems of a kind one chooses for 40,000 gold from item level 1700, at under half of the market's price. Gold really paid, 40 accounts infused to 1M, 64 plays, errors 0.1%:

| May be bought | +1% | +4% | +8% |
| --- | --- | --- | --- |
| 20 | -12% | -13% | -9% |
| Any number | -12% | -13% | -11% |

- **By account from nothing to 48%:** 13 to 16 of 40 save over a fifth, 24 / 13 / 9 under 1%, nearly all of which buy no gems for that target, with boxes or without.
- **20 are as good as any number** for all accounts at +1% and for 36 at +4%. At +8% any number saves 1 to 13% more for 12 accounts, most of them over 6,000 CP.
- **One plan gets dearer with cheaper gems,** 1,918 CP at +1%, by 7% (5k gold): the three rules for buying are not the best for every small target (gap 8d).
- **Not confirmed in the game:** the price and that there is no weekly limit are from the client. The core in the box isn't counted.

**What it leaves out:**

- **Astrogems in a choice** count at what one costs on the market, if the plan buys any: another number of them would need runs of its own.
- **Tuning stones and gear copies,** which raid extra chests also hold, as the planner doesn't plan polishing.
- **That boxes can wait,** in the plan: it expects what opening them all at once would give, a little too dear.
- **Scrolls in a box** are taken as bound, as all in the client are.
- **The solver for slots must not get anything free and unlimited:** every way needs a limit.

**Coins** (`Sources::coins`): 10 coins I give 3 destruction or 30 guardian, 20 a fusion, 125 an accessory and 375 a treasure core; 50 and 150 coins II the cores. Gold really paid that they save, and how much dearer the plan is with every coin put into guardian stones, worth most on the market (2026-12-26, by the rule before, which is in commit 1596bfbd with its test, `gate coins`, and comes to the same within 0.01%; 40 accounts infused to 1M, 6 stocks, 800 cases, 32 plays):

| Owned | Coins I | Saved, +1 / 4 / 8% | All guardian, +1 / 4 / 8% |
| --- | --- | --- | --- |
| Nothing | 3,000 | 19 / 4 / 2% | +2 / 0 / 0% |
| Nothing | 30,000 | 46 / 22 / 12% | +35 / 9 / 3% |
| Western | their own | 11 / 6 / 3% | +10 / 5 / 2% |
| Western rich | their own | 9 / 11 / 8% | +10 / 12 / 8% |
| Western | 30,000 | 20 / 14 / 8% | +16 / 12 / 6% |
| All cases | | 22 / 14 / 10% (±0.1) | +15 / 10 / 6% |

- **Coins matter,** about 12,000 (the median of the Western states) save 3 to 11%.
- **The split is as good as the best of all 70 into quarters:** within 0.1% pooled. Over 5% dearer in 2 of 2,400 plans, 12 and 16%, both one account of 1,602 CP with 100,000 coins and nothing else.
- **Guardian stones only while few coins and few stones are owned.** With more, most go to destruction and fusion, about a fifth to accessory cores, next to none to treasure cores.
- **Coins II go to accessory cores:** all of them there is within 0.1% pooled of the best split (720 cases). At +4% on a Western stock 30,000 save 8%, 100,000 20%. Karma alone was seen to give 48,000 and 122,800 (`AI notes/Game/Part 2 update.md`, Gaps); the test accounts own none.
- **A coin saves far less than its market worth of 33 gold** once there are many: at +4% with nothing owned 25 gold at 3,000 coins, 14 at 30,000, 7 at 100,000.
- **Assumed:** loose Destiny Shards give 3 coins per 1,000, as character-bound pouches do. The notices say they become coins without a rate; one Korean character fits it to 0.3% (`AI notes/Game/Part 2 update.md`, "What transfers"). Tradable coins, which sell at a fixed 10 gold, are treated as bound ones.

To redo, with `sources` = `cargo run --release -p hf-cp --example sources --`, times in hours of one core:

- `sources 3 6 > <file>` (24; `CP`, `ONLY=books`), `LATE=64 ONLY=materials,stacks sources 4 8 > <file>` (30), `python -X utf8 summary_sources.py <files>` for either
- `BOXES=20 gate runs 256 5e6 > <runs>` (7), `GROWN=1e6 far <runs> 64 +1 +4 +8` (0.3)
- The results are in `avon-run/src/`.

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
- **The bound by one price of CP is loose, most at the kink.** Don't read the gap to it as something to gain. The one in hindsight is near ("How far from the best").
- **Merging near sets of lines is fine to plan by, not to play by:** with sets within 0.1% CP taken as one, a slot can seem to reach the target and fall just short, and the next sure upgrade cost one account 1.4M more. `play` sorts the sets anew at each slot's turn by what they are worth on the character as it is, never one that reaches the target with one that doesn't (`Slot::turn`), and decides every infusion on that. The site must check the real CP too before it says stop.
- Two treasures at +1 and +4% are the worst: 5-7% lost by the old rule.

**Honing** (`honing_small`: three real upgrades of 12% or more a tap and purchases, any order, juice or not, giving up at any time; 80 cases a cell).

**What is played now is nearer to the best than this table's "planned again":** "Honing with owned materials".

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

To redo: `cargo run --release -p hf-cp --example gate_small -- 2` (2 minutes on 16 threads; `3`, longer), `EVERY=5` for every fifth case, then `python summary_small.py <files>`; `--example honing_small`, then `python summary_honing_small.py <file>`.

## Data

| `data/` | What |
| --- | --- |
| `tables.json` | Every number of the systems, each part marked client, official, datamined, derived or community |
| `weights.json` | The CP weights, written by `weights.py [tag]` from a client in the game files' history (`AI notes/Game/Game files.md`). Run it again after a patch |
| `sources.json` | What requests, compass, Paradise, Guardian Frontier, companion expedition, Ark Booster and the shops give, written by `sources.py [tag]` from a client. Run it again after a patch |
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
