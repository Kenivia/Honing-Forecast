# Combat power target: research

**Part 1 research, kept for reference** (`../README.md`); only `part2/` and the Part 2 section are current. Problem 1 below is now combat-power-gate, problem 2 combat-power-main.

Proofs of concept for "reach combat power (CP) X". Nothing here is a working model.

Earlier research (CP law, ark grid, astrogems, loseii) is in `ignored/astrogem/FINDINGS.md`; it moves here later.

## The problems the site will solve

Three, told apart by what gives when luck is bad (agreed with the user, 2026-12-22). All three are likely to be built in time, the easier of the first two first.

| | Who | The user's question | Fixed | Best on average | Bad luck costs |
| --- | --- | --- | --- | --- | --- |
| 1. **Target** | a main that wants X now | What is the cheapest way to X? | CP | gold | more gold |
| 2. **Budget** | anyone with B gold to spend | How far does B get me? | gold | CP | less CP |
| 3. **Alt** | a character in no hurry | Is getting to the next threshold worth it, and what do I do now? | neither | extra earnings less cost | time, or giving up |

- **Notes:** target `research/experiments/combat_power_target/README.md`, budget `research/experiments/combat_power_hard_budget/README.md`. Alt is only defined, below; to be worked on in its own session.
- **G is never asked for.** On average all three trace one curve of CP against gold and G is its slope, but it answers no question a user has.
- **With both X and B given,** follow the target plan and show the chance that it stays within B (proposed, not decided).

**Alt, defined** (user, 2026-12-22): the next CP threshold y raises weekly earnings by e_y; maximise the increase in earnings less the cost of getting there.

- **It is the priced problem** (`problem.tex`, equation 1) with earnings as the gain: a step function of CP, in gold, so G = 1. Stopping is always allowed, so a run that turns bad is given up when what is left costs more than y is worth.
- **More than one threshold** only adds steps to that function.
- **To settle:** over how many weeks e_y counts (a weekly amount against a one-off cost); that waiting makes materials free, so when to spend matters as well as whether; and the value of getting there sooner. Prices, thresholds and what each earns are needed as input.
- **From the target problem:** the cheapest set to y and its mean cost carry over, as does the gem cutting with another worth of falling short (at most what y is worth).

## Framing (decided with the user, 2026-12-11)

- **The problem stated mathematically,** for this framing and the hard budget together, with what is proved about them: `research/theory/` (`README.md`, `problem.tex`).
- **The knob is G, gold per 1% CP.** Every system maximises E[%CP gain] − E[gold cost] / G.
  - CP is a per-part product, so %CP (100·Δln CP) nearly adds up across systems (exactly: The CP model). With gold priced at G, systems separate, apart from owned stock inside honing and gems competing for the grid.
  - Sweeping G traces the curve of expected CP gain against expected gold; G is its slope.
  - A budget maps to G by a 1-D search (E[spend] = B, or a spend quantile). The budget is then met in expectation, not guaranteed.
  - Why not a hard budget: the frozen-plan losses and the cost of exact policies (Frozen plan loss) come mostly from the hard end, where unspent gold is worth nothing. In the game it carries over to next week.
  - **Beside it: a CP target at the least mean gold** (user, 2026-12-22), for a main character that wants X now; it does not replace the budget. `research/experiments/combat_power_target/README.md`.
  - A hard budget was built beside this in `research/experiments/combat_power_hard_budget/README.md`; honing (`research/experiments/combat_power_crate/src/budget.rs`), gems (`budget/gems.rs`) and purchases run under it as steps in any order (`budget/steps.rs`).
- **The default G is the account's cheapest improvement** (user, 2026-12-12): the lowest gold per 1% CP over honing with the bound and roster-bound materials owned, its lowest gem, and later other systems (The default G). It is a lower bound: the user raises it to open the systems that cost more, and so do the experiments.
- **G is not a shadow price.** Per-material marginal prices failed as the optimizer's guide, so honing is costed by the full pipeline. G is the exchange rate between the objective's two terms, searched directly.
- **All gold is tradable gold** (user, 2026-12-11). The user chooses how much gold they have; that amount sets G, and so how much the plan is willing to spend. Bound and roster-bound gold get no special treatment: the exact pool state is too costly for the gem DP and a per-pool price approximation was not good enough. `World::new` enforces it: whatever gold the input has, honing sees none owned, at face value.
- **Honing materials stay inside the honing pipeline.** They are owned in the same three bands, and tradable ones can be sold; the leftover valuation already covers both. Only gold crosses systems, at face value.
- **Roster-bound and tradable stock is per character.** A user who doesn't want a character to use some of it leaves it out of that character's state; no roster-wide planning.
- **Only whole plans are scored.** A plan's figures are E[gold] and E[%CP] of the whole plan, evaluated together (stock, CP coupling and gem interactions all make steps depend on each other). No per-step figure (a step's cost per 1% CP, an increment over a prefix) is used in any computation or shown to the user, except to set the default G.
- **Honing at a fixed G needs no tap caps.** At market prices a frozen least-mean-gold plan is exactly optimal for fixed goals (Frozen plan loss). What remains is which set of levels to do, chosen as a whole plan, levels of one piece in sequence.
- **Astrogems** use the cutting DP at G. Lookahead across uncut gems is the open problem (Cutting two gems).
- **No future gems are expected** (user, 2026-12-12): a plan uses the uncut gems owned now. Forecasting income will later just overwrite the owned amounts. Income is about 4-5 epics a week (user), uncommon : rare : epic about 6 : 2.5 : 1; the true rates are unknown. Gems left uncut can be fused or put in a random box (about 10 a try); worth nothing for now.
- **Re-planning is the product's loop.** The user enters their state, gets the next steps, does them and reports back. A plan only has to hold until the next report.
- **The policy outputs the order and each step's instructions** (juice plan, how to cut), looking at the whole state and the whole plan; that is the lookahead. For now an exhaustive search over every order on small cases; heuristics, likely a learned (neural) policy, later.
- **The cost distribution is the Monte Carlo `gold_samples`** (`crates/core/src/ui/gold_dist.rs`) for now.
- **Out of scope:** bracelets (removed in Part 2); the exchange of honing materials for astrogems (small); raid extra boxes (for now).
- **The PoCs below were built for a hard budget** (chance of a target within B, or mean CP within B). Their findings on plan shapes and frozen-plan loss still hold.

## Inputs

What the scorers are fed, for today's live game (the 2026-12-16 patch; Part 2 not included).

- **Use the sets of `cp_model/scenarios.py`** for anything new: `dps.json` (60), `support.json` (30) and `held.json` (60 DPS, 30 supports, other players; for a final check only), spread evenly over the item level bands. Each is one real character: its own CP model, vambrace, ark grid and skill gems. One format for both framings, read by `examples/budget_gems.rs`, `budget.rs` and `ahead.rs`. No policy has been run on them beyond a few plays to see that they load.
- **Not real in them:** the owned stock (a saved state of about the same honing level, cut to the 3-6 upgrades kept), the uncut gems (made up, at the rates the user gave) and which upgrades are on offer. So how gains split between systems still partly reflects the design. Serca gear only: no scenario has advanced honing.
- **Accessories and bracelets are never upgrades,** as Part 2 replaces them. They only count in what the character has.
- **Every older set and result is on out-of-date CP stats,** one character's for every account:

  | Set | Main stat and weapon power from elsewhere | Vambrace |
  | --- | --- | --- |
  | `policy_tuning/`, and through it every set of `../combat_power_hard_budget/gen.py`; `honing_poc/`, `gem_tuning/gen.py` | 219,014 and 50,194 | no |
  | `gem_tuning/accounts.py` (default G), `paths/` | 105,160 and 18,200 | yes |

  - On the first row a honing level is worth 11-16% less %CP than on the second, so honing's absolute gains, and its share against gems, are too low in those results.
  - Both leave out the main stat and weapon power percentages, count the Chaos Star core "Weapon" as an Attack core (too strong: 3.5% against about 2.6% at ancient, 17 points) and have no supports.

## The CP model

`research/experiments/combat_power_crate/src/cp.rs` (honing, vambrace, advanced honing), `src/astrogems/mod.rs` (ark grid) and `src/floor.rs` (skill gems), for both roles. Coefficients: `combat_power` in `game_data.json`, from the client's `EFTable_BattlePoint`. `cp_model/characters.py` makes the model of a real character; `cp_model/check.py` tests it.

- **Base attack** = (√(main stat × weapon power / 6) + flat) × (1 + attack %). Flat is the vambrace's; attack % is skill gems, stone and the vambrace's limit breaks (+1% at 10, 15, 20).
- **Main stat and weapon power carry percentages** (main stat 9% on half the characters, less on the rest; weapon power about 7%), which multiply what honing adds.
- **DPS:** CP = 288 × base attack / 10⁶ × Π(1 + factor). Every system multiplies, so %CP (100 × Δln CP) adds up, but for skill gems and the vambrace sharing the attack %.
- **Support:** CP = 124 × base attack / 10⁶ × Π(attack factors) + 12 × HP / 10⁴ × Π(HP factors). A sum, so a support's model also has the attack part's share of CP (median 0.77 / 0.82 / 0.86 / 0.90 by band from 1700 / 1740 / 1760 / 1780) and HP by level.
  - Honing armour and the vambrace moves both parts. The grid, skill gems and weapon move only the attack part, so they count times the share.
  - HP factors are a few engravings, accessory and bracelet lines, the support Paradise orbs (130 bp), and the rare Chaos Star core "Salvation" (a character with one is left out).
  - HP = (vitality × the class's HP per vitality + flat HP) × (1 + vigor / 14,000) × HP %. Vigor is what armour quality gives, 7,000 at most.
- **Temporary buffs show in the stats but don't count in CP**: main stat, weapon power, vitality and HP from food and feasts, and what a bracelet gives in combat. `characters.unbuffed` takes them off ("Buffs" below). Roster-wide main stat and vitality do count.
- **Negative stone engraving "Atk. Power Reduction"** (1800): ×0.98 / 0.96 / 0.94 for a DPS at 5 / 7 / 10 nodes; nothing for supports.
- **A core's option needs its ark passive node** (`nodes` in `game_data.json`, `IncludeEffectNodeId` of `ArkGridCoreOption`): cores of the class's other build give no CP.
- **Esther weapons** (items 113514xxx) have a factor of their own, 190 bp at +8 and +9 and 237 at +10.
- **Skill gems:** 64 bp a level for DPS (on 64 at level 0), 125 for supports, plus their base attack. Tier 3 gems have their own, lower factors (`skill_gems` in `game_data.json` has the tier of each); they count in a character's CP but are not offered as upgrades.
- **Ark grid:** nodes are 400 / 700 / 1000 bp at 120 levels for DPS and 600 / 1050 / 1500 for supports (options 2001-2003 and 2011-2013, the same places on the gems). Cores by `core`'s kinds. The Chaos Star core "Weapon", which most supports wear, has no factor of its own but adds weapon power: `cores` works out what that does to the model's character.
- **Advanced honing** (lower tier only) adds item level, and 2% of the piece's own stat at 30 and 5% in all at 40. That percentage is not in the tables: it was read off 3,500 real weapons.
- **Counted differently than shown:** evolution points less 40, engraving table keys are the decoded level plus 4, enlightenment points up to 100.

### Buffs

`characters.unbuffed`, from the stats and gear alone (never the CP). About a third of profiles have one on, two thirds of supports.

- **One feast, one food and one snack at most** (`SkillBuff.UniqueGroup` 80002, 80000, 80001; all variants in `buffs` of `game_data.json`), and the bracelet's own buffs (`bracelet_weapon`).
- **Weapon power over what is worn** is nothing, or exactly a feast (1,600 / 1,800 / 2,400 mostly), a bracelet buff still running (Readiness, Analyze and Elasticity, by stacks) or the Flutter Lollipop's 600. Amounts are before the weapon power percentage.
- **Vitality of such a feast** comes with healing (stat 41), which tells it from the variants with attack speed or defence.
- **Food** is "all main stats" (stat 11) less the bracelet's line: 3,000 / 6,000 / 12,000. The same main stat comes with 12,000 HP, 4,500 vitality or neither.
- **HP feasts** are +10,000 HP, with +10 points of HP % or without. Without a feast HP % is 119 at most.
- **Flat HP and vitality from no worn piece** (roster-wide) tell the rest apart: 8,000-13,000 HP on nearly everyone, 30,600 vitality at most. A combination of food and feast is right if it leaves that. These limits, and the order of likely foods, are read off profiles (`ROSTER_HP`, `ROSTER_VITALITY`, `HP_PCT`, `FOODS` in `characters.py`).

**Checks** (`cp_model/check.py`, a minute, on the profiles `crates/market` decodes into `ignored/market/lobbies/merged.sqlite`). Pairs of one character's profiles where one system changed and nothing else seen did; the crate's own %CP against the real one:

| System | DPS: changes | Median error, of the step | 75th percentile | Support: changes | Median error | 75th percentile |
| --- | --- | --- | --- | --- | --- | --- |
| Weapon | 88 | 0.01% | 0.0% | 28 | 0.02% | 0.1% |
| Armour | 204 | 0.03% | 0.1% | 66 | 0.06% | 0.1% |
| Vambrace | 628 | 0.02% | 0.0% | 192 | 0.02% | 0.1% |
| Advanced honing | 15 | 0.03% | 0.1% | 6 | 0.05% | 0.4% |
| Skill gem | 110 | 0.01% | 0.0% | 46 | 0.01% | 0.0% |
| Ark grid | 519 | 0.01% | 0.1% | 177 | 0.02% | 0.1% |

- **Both roles are exact**, with nothing fitted: CP worked out from the stats and gear alone is the game's within 0.001% for 99.1% of 85,142 profiles (99.8% of DPS, with the pet step that fits; 99.2% of supports). What is left: 295 profiles with a role (half of those characters match at another time, so probably a CP read just before or after a gear change) and 469 that fit neither formula (CP of other gear).
- **Limitation: a DPS's total CP is a lower bound.** The pet's additional damage (type 28: 0 / 31 / 54 / 77 bp, so up to 0.77%) is not in the profile, so it is taken as 0, as in the low end of lostark.bible's range. 80% of profiles have all 77, 11% none. It multiplies like every other factor, so it does not change what an upgrade gives in %CP. To be filled in once our own in-game data or another source has it; with the CP known, `score.pet` is the step that fits. Supports have no such factor.
- **Limitation: buffs that can't be told.** About 80 supports shown mid-fight are 10,000 HP off either way (a +10,000 HP that CP counts looks like a feast). Esther weapons are not in the gear tables, so their wearers' weapon power feasts stay on (0.3% too high).
- **Against lostark.bible** (`cp_model/bible.py`, 10 loadouts on 6 saved pages): every factor is the same, and all 7 raid loadouts come out at the game's CP within 0.0002%. **Its totals leave out the vambrace's flat attack** (too low by 1.1% at +10, 1.9% at +15, 3% at +20, 4.4% at +25) **and leave buffs on** (too high, about 1% for an HP feast). The two can cancel, so a right total there proves nothing. Chaos dungeon loadouts can't be compared: their CP was read in other gear.
- **Several systems at once are scored exactly:** `CpModel::total` takes the levels and what everything else gave (`Side`), so a support's two parts, the attack percentage skill gems and the vambrace share, and the weapon power the core "Weapon" and honing share all count together. On real characters that changed several things at once (`check.py`, second table), its median error is 0.0001-0.0002 %CP in every row. Adding up what each gives alone is off by a median of 0.02 %CP for DPS and 0.45 for supports once the gain is over 5%.
- **Policies still add up,** to solve each system on its own; the hard-budget one works each system's worth out again after every step (`../combat_power_hard_budget/README.md`, "Steps"). At a fixed G the worths stay those of the start, and only the score is exact. The layout of the ark grid is also picked by the weapon power at the start. Formulas and bounds: `../../theory/`.
- **Which formula a support gets** was not tested: the game seems to show the higher of the two.

## Part 2

How CP is counted in the Korean game since 2026-12-23, due in the West on 2027-01-20. Not in the crate yet: `cp.rs` is Part 1. The systems themselves: `AI notes/Part 2 update.md`; every number: `part2/tables.json`.

- **Base attack** = (√(main stat × weapon power / 6) + flat) × (1 + amplification / 14,000) × (1 + attack %). Within about 0.05% on real characters.
  - Main stat = (gear + lines) × (1 + avatar %), weapon power = gear × (1 + its %), flat from polishing and infusion lines, attack % from gems, infusion phases and companions.
  - Amplification comes from honing alone: 10,710 with all 8 slots at 25, so +76.5%.
  - A piece's stat is its value at 1675 × 1.02834 per 5 item levels, whatever its grade.
- **DPS:** CP = 771 × base attack / 10⁶ × Π(1 + factor) + orb. The old product with new factors. 771 is for level 70 with a full card set; it takes in the level factor and everything constant.

| Factor | bp | Before |
| --- | --- | --- |
| Crit, spec, swift, prowess (new) | 3 a point | 3, the first three |
| Main DPS engraving, relic step 0 / 4 | 1400 / 1700 (Grudge 1800 / 2100) | |
| Engraving slot, level 7 | 517-525 (Grudge 525-545), linear in the level | |
| Skill gem level 6 / 7 / 8 / 9 / 10 / 11 / 12, either slot | 305 / 349 / 391 / 434 / 478 / 485-511 / 544 | 64 a level + 64 |
| Grid nodes at 120: attack / additional / boss | 600-630 / 935 / 1250 | 400 / 700 / 1000 |
| Grid cores | the same; the Chaos Sun core "Flashy Attack" may be up 20 at 17 points | |
| Infusion, per 1%: skill damage / skill power | 100 / 123-129 | |
| Cards | 500, or 300 for a lower rank | |

- **The Paradise orb adds flat CP:** about 10 + 3.3 to 4.35 per million of its power, by orb. It is outside the product, so %CP of the rest shrinks by its share.
- **No CP from** mana, HP, defence and stagger lines. **Unknown:** the special polishing lines (극대화 and the like) and Esther weapons, one character each.
- **Supports are provisional** (41 characters, about 29 numbers): the HP part seems gone, leaving 1,200 × base attack / 10⁶ × Π. Gems 48 bp a level, nodes at 120 about 980 brand / 1,440 ally damage / 1,370 ally attack, engravings undetermined.

**How good it is** (`part2/fit.py`, 274 DPS read off public pages on the first day):

- Median error 0.11%, 75% of characters within 0.36%, 90% within 1.7%. Holding out whole rosters: 0.22%, 1.2% and 2.2%.
- **About a fifth are off by 0.45% or more, unexplained.** The three worst (12-20%) are Destroyers, probably with cores of the other build.
- The printed errors are too small: ranges above are what leaving three characters in or out does. The engraving level can't be told from the 771 (± 90 bp on both).
- In game, one infusion shows +0.388% where this gives about 0.18%.
- **Replace all of it with `EFTable_BattlePoint`** once a Part 2 client is at hand ("After a patch").

**What survives here:** astrogem cutting, fusion and packing as they are, with new node weights; the framing and the three problems. Honing levels move amplification instead of item level, so their gains and costs are all new.

## After a patch

How to bring the CP model up to date, and find what a patch changed in how CP is counted. Each script takes a minute or two.

1. **New tables.** `python scanner_setup/game_files/extract.py`, keep a snapshot (`AI notes/Screen scanner/Game files.md`), then `python scripts/game_files/combat_power.py` and read the diff of `game_data.json`: new factors, cores, feasts and foods come by themselves. A `BattlePoint.Type` not listed at the top of that script is a new kind of factor, and needs a line there and in `characters.factors`.
2. **New profiles.** CP only means something in profiles from after the patch, so let the lobby monitor collect some and merge them (`pnpm lobby-stats`, or its `lobby_merge` step; `crates/market/notes/Remote.md`, "Decoding"), then run `python characters.py`. Keep to those after the patch day when reading the results.
3. **See what still fits.** `python leftovers.py` gives the share that is exact, by role. Near 99% means nothing changed. `python check.py` then tests upgrades, and `python bible.py <page.html>` a few saved character pages.
4. **If much is off, read the groups `leftovers.py` prints.** A missing rule is off by the same amount on many characters; chance and stale CP are not. What each kind of group means:
   - **Weapon power nothing adds up to:** a new feast, bracelet effect or gear table. The value is the exact amount before percentages. Look it up as `PassiveOptionValue` of stat 151 in `SkillBuff`, or `OptionValue` in `Ability`.
   - **DPS, one ratio:** a missing or extra factor. Try each pet step (÷ 1.0031, 1.0054, 1.0077) until it is a round number of basis points, then look for that number in `BattlePoint.ValueC`. "In common" names the gear behind it (Esther weapons were found this way).
   - **One ratio but nothing in common:** something we don't read. Compare a character's profile that is off with one that fits; if it is off for days and through gear changes, it is a lasting property (the stone was found this way).
   - **Supports, flat HP:** a food or feast taken wrongly. Divide by the class's HP per vitality (about 2) to see if it is vitality.
   - **Everyone a little off, growing with item level:** the base attack or HP formula, or the gear tables. Work back from in-game tooltips: Atk. Power gives base attack exactly.
5. **Look for a condition in the tables before fitting one.** Most odd cases had a column that says it (`IncludeEffectNodeId`, `UniqueGroup`). A new rule is right if it fixes its group and breaks no profile that matched.
6. **Read again what is not in the tables:** the limits under "Buffs", HP per vigor (`VIGOR`), what advanced honing adds, `ESTHER_STAGES`, `UPPER` in `bible.py` and the 40 free evolution points. A raise in roster-wide vitality or HP shows as supports off by a food's amount.
7. `python scenarios.py prices`, then `python scenarios.py`, for new scenario sets.

Stats by number, in profiles and `SkillBuff`: 3 / 4 / 5 main stats, 6 vitality, 7 / 8 / 9 their percentages, 11 all main stats, 27 HP, 29 HP %, 41 healing, 114 flat attack, 137 vigor, 150 attack %, 151 weapon power, 152 weapon power %.

## Files

| Path | What |
| --- | --- |
| `game_data.json` | Client tables a CP model needs (`scripts/game_files/combat_power.py`) |
| `cp_model/` | The CP model on real characters: `characters.py` (profiles, buffs taken off, CP factors, the crate's model, grid and gems of a character), `check.py` (against real changes, through `research/experiments/combat_power_crate/examples/cp_check.rs`), `leftovers.py` (what the formula can't explain, grouped), `scenarios.py` (the current scenario sets), `bible.py` (the formula against saved lostark.bible pages), `results/` (gitignored: holds player names) |
| `part2/` | Part 2: `tables.json` (every number, with its source), `characters.json` (381 Korean characters of 2026-12-23, no names), `profiles.py` (makes it from saved pages), `fit.py` (the DPS CP fit, 10 s; `--cv`, `--off`). The support fit is only in `ignored/part2_kr/scripts/sup2.py` |
| `honing_poc/` | Honing-only proof of concept: `src/main.rs` (its own cargo workspace on `hf-core`), `poc.py`, `results/` (gitignored) |
| `research/experiments/combat_power_crate/` (`hf-combat-power`) | The policy scorer: `src/lib.rs` (state, steps, exact and paired sampled scoring), `src/policy.rs` (ordered plan, re-plan, search), `src/cp.rs`, `src/astrogems/` (the live astrogem code: gems and cores in `mod.rs`, the incremental packer in `packer.rs`, the cutting DP and `Cutter` in `cut.rs`); `src/lookahead.rs` (end tables that know the later gems, `NextGem`, the exact two-gem joint); `src/fixed.rs` (fast honing-only world: juice and tap caps, plan values); `src/target.rs` (the cheapest set to a CP target with owned stock, replanning, looking ahead, `../combat_power_target/README.md`; gems in the same order in `src/target/joint.rs`); `examples/ahead.rs` and `examples/pilot.rs` on `policy_tuning/` scenarios; `examples/anchors.rs` (the live packer and DP against the exact two-gem anchors, 3 min for `40`); `examples/replan.rs` and `examples/gems.rs`, whose inputs `poc.py replan-input` and `gems-input` write |
| `policy_tuning/` | Scenarios for tuning honing policies on their results: `gen.py`, `summary.py` (pools runs), `results/` (gitignored); run by `research/experiments/combat_power_crate/examples/pilot.rs` on `src/fixed.rs` |
| `gem_tuning/accounts.py` | Honing, gems, prices and borrowed bound stock of the characters behind `gen.py`'s grids, for the default G (`research/experiments/combat_power_crate/src/floor.rs`, `examples/floor.rs`) |
| `paths/` | Paths of a few whole 1770 characters, and the page that shows them: `gen.py` (input), `research/experiments/combat_power_crate/examples/paths.rs`, `page.py` (data), `page/index.html`, `results/` (gitignored) |
| `gem_tuning/` | Gem cutting rules on real DPS grids: `gen.py` (scenarios), `queue.sh` (the 9-hour run of `research/experiments/combat_power_crate/examples/gem_tuning.rs`), `summary.py`, `results/` (gitignored) |
| `frozen_dp/` | Exact adaptive DPs against frozen plans, for mean CP within a budget and for least mean gold: `src/main.rs`, `src/bin/owned.rs`, `prep.py`, `results/` (gitignored) |
| `gem_pack/` | Frozen experiments, kept for reference and not maintained (their own older copies of the packer and DP; fixes go to `research/experiments/combat_power_crate/src/astrogems/`). Ark grid packers compared in CP: Airplaner's branch and bound, a loseii-style greedy, brute force; the exact one-gem cutting DP (`src/cut.rs`) the two-gem joint (`src/cut/two.rs`, `two_summary.py`) and lookahead candidates plus a paired simulator (`src/cut/two/look.rs`, `look_summary.py`; making it cheap in `src/cut/two/look/fast.rs`, `fast_summary.py`); an exact incremental packer (`src/pack.rs`); `results/` (gitignored) |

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
  - The parts of the totals that honing does not give (main stat 219k, weapon power 50k) come from Paroxysmal's page and include its +25 vambrace. The current model has the vambrace apart and Kenicards' own totals (The default G).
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
- **Today's tables.** Today's honing tables and CP route stand in for Part 2, where honing moves to slots (Part 2 above).

## Policy scorer

`research/experiments/combat_power_crate/`. Scores a policy (any rule picking the next step, with its instructions, from the state) by the objective: E[%CP] − E[gold] / G.

- **State:** honing levels, pieces bailed out of, accessories bought, every material used so far by row (gold included), the gems still uncut and every gem on hand by side. Special leaps are left out: the next patch removes them.
- **Steps:** `Hone` carries its upgrade with its juice by tap baked into its cost supports, and a tap cap (`FINISH`: none); reaching the cap drops the piece for good (`Outcome::Bail`); `Accessory` is a deterministic upgrade bought with gold; `Cut(gem, rule)` cuts an uncut gem with the exact one-gem DP, gold at 1/G, against an end table: `CutRule::One` (the default, `lookahead.rs`) counts what the gems still to come add, each cut one fixed way worked out at the world's start (`World::ways`, 12 samples); `Myopic` is the grid as it is when the cut starts; `Table(i)` is `World::tables[i]`, any function of the grid and the gems still uncut. One cut is one step: the DP decides draw by draw inside it, and a gem can't be paused (the game allows it). `Uncut::free` gems (roster-bound: silver, ignored) cost no gold.
- **Scoring is whole-play only.** A play ends with %CP from the final state (honing route + accessories + 100·Δln of the grid factor, exact packer) and the gold value of everything used, through the starting bands, so every step draws on what the earlier ones left. No step is ever costed alone.
  - `exact`: every outcome enumerated (honing and accessories; cuts are only sampled).
  - `sampled`: plays split across threads. Luck is keyed by the step's identity (an upgrade's piece and level; a gem, then its turn and draw), so policies that order steps differently still see the same luck for the same upgrade or gem.
  - **Expectation-replaced score:** the grid's gain telescopes into one term a cut, each against the grid it started from; each cut's realized gain − gold / G is swapped for its DP's exact expectation there. Unbiased, and the gems' own luck drops out (a single gem's replaced score is its DP value with no noise). Exact only because gold is valued linearly (all tradable). The gain is valued by the rule's own table, or for every rule by `World::gem_control`'s: set it to a lookahead table when comparing rules, which also takes out the luck that reaches later gems.
  - **Honing replaced too** (`replaced(g, true)`): each upgrade's change to the score so far swapped for its mean over the ways the step can end, from the state it started at (stock and gold drawn as realized). With `World::control` set to a `Fixed`, its value of the state is used instead of the score so far: a third of the noise on two upgrades, far less on more. Unbiased for any policy; a plan's last upgrade then adds no noise at all. Microseconds a step.
- **Policies** (`policy.rs`):
  - `Ordered`: steps in order with their instructions; never looks at luck.
  - `Replan`: honing and accessories only; at every report values every whole plan from the state as it is (the goal list must hold supersets of what is done), each solved by the site's optimizer from the remaining stock, and takes the first step of the best. Honing goes piece by piece in a given order, then accessories.
  - `Search`: at every report, every whole plan (a honing goal with juice solved jointly from the state's stock, any open accessories and gems) in every order the pieces' levels allow, each valued by inner plays from the state (replaced score, honing included unless `hone_mean` is off; luck shared across plans); takes the first step of the best. Ties (steps that don't interact; values equal to 1e-9) go to cuts first, which matters for cost: honing first means valuing every gem order again from each tap outcome. Exhaustive: only small cases.
  - Both re-planners cache decisions by state, finish every upgrade they start, and plan nothing more on a piece bailed out of.
  - **`Ahead`: the one to beat.** Accessories worth their gold, then gems in order (`CutRule::One`), then honing by any `fixed.rs` player; `Player::Juiced(true)` is juice taps (Tuning a policy on its results). One optimizer solve in all, about 10 ms a decision. Gold is linear, so honing interacts with nothing else.
- **Parallelism** (rayon): `sampled` advances all plays in step and has the policy `prepare` the distinct states reached before each step, so no state or gem solve is computed twice; `Search` hands out blocks of 16 inner plays. A new policy that is costly per state should implement `prepare`.
- **Reports come between upgrades and between cuts only.** An upgrade's juice by tap and cap are fixed when it starts, which loses nothing (all it can tell is that it failed again).
- **Cost:** one honing whole-plan solve is about 0.15 s for one to four upgrades. A cut's DP is 0.25 s (rare) or 0.03 s (uncommon) plus its grid table; solved cuts are shared by plays at the same grid (`World::max_cutters` kept, 32 by default, about 20 MB each) and keep the plays already made of them by seed. With two gems on one side the second gem needs a solve per outcome of the first, which dominates the search.

### The bail-out check (`examples/ahead.rs`, `policy_tuning/results/ahead_pairs.txt`)

`target/release/examples/ahead.exe "research/experiments/combat power/policy_tuning/results/pairs.json" 2000` (20 s): `Ahead` with every outcome enumerated by `exact`, on the 60 two-upgrade scenarios.

- **Optimum (juice free, pieces resumable) − `Ahead`: 0.00011 ± 0.00004 %CP** over the 37 solvable, 0.0013 at worst; `Ahead` is 0.0136 over the best fixed plan.
- **Sampled plays agree with the enumeration.** Mean standard error at 2000 plays: realized 0.0028, replaced 0.00024, replaced with `control` 0.00008.
- **On the re-plan test's stock** (1000 plays), `Ahead` gains 0.280 ± 0.007 over the best fixed plan at G 700k, where exact re-planning without bail-outs gains 0.129 ± 0.005, and 0.142 ± 0.003 against 0.072 ± 0.004 at G 1M. `examples/replan.rs` now reports it last.

### The gems test (`examples/gems.rs`, `results/gems_run.txt`)

`python poc.py gems-input weapon=1 plays=200 inner=100 g=5e5 acc=acc:50000:0.12 gems=A:1:0:0:0:1,B:2:0:0:0:1 "Serca Red=110000" "Serca Blue=800000" "Lava's Breath=5000" "Glacier's Breath=5000" "Serca Leaps=10000" "Shards=1e7" "Serca Fusion=10000" "Silver=1e8"`, then `target/release/examples/gems.exe "research/experiments/combat power/honing_poc/results/gems_input.json"` (5.5 min on 16 threads).

- **Setting:** Kenicards' NAE prices, Serca +19, no special leaps. Synthetic bound stock, leftovers worthless: 110k red (W20's mean is 72k), everything else plentiful. W20 as the only honing goal; an accessory (50k for 0.12%); all-ancient cores, synthetic mid account (best 24 of 40 a side); uncut A (rare) and B (uncommon), same type and side. G = 500k.
- **Checks:** each gem cut alone, sampled, matches its DP value (A 0.673 ± 0.103 against 0.647; B 0.258 ± 0.066 against 0.199); replaced it is the DP value exactly.
- **Search:** 65 whole plans from the start (96 s at 100 inner plays): everything, in any order with A before B, ties at 1.301 ± 0.089 (honing and the accessory don't interact with gems, and luck is keyed by identity). The re-planned search scores 1.386 ± 0.060 over 200 plays against 1.349 for the best fixed plan (gain 0.038 ± 0.025, not significant). It took B before A after re-planning from the state after the accessory, though A first ranked best from the start: with 100 inner plays the gem order is still decided near noise.
- **Before the replaced score**, at G = 200k, 100 inner plays gave plan values ± 0.17 against order differences of about 0.03, and re-planning scored 0.055 ± 0.028 below the fixed plan: decisions made on noise.

### The gems test at more inner plays (Avon, `avon-run/gems-inner*`, gitignored)

The same input with 1000 plays, one Avon node (48 cores) per inner count, seed 1 throughout.

| Inner plays | Search − best fixed | Search plays | Wall time |
| --- | --- | --- | --- |
| 100 | −0.0059 ± 0.0102 | acc B A W20 | 4 min |
| 400 | 0 exactly | acc A B W20, as the fixed plan | 14 min |
| 1600 | 0 exactly | acc A B W20, as the fixed plan | 56 min |

- **The search converges to the fixed plan by 400 inner plays.** The earlier +0.038 was noise.
- **This test can't show a re-planning gain:** no decision in it depends on luck. Cutting B is worth ≥ 0 (the DP stops for free), W20 is worth about +0.43 whatever the gems did (gold is linear), and the A/B order is set before any luck is seen. A test of re-planning needs a decision luck can flip (owned stock across upgrades, or a gem worth leaving raw after another's result).
- **Honing noise doesn't block it:** every plan containing W20 sees the same W20 draw, so honing luck cancels between them (all orders tie exactly); the gem-order noise came from B's value depending on A's result through the grid.
- **Speed:** a node runs the 200-play test in 2:55 against 5.5 min on 16 threads here. Step 2 (all plans from the start) scales linearly with inner plays (0.47 s per inner play on a node); step 3 by about 1.6 s per inner play at 1000 plays.
- **Builds:** portable (no `target-cpu`); a Cascade Lake build's FMA changes float rounding, which flips near-tied DP decisions, so its sampled plays differ from local ones.

### The re-plan test (`examples/replan.rs`, `results/replan_run.txt`)

`python poc.py replan-input plays=10000 gloves=0 weapon=3 gs=5e5,7e5,1e6 acc_pct=0.12 inners=25,100,400,1600 "Serca Fusion=10000" "Serca Red=110000" "Serca Blue=800000" "Lava's Breath=5000" "Glacier's Breath=5000" "Serca Leaps=10000" "Shards=1e7" "Silver=1e8"`, then `target/release/examples/replan.exe "research/experiments/combat power/honing_poc/results/replan_input.json"` (13 min on 16 threads).

- **Setting:** Kenicards' NAE prices, Serca +19, no special leaps. Synthetic bound stock, leftovers worthless: owned red 110k (W20's mean is 72k, W21's 77k) is the only kink, everything else plentiful. With every material at market price, luck on one upgrade couldn't change the next one's value. Goals up to W22, the 100k / 0.12% accessory. W21 is worth it only while owned red is left, so W20's luck decides it: `Replan` goes on to W21 after 28% of W20's outcomes at G = 500k and 50% at 700k; at 1M it always does W21 and the later choices depend on luck. W22 is never chosen.
- **Policies, on the same luck:** `Replan` (plans valued exactly by the optimizer) as the reference; `Search` at 25-1600 inner plays, with and without honing replaced; the best fixed plan. Scores are replaced (honing included) for every policy; realized scores agree within noise.

| Gain over the best fixed plan | G 500k | G 700k | G 1M |
| --- | --- | --- | --- |
| `Replan` (exact) | 0.0376 ± 0.0007 | 0.1412 ± 0.0017 | 0.0717 ± 0.0011 |
| `Search` 25 | 0.0134 (81%) | 0.1180 (84%) | 0.0587 (90%) |
| `Search` 100 | 0.0296 (94%) | 0.1294 (88%) | 0.0660 (93%) |
| `Search` 400 | 0.0375 (97%) | 0.1402 (95%) | 0.0708 (97%) |
| `Search` 1600 | 0.0376 (100%) | 0.1402 (95%) | 0.0716 (98%) |
| `Search` 25-1600, honing mean | 0.0376 (100%) | 0.1412 (100%) | 0.0717 (100%) |

(In brackets: plays taking the same steps as `Replan`, in any order.)

- **Re-planning pays with all gold tradable:** owned stock alone is enough of a kink (up to 25% over the best fixed plan here).
- **With honing replaced, `Search` matches `Replan` exactly from 25 inner plays.** Without it, it loses a third of the gain at 25 and 10% at 100, and needs 400 to come within 0.001; it still disagrees on 2-5% of plays at 1600, on near-ties worth nothing.
- **Why it is exact here:** every close decision in this test has one upgrade left after it (W21 after W20, W22 after W21), and a plan's last upgrade, replaced, has no noise. Decisions with several upgrades still ahead keep the inner ones' noise, through the stock they leave; this test doesn't stress that.
- **Cost:** 15-45 s per `Search` run of 10k plays; `Replan`'s optimizer solves (0.15 s per state and goal) dominate the 13 min.

### Re-planning further ahead, and with gems (Avon, `avon-run/replan-ahead`, `avon-run/replan-gems`, gitignored)

`examples/replan.rs` on one node each, the re-plan test's stock and accessory, seed 1. Inputs from `poc.py replan-input`:

- **Ahead** (10 min): `plays=3000 gloves=2 weapon=2 gs=7e5,1e6 inners=25,100,400,1600 "Serca Leaps=1500"`. Scarce leaps are shared by gloves and weapon, and W21 is still decided by W20's luck, now with G20 and G21 possibly ahead too. The gloves are always done.
- **Gems** (15 min): `plays=1000 gloves=0 weapon=2 gs=7e5 inners=25,100,400 gems=A:1:0:0:0:1,B:2:0:0:0:1 max_cutters=3000`. The reference cuts A then B, then re-plans honing exactly (gems and honing don't interact with gold linear).

| Gain over the best fixed plan (same steps as the reference) | Ahead, G 700k | Ahead, G 1M | Gems, G 700k |
| --- | --- | --- | --- |
| Exact re-plan | 0.123 ± 0.003 | 0.082 ± 0.002 | 0.129 ± 0.005 |
| `Search` 25, honing mean | 0.123 (100%) | 0.082 (99.9%) | 0.129 (100%) |
| `Search` 25 | 0.109 (89%) | 0.071 (93%) | 0.113 (88%) |
| `Search` 100 | 0.118 (94%) | 0.079 (97%) | 0.125 (93%) |
| `Search` 400 | 0.121 (97%) | 0.081 (99%) | 0.137 ± 0.012 (97%) |
| `Search` 1600 | 0.122 (99%) | 0.081 (99%) | |

- **25 inner plays with the honing mean are enough** in all three cases; more change nothing beyond noise. Without it 1600 still disagrees on 1% of plays.
- **Same steps, slightly different scores:** the step sets ignore order, and the replaced score's noise depends on order. In Ahead at 700k the realized scores are equal. In Gems at 400 inner plays `Search` takes another order (wider error, honing mean or not: 0.138 ± 0.012); which gem order is better is not resolved here.
- **Not tested:** a case where luck in one kind of step changes the other (nothing couples gems and honing), or more than four upgrades.
- **Node use:** 85% (Ahead) and 95% (Gems) of 48 cores on average, sampled every 10 s in `cpu.txt`. Before the parallel rework the gems jobs averaged 66% (200 plays) and 80% (1000 plays), part of it duplicated work.

## Tuning a policy on its results

The idea (user, 2026-12-11): judge and improve a policy by experiment, as Stockfish does, not by its distance from the optimum. The policy may see G and use other weights, or another model, by G. On honing: `python policy_tuning/gen.py`, then `target/release/examples/pilot.exe "research/experiments/combat power/policy_tuning/results/<set>.json" <plays> <scenarios also run with juice re-solved by Replan> <random weights tried> <juice sets>`, then `policy_tuning/summary.py` on its output. `tune.json 1000 0 0 3` takes 5 min (`results/juice_tune.txt`), `held.json 1000` 1.5 min, `pairs.json 300` 20 s. `large.json 100` needs more memory than this PC has free at once: run it 5 scenarios at a time (4 min).

- **Scenarios:** real Serca states (analytics, `real3`, 2026-11-09 pull), 2-3 pieces and 3-6 upgrades kept, stock cut to those upgrades' share of demand, prices and stock jittered, G log-uniform 200k-1M. 150 tuning ones from the "dev" rosters (12), 100 held out from the "test" rosters (19). `large`: 40 from the tuning rosters with 7-9 upgrades. `pairs`: 60 from them with 2 upgrades, small enough to solve exactly with juice free.
- **`src/fixed.rs`:** honing only. Whole plans keep juice solved beforehand, so a plan's expected gold is one function per material of what was used so far, tabulated once; every plan from a state is valued in microseconds, to 1e-5 %CP of full enumeration. Plans can share one juice solve over everything in reach, or also have each goal's own (a solve per goal).
- **Control variate:** the best fixed plan's value V(s) is known at every state, so each step's realized change of V is swapped for its mean. Unbiased for any policy; noise per play falls from 0.37 to 0.007 %CP. This replaces the honing mean wherever V is cheap.
- **An instruction is a juice list and a tap cap.** All that is learnt inside an upgrade is that it failed again, so its best juice by tap and its cap ("at most N taps") are both known when it starts; no report is needed inside it. A piece bailed out of is left for good.
- **The juice pass (`Fixed::juiced`) chooses both exactly** for the state, in one pass back over (taps, breaths, books): the artisan and what was used depend on nothing else. 2,000-12,000 nodes an upgrade (+12 to +25), each ended one of two ways and valued by the best whole plan from there. `Fixed::capped` chooses only the cap, on a given juice list.
- **Policies.** V is the best fixed plan's value.
  - Finishing every upgrade: A, the first step of the best fixed plan (as `Replan` and `Search`); B, the step with the best mean of V over its outcomes.
  - With bail-outs: A taps, A asked again after every tap; B taps, B with the best cap; D taps, the same two steps ahead.
  - Goal juice: B taps where V and the steps may also use each goal's own juice solve. **Juice taps: B with the juice pass.** "No caps": the same finishing every upgrade.
  - C: V plus weighted corrections (soft maximum over plans, curvature of the costs still ahead, stock left unused), every weight moving with ln G.
- **Optimum** (`Fixed::optimum`): every state solved, any piece at any tap, pieces resumable, juice fixed or free. Within 1e8 states: 68 of the 150 tuning scenarios with juice fixed, 37 of the 60 pairs with it free.

| Mean %CP over the best fixed plan (juice solved once) | Tuning, 3-6 upgrades (150) | Held out (100) | 7-9 upgrades (40) |
| --- | --- | --- | --- |
| Value of the best fixed plan | 0.48 | 0.32 | 0.60 |
| A | 0.0077 ± 0.0019 | 0.0069 ± 0.0024 | 0.0103 ± 0.0030 |
| B | 0.0078 ± 0.0019 | 0.0071 ± 0.0024 | 0.0106 ± 0.0030 |
| A taps | 0.0086 ± 0.0020 | 0.0077 ± 0.0025 | 0.0122 ± 0.0034 |
| B taps | 0.0252 ± 0.0048 | 0.0159 ± 0.0048 | 0.0303 ± 0.0084 |
| D taps | 0.0252 ± 0.0048 | 0.0160 ± 0.0048 | 0.0307 ± 0.0085 |
| Goal juice, no caps | 0.0241 ± 0.0044 | 0.0161 ± 0.0032 | 0.0444 ± 0.0160 |
| Goal juice | 0.0417 ± 0.0066 | 0.0268 ± 0.0055 | 0.0640 ± 0.0195 |
| Juice pass, no caps | 0.0264 ± 0.0047 | 0.0177 ± 0.0033 | 0.0470 ± 0.0169 |
| **Juice taps** | **0.0485 ± 0.0080** | **0.0308 ± 0.0066** | **0.0745 ± 0.0246** |

- **Bail-outs triple what re-planning gains, and only looking ahead finds them.** B taps − A is 0.0175 ± 0.0039 (up to 0.29 in one scenario). Being allowed to bail out without planning for it (A taps) adds 0.0009. The value is in starting upgrades not worth finishing, because the first taps are cheap on owned stock: a plan that must finish never starts them.
- **Without bail-outs, looking ahead adds nothing** (B − A 0.0001).
- **It matters more at low G:** B taps − A is 0.035 at G 200-342k, 0.013 at 342-585k, 0.005 at 585k-1M. Gains are concentrated: 58 of 150 scenarios gain over 0.001, and 10 of the 51 with nothing worth doing get something.
- **B taps is at the optimum where it is known:** optimum − B taps is 0.0002 ± 0.0001 over the 68 (worst 0.007), and a second step adds nothing (0.0003 in large cases). Pausing a piece to come back to it is worth no more than that.
- **Weights have nothing to add to B taps:** none of 400 random ones (200 on large) beat it.
- **Choosing juice with lookahead about doubles the gain again.** Juice taps − B taps is 0.0233 ± 0.0048 on the tuning set and 0.0149 ± 0.0031 held out (the policy picked beforehand; run again once, unchanged, to correct a gold price of 0 in 5 scenarios), and worse by over 0.001 in none of the 290 scenarios. It needs no extra solves.
  - **Most of it is juice fitting the goal.** One solve over everything in reach spreads owned breaths over upgrades that will not be done. Goal juice alone gets 0.0109 ± 0.0027 of the 0.0149 held out. `Replan` already solves each goal alone, so this part is the weakness of one shared solve, not new over `Replan`.
  - **Choosing it exactly, with the cap, adds 0.0041 ± 0.0014** held out (0.0067 ± 0.0016 tuning) over goal juice with caps; without caps the pass adds only 0.0016 ± 0.0004.
  - **Caps stay worth as much with good juice:** 0.0131 ± 0.0054 held out (0.0221 ± 0.0049 tuning). This is the fair figure for what `Replan` and `Search` miss.
  - **Concentrated, and larger at low G:** held out, 0.032 at G 200-342k and about 0.009 above; five scenarios hold 43% of it. The median gain is 0.0005.
  - **What changes:** typically breath on every tap of a capped weapon attempt instead of breath and book on fewer, or owned breaths put on one upgrade instead of shared out.
- **Juice taps is at the optimum where it is known:** 0.00011 ± 0.00004 below it over 37 pairs, every outcome enumerated (the bail-out check); B taps is 0.0051 ± 0.0019 below. Only two upgrades could be checked.
- **Better juice for the plans behind V adds next to nothing** to juice taps: each goal's own 0.0001 ± 0.0002, sets solved with half or all of the stock gone 0.0002 more. One solve is enough.
- **Not covered:** gems, artisan kept on abandoned pieces (worth 0 here, kept in the game), more than 9 upgrades. In the framework juice taps is `Ahead`.

## The default G

`research/experiments/combat_power_crate/src/floor.rs`: each system makes offers (a step, its mean gold, its %CP), and the default G is the cheapest offer's gold per 1% CP; `ladder` sorts them, so the next ones say where a higher G starts to pay. `python gem_tuning/accounts.py prices`, `accounts.py`, then `target/release/examples/floor.exe <set>_accounts.json <set>_floor.json` (about a minute) and `accounts.py report`.

- **Honing:** each piece's next level, the vambrace's next level and next two milestones (5, 10, 15, 20, 25, every level up to it as one step), or next ten advanced levels (Aegir), solved alone from the whole stock. Bound and roster-bound materials cost nothing, the rest is bought at market price; gold is at face value. One step is enough: larger plans share the stock, so they cost at least as much per 1% CP (the cheapest of 75 plans was a single step on all 14 Serca accounts tried).
- **Gems:** the CP table gives each gem its own factor (type 22: +3.84% at level 5, +0.64% a level, +7.04% at 10), and the base attack bonus (0.3 / 0.45 / 0.6 / 0.8 / 1.0 / 1.2% at 5-10) adds to the other base attack. One level is about 0.73-0.78 %CP. Priced as the cheaper of buying a higher level (selling the old gem at 5% tax unless bound) and fusing three of its level, which costs no gold but the gems: two more, or three for a bound gem, as bound and tradable gems don't fuse (user). Today in NAE, gold per 1% CP from a tradable gem of level 6 / 7 / 8 / 9: 83k / 232k / 693k / 1.83M; from a bound level 7: 344k.
- **Accounts:** the characters behind the gem cutting grids, with the honing and gems of their profiles (`accounts.py`, gitignored results). Profiles don't show owned materials: each gets the bound and roster-bound stock of a real saved state of the same tier, of any character within 5 honing levels (the user expects a wide spread).

| Quartiles, thousands (333 characters) | 1700 | 1740 | 1760 | 1780 |
| --- | --- | --- | --- | --- |
| **Default G** | 42 / 119 / 168 | 57 / 115 / 283 | 122 / 232 / 358 | 693 / 1,009 / 2,621 |
| Set by a gem | 29% | 12% | 24% | 26% |
| Cheapest gem | 254 / 341 / 342 | 341 / 342 / 688 | 342 / 690 / 693 | 693 / 1,831 / 1,836 |
| Cheapest honing | 42 / 121 / 206 | 57 / 115 / 296 | 132 / 257 / 563 | 755 / 1,141 / 2,970 |
| Cheapest honing, no stock | 231 / 298 / 359 | 312 / 391 / 574 | 568 / 710 / 1,184 | 2,775 / 3,125 / 3,212 |

- **The stock owned matters most:** without it honing costs 2-5 times as much per 1% CP, and it is the part that is guessed here.
- **A maxed account** (+25 and level 10 gems everywhere: 10 of the 333) gets the price of the last armour level with nothing owned (user): 8.3M.
- **CP from stats:** base attack = (√(main stat · weapon power / 6) + the vambrace's flat attack) · (1 + attack %). The vambrace gives main stat, weapon power, flat attack and 1% attack each at +10, +15 and +20 (`gear.vambrace` in `game_data.json`, plus 10,500 main stat and 3,500 weapon power at +0). Checked: Paroxysmal's page (+25) needs the flat term, exactly; Kenicards' (+0) fits without it.
- **Approximate:** the main stat (105k) and weapon power (18k) that neither honing nor the vambrace gives are Kenicards' (lostark.bible, 2026-12-09), for every account, without their percentages (Inputs). The vambrace's limit breaks need raid drops, taken as owned. Left out: the Aegir to Serca change, empty gem slots, honing on Esther weapons, tradable materials owned.
- **In the gem cutting runs** (at default Gs worked out without the vambrace, which were higher: median 380k at 1760): the job `floor` of `gem_tuning.rs` plays at 1, 1.5 and 2 times each account's default G, the range to explore above it (user), with 10 and 30 gems; results in experiment 1 below.
- **Cutting gems is cheaper than the default G on weak grids:** with 30 gems at 1 times the default G it costs about 50k gold per 1% CP on average at 1700 and 1740, and 170k at 1760 and 1780 (held-out half). It does not set G: the uncut gems run out, and the DP already spends on each until the next 1% CP costs G.

## Paths of a 1770 character

`paths/`: what `Ahead` and the cheapest skill gem steps do for four whole characters at 8 values of G, 3 least profits and 5 levels of luck, shown on a page (claude.ai/artifact/JzJfFkDhjFtDZE2TnYU7jE, the user's, private). Run `python gen.py`, `paths.exe results/input.json honing results/honing.json 2000 15`, the same with `gems results/gems.jsonl 16 15` (2 h; resumes), then `python page.py` and publish `results/page/`.

- **Characters:** +19 on all six pieces. Kenicards with its own stock (vambrace +0 on 2026-12-09), and a strong, a typical and a weak real grid with the vambrace at +10 and the median saved stock.
- **Uncut gems:** one made-up week, 5 epic, 11 rare, 27 uncommon, the same for all. Skipped gems are worth 0.
- **Least profit** (`World::min_profit`): a gem whose solved value is below it is left raw without a look, for the hassle of cutting (players rarely cut uncommons or rares). It is checked against the value before the first options are seen.

| Gems that get at least one tap, epic / rare / uncommon | 200k | 400k | 600k | 1.2M |
| --- | --- | --- | --- | --- |
| Kenicards, no least profit | 74 / 9 / 1% | 94 / 41 / 5% | 100 / 57 / 11% | 100 / 70 / 29% |
| Typical grid, no least profit | 61 / 2 / 0% | 85 / 22 / 1% | 94 / 34 / 2% | 100 / 58 / 9% |
| Weak grid, no least profit | 95 / 57 / 9% | 100 / 73 / 28% | 100 / 83 / 42% | 100 / 88 / 55% |
| Kenicards, 3k | 60 / 1 / 0% | 80 / 3 / 0% | 100 / 30 / 1% | 100 / 62 / 12% |
| Typical grid, 3k | 39 / 0 / 0% | 59 / 0 / 0% | 80 / 12 / 0% | 100 / 32 / 0% |
| Weak grid, 3k | 80 / 21 / 0% | 100 / 60 / 5% | 100 / 65 / 19% | 100 / 79 / 39% |

- **Paying for the reroll is what keeps uncommons raw:** at 400k with it free, 24% of them got a tap over 32 characters.
- **A least profit of 3k gives what players do** (epics only, or nearly) up to about 400k, except on a weak grid. An epic there is worth 5-20k, a rare under 1k (7k on the weak grid), an uncommon about nothing.
- **A week of gems is small next to the rest:** 0.2-0.3 %CP (0.8 on the weak grid) for 30-130k gold, against 3.5 %CP for 790k from taking the vambrace to +15 (233k per 1%, the cheapest step of the three +10 characters).
- 16 plays a setting: differences of a few hundredths of a %CP between neighbours are noise.

### Where the time goes

One character at one G, one play, one thread (2026-12-13). Honing was timed on the user's PC, astrogems on Avon (cores about a third slower): 24 single plays, 4 characters, G 200k / 400k / 1.2M, least profit 0 and 3k. Logs, the timed copy of the code and `an.py` (the summary) are in `avon-run/paths-timing/` (gitignored).

- **Honing:** 14-20 s to cost every piece to every level (52-62 optimizer solves, once per character, any G), 0.3-2 s to plan at a G, under 0.25 s for all the choices of a play.
- **Astrogems:** 87 s on average (49-130), 43 gems. 81% is repacking the grid for the end tables (`packer::gains` 72%, `Pack::new` 9%), 18% the cutting DP. Setup (`World::ways`) is 14%; then 2.4 / 1.7 / 1.6 s an epic / rare / uncommon, as each gem needs 13 tables (the grid, and with 12 samples of the later gems). Uncommons are half of it.
- **60% goes to gems that never get a tap.** `min_profit` hardly helps: a gem is skipped only once its tables and DP are done.
- **16 plays together cost about 13 times one:** their grids soon differ, so little is shared.

## Prescribed order (removed)

A hard-budget PoC that followed a fixed honing order until the gold ran out (in git history before the policy scorer). Two findings still hold:

- Juice frozen from one optimizer solve over every upgrade in reach is as good as solving each set alone: within 0.3 points of chance.
- A local search that moves one upgrade at a time stalls (81.9% against 87.1% seeded): use block moves or good seeds.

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

### Incremental packer (`research/experiments/combat_power_crate/src/astrogems/packer.rs`)

The commands below are the frozen `gem_pack/` experiments, on its older copy (`gem_pack/src/pack.rs`). Exact, built for adding gems one at a time; `terms()` (every grid table, so the cutting DP and the simulator) runs on it. The supplied grid's packer is built once; timings below start from it. Commands:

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

Live in `research/experiments/combat_power_crate/src/astrogems/cut.rs` (`Cutter`: solve once, then play draw by draw; `myopic_table`). The checks and timings below are the frozen `gem_pack/src/cut.rs`: `gem-pack cut-check` (exactness checks), `gem-pack cut-time [seeds]` (single-threaded timing, 4 min for 2), `gem-pack cut-prof` (one solve, then 20k gems played with the advice).

- **Score per raw gem** = %CP gain (100·Δln of the grid factor, repacking the equipped 24 plus this gem exactly) − gold / G, G = gold per 1% CP. Stopping before the first process = leaving it raw (0).
- **Mechanics** as `ignored/astrogem/cut/cut_dp.py`, plus the cost stack (user, 2026-12-10): n starts at 1, a process costs 900·2^(n−1) gold, 0 at n = 0; +100% adds a stack (no cap), −100% removes one and is not offered at 0. Rerolls free (the paid one included), at most 5 held (changes values by under 0.02%).
- **Exact DP** over (4 levels, both effect slots, turns left, cost stacks, rerolls). After seeing the 4 options: process (mean of the 4 children − cost), reroll (same state, one reroll fewer) or stop. One solve covers a gem type (rarity, willpower cost, side) against one grid and G; every later decision is a lookup.
- **The extra reroll costs 10k gold in the live code** (`cut::REROLL`, `World::reroll`; a stand-in from the user, the crystal price is not known). Free rerolls are 2 / 1 / 0 for epic / rare / uncommon; one more can be bought once they are used. The frozen code below has it for free.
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
  - The anchors' accounts are in `results/anchors/accounts.json`: the live crate's `account()` draws other accounts from the same seeds (`rand` 0.9, not 0.8).
  - The `myopic` and `averaged` columns break ties in favour of processing, which real play does not: `myopic` is up to 0.024 %CP too high at free, 0.003 elsewhere. `Cutter::new` with the joint table as `worth` gives the right value. `joint` is right.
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

Rough plans, not yet settled.

- **Where to start.** A better policy algorithm, scored in `research/experiments/combat_power_crate` against `Ahead`. Where there is room, and where there isn't:
  - **Not in honing's steps on small cases.** One step of lookahead with exact juice and cap is at the optimum on two upgrades; with juice fixed, a second step adds nothing up to 9 upgrades. Larger cases with juice free have no exact reference.
  - **Scale.** `Fixed` tabulates every (levels done, goal) pair: up to 72 goals here (about 170 MB, seconds to build), far from 8 slots over many levels. The need is a cheap value of a state; given one, `Fixed::juiced` gives the instructions. One juice solve behind the values is enough.
  - **Gems.** `Ahead` cuts them in order, each with the later ones in mind (`CutRule::One`, about 3% over myopic; experiment 1 below); honing doesn't interact with them while gold is linear, so gem cutting is its own problem. `Search` still lists myopic cuts: its plans leave gems out, which `One` does not expect.
  - **How to compare:** `sampled` on the same seed, `replaced(g, true)`, `World::control` set. Add the accounts' real states from newer analytics data when it arrives; all of today's has been used.

### Experiments still to run

**0. Lookahead with the paid reroll.** The gains of experiment 1 were all measured with the extra reroll free and not run again since it costs 10k.

**1. Gem cutting with lookahead.** Bailing out inside a gem is already exact (the DP can stop at every draw); what is missing is cutting a gem with the later ones in mind. The end table is the finished gem's value with them: for one fixed way of cutting the later gems, the mean over their sampled finishes of the grid table with those finishes in it, less their gold; then the best over a library of such ways, less the same for a raw gem.
- **Prototype, two gems** (mid accounts, two of the 16 start pairs, % of the joint gain lost, played on shared luck). The library: B cut myopically, left raw, and cut against the grid holding each of 18 As (6 each from A's policy at this price, at free gold, and from the resulting table), 300 samples each.

  | Same type: epic + epic / rare + rare / rare and epic | 200k | 50k |
  | --- | --- | --- |
  | Myopic | 13 / 20 / 16 | 83 / 92 / 87 |
  | B cut one fixed way (`pair`) | 0.2 / 0.2 / 0.4 | 42 / 87 / 65 |
  | Library | 0.0 / 0.0 / 0.1 | 7.5 / 6.6 / 0.1 |

  - At 50k neither gem pays alone, but two reaching a core point together do. A library built only from As cut at the real price misses most of it (31 / 81 / 49 lost); the As cut as if gold were free find it.
  - Sampling B's finishes and taking one grid table per finish gives `pair` in 0.2-0.6 s (median), instead of packing every A against every B.
  - The library was chosen on these accounts after the first one failed: check it on others.
- **Prototype, many gems** (one synthetic mid account per core set, 100-200 plays, a cheaper library of three ways fixed at the start, 20 samples). Gain over myopic: 5 gems +0.05 / +0.03 / +0.00 %CP at 200k and +0.14 / +0.09 at 50k (ancient / relic / mixed; mixed not run); 10 gems +0.09 / +0.09 / +0.05 (± 0.07 / 0.05 / 0.01) and +0.21 / +0.12 / +0.01 (± 0.07 / 0.03 / 0.004). The library is not clearly better than one fixed way here.
- **Cost:** 0.6-1.1 s a decision with 16 threads busy, half of it the DP itself, plus 2-3 s of setup on 16 threads. Noise per play on the ancient and relic accounts falls from 1.1-2.4 to 0.05-0.2 with the lookahead table as the control.
- **On real DPS grids** (`gem_tuning/queue.sh`, 15 h at 15 threads, read with `python gem_tuning/summary.py`): 66 characters of the tuning half, 2-6 plays each. Every rule plays the same luck and is valued by the same lookahead table (12 samples). Uncut gems are made up: cost, side and start effects uniform, 50 / 35 / 15% epic / rare / uncommon, or 10 / 35 / 55 ("poor"). ± is one standard error across characters.

  | What `one` adds to myopic, %CP (% of myopic's score) | 1700 | 1740 | 1760 | 1780 | All |
  | --- | --- | --- | --- | --- | --- |
  | 10 gems, 200k | +0.081 ± 0.027 (6%) | +0.022 ± 0.011 (7%) | -0.000 (0%) | +0.000 (1%) | +0.027 ± 0.009 (6.0 ± 1.4%) |
  | 10 gems, 50k | +0.103 ± 0.043 (13%) | +0.030 ± 0.031 (50%) | 0 | 0 | +0.034 ± 0.014 (16 ± 6%) |
  | 10 gems, 200k, poor | +0.037 ± 0.023 (5%) | +0.006 ± 0.005 (3%) | +0.000 (1%) | +0.000 (2%) | +0.011 ± 0.006 (4.7 ± 2.5%) |
  | 20 gems, 200k | +0.055 ± 0.051 (3%) | +0.047 ± 0.024 (8%) | +0.008 ± 0.008 (4%) | +0.001 (6%) | +0.027 ± 0.014 (4.4 ± 2.1%) |
  | 30 gems, 200k | +0.118 ± 0.043 (6%) | +0.042 ± 0.012 (5%) | -0.000 ± 0.008 (0%) | +0.002 (4%) | +0.040 ± 0.012 (4.9 ± 0.9%) |

  - **Lookahead adds about 5% to what myopic cutting earns at 200k.** In %CP nearly all of it is on weak grids (1700, 1740), mostly because cutting gems adds little to a strong one at all (myopic at 30 gems: 2.07 %CP at 1700, 0.04 at 1780): compare bands by the %. In % the strong bands (1760 and 1780 together) still gain less at 10 gems, 200k (-0.1 ± 0.8 against 6.2 ± 1.4); at 20 and 30 gems they are too noisy to tell (4.0 ± 2.2, 0.3 ± 2.1). It is concentrated: the median character gains almost nothing, and three hold half of the gain at 10 gems, 200k.
  - **The same at each account's own G** (job `floor`: 48 characters, 12 a band, 4 plays with 10 gems and 2 with 30; here ± is two standard errors). What `one` adds, as a % of myopic's score:

    | Grids, gems | 1× default G | 1.5× | 2× |
    | --- | --- | --- | --- |
    | 1700 and 1740, 10 | 9.6 ± 7.8 | 5.5 ± 3.9 | 6.5 ± 4.3 |
    | 1700 and 1740, 30 | 6.5 ± 3.4 | 6.6 ± 1.7 | 5.5 ± 1.7 |
    | 1760 and 1780, 10 | -0.2 ± 0.9 | -0.4 ± 1.0 | -0.2 ± 1.6 |
    | 1760 and 1780, 30 | 1.0 ± 1.6 | 0.0 ± 1.7 | 0.6 ± 1.7 |

    The multiple hardly matters (the size of the gain is better read from the held-out check below). In %CP with 30 gems: +0.09 to +0.10 on the weak bands, at most +0.003 on the strong ones. `one` spends about the same gold as myopic.
  - **`one` is enough** (later gems cut one fixed way, worked out once at the start), and takes as long as myopic. With two gems solved exactly (`pairs`, 55 characters; % of the best value lost, epics): myopic 2.1 / 2.8 / 7.1 at 1M / 200k / 50k, `one` 0.1 / 0.2 / 2.6, library 0.0 / 0.1 / 0.2. With 5-10 gems the library is not better than `one` at 4 times the time.
  - **No gain found** (standard errors 0.001-0.007 %CP) from epics first or last, the next gem chosen by value (`NextGem`, 5 gems, 10 times the time), 4 or 40 samples, or working the ways out again at every state (`fresh`).
  - **Gaps:** character 36, the slowest (about 56 times the median) and the biggest gainer at 10 gems, 200k, is missing from `pairs`, `many` and `floor`, as are the last ones in line; `many` has 2 plays a character.
- **The check on the held-out half** (job `final`, run once): all 334 characters at their own default G, 10 gems (4 plays) and 30 gems (2 plays), `CutRule::One` against myopic. The bar, set before the run (2026-12-12), in ± two standard errors, every character counting once: on the weak bands (1700 and 1740 together) the gain is above 0 at both 10 and 30 gems; on the strong ones (1760 and 1780) no reliable loss at either. The gains to quote come from this run.

  | What `One` adds, ± two standard errors | 10 gems | 30 gems |
  | --- | --- | --- |
  | 1700 and 1740 (131) | +0.015 ± 0.008 (4.3 ± 1.8%) | +0.026 ± 0.017 (3.1 ± 1.8%) |
  | 1760 and 1780 (203) | +0.0010 ± 0.0006 (0.8 ± 0.5%) | +0.0075 ± 0.0026 (2.4 ± 0.7%) |
  | All (334) | +0.007 ± 0.003 (3.1 ± 1.2%) | +0.015 ± 0.007 (2.9 ± 1.2%) |

  - **Passed, at about 3%, not the 5% of the tuning half** (48-66 characters there). With 30 gems strong grids gain about as much in % as weak ones; with 10 they gain less.
  - **Concentrated:** the best tenth of the weak grids hold 84% (10 gems) and 95% (30 gems) of their gain; the median weak grid gains 0.003 %CP with 30 gems.
  - It takes as long as myopic and spends no more gold (30 gems: 69k against 72k). 4.4 h at 15 threads. The held-out half is now used.
- **Pending:** pausing a half-cut gem for another (allowed in the game, not in the framework; resuming was worth almost nothing in honing); supports.
- **Accounts:** the equipped grids of 907 real characters (item level 1680 to 1790+), kept in `crates/market` (its own repo; see its notes). `gen.py` keeps the 667 with six cores and no support core, half of them held out, in bands from 1700, 1740, 1760 and 1780; a Chaos Star core whose CP goes through weapon power is scored as a regular Chaos core. Uncut and spare gems are not known, so those stay synthetic. About a quarter are supports, whose effects the CP model here lacks. DPS grids from 1720 up have the willpower cost and points of the strong synthetic accounts (mean cost 3.8-4.2, points 4.3-4.9; strong 3.8-4.3 and 4.0-4.6, mid 4.2-5.0 and 3.2-4.2) but, below 1780, the DPS effect levels of the mid ones (3.4-4.3).
- **Left out:** fusion (leftover gems are worth 0 here; three fuse into one), silver.

**Smaller gaps:** artisan left on an abandoned piece is worth 0 here but kept in the game; `Replan` and `Search` respect bail-outs but never propose one. The held-out honing scenarios have been used once; more analytics data is expected.

### What the honing experiments taught

- **Check what the rules allow before judging a policy.** Lookahead looked worthless only because every upgrade had to be finished.
- **Agreement between two planners of the same kind proves nothing about either.** `Search` matched `Replan` 100%, yet the policy they share (A) gets a third of the gain that tap caps allow on real accounts.
- **Check that the baseline is fair before crediting a new idea.** Most of the juice pass's gain over B taps was the shared juice solve being poor, which `Replan` never had.
- **Test on realistic states.** Hand-made stock put re-planning at 0.04-0.14 %CP; real accounts average 0.008, concentrated in a few.
- **Use a good value function as the control variate.** It cut noise per play about 50-fold, so policies compare in seconds here without Avon.
- **Solve small cases exactly when it is cheap:** not as the goal, but it says when to stop improving.

### Further plans

- **Faster gem cutting** (put off by the user, 2026-12-13; figures in Where the time goes). First, skip a hopeless gem before its tables are made, by a cheap upper bound on what it could earn: up to 60% saved, with the same decisions if the bound is safe (check that they are identical). Then fewer repacks a gem: fewer than 12 samples (4, 12 and 40 showed no reliable difference), or tables shared by gems of one base cost and side; both approximate, so test them.
- **One next step across systems** (after the speed work). Honing, skill gems and astrogems are decided apart, and the paths page orders the systems only for display. Ranking each system's next move together matters when the gold runs out before the plan does.
- **Plan search at G.** Maximise E[%CP(plan)] − E[gold(plan)] / G over whole plans: honing level sets, astrogem policies, later accessory rerolls.
  - Honing: candidate level sets as in the honing PoC (exact dominance when slots start level; large ranges, +1 to +25 over 8 slots, need a heuristic). Juice plans from one optimizer solve over every upgrade in reach, the chosen set re-solved at the end.
  - Astrogems: the cutting DP at G.
- **G from the user's gold.** The mapping from the gold amount chosen to G (E[spend] = gold, or a spend quantile), starting from the default G.
- **A policy that scales.** `Search` enumerates every order and values each by simulation. Heuristics for order and instructions (information first; nested plans, where the first k steps are the best whole plan at some smaller G), and later a learned policy, are to be scored against it on small cases.
- **Less noise in the scorer.** Honing replacement is in and on by default. What noise remains comes from the stock a plan's earlier upgrades leave its later ones, and from gem order. Lookahead cut rules (end tables that know later gems) plug in as new `CutRule`s.
- **Astrogem lookahead for many uncut gems.** The learned continuation value is shelved; the pair approximation and the paired simulator are the tools for now. Accuracy matters at small gains as much as large ones.
- **The cost of G against a hard budget**: on the `frozen_dp` sets, the best plan at the G whose expected spend is B, against the hard-budget optimum.
- **Finer reports.** Not needed inside an upgrade: the step gives the juice by tap and "at most N taps".
- **What the user sees.** Steps with their instructions (juice plan, cutting advice), without per-step cost or CP figures. Open: how the user picks G (directly, from a budget, or on a curve of whole plans), and which plan-level figures to show.
