# Domain knowledge for the market model

What is known about patches, income and honing costs as inputs to the market model (`Market model.md`), and the gaps, compiled 2026-12-03 from the repo's notes, data and code. Plans are made by the `simple` rule (below). Fill the gaps here as they are settled.

## Rules from the user (2026-12-03)

**Honing path.** Characters raise item level step by step in a fixed priority, which changed at the T4 → Serca jump and at each advanced honing change. "Evenly" goes weapon then armour; the brackets are wide enough that the order within a step should not matter.

Current (with Serca):
1. Start at T4, every piece +10 (1640).
2. Advanced honing 1–20, evenly.
3. Normal +11 to +14 (1680), evenly.
4. Advanced honing to 30.
5. Normal +15 to +18.
6. Advanced honing to 40.
7. Normal +19 and +20. The character can now transfer to Serca.
8. Serca +12 to +15, armour and weapon evenly (from here, levels are for armour and weapon evenly).
9. Vambrace to +15. It gives no item level, so its cost is bundled into +16 to +19.
10. +16 to +19.
11. Vambrace to +20.
12. +20 and +21.
13. Weapon +22, +23, +24.
14. Armour +22.
15. Weapon +25.
16. Armour evenly to +25.

- Before advanced honing existed (1–20 and 21–40 came at different times): the same order without the advanced steps.
- Before Serca (T4 only): armour to +22, then weapon to +25, then armour to +25.

**Advanced honing.** Does not exist in Serca (a character needs T4 advanced +40 to transfer); the Serca advanced numbers in `Serca Oct 2026.json` are placeholders. Its costs were cut sharply at some point (official patch notes are often wrong; cross-check with Maxroll), and the scrolls were not always available, so its cost moved a lot over time; by the time of a cut many players had already finished it. Possibly not modellable. Plan: "full on grace", juice on grace before scrolls existed, juice and scroll on grace after.

**Costs and events.** Normal honing costs never changed. Event discounts mostly go to new characters with little bound stock: ignore them in costs and model events as a rise in population in every bracket. Free taps are neglected (assumed constant enough to be absorbed).

**Income history** changes mainly with new Chaos Dungeon / Chaos Rift tiers (e.g. 1770 rift recently) and hell key tiers (Paradise's arrival; before it there was no bound fusion; 1750 keys most recently). When the stones became bound, the newly bound amounts roughly doubled. The West runs a few months behind KR.

**Tradable supply now.** Tradable destruction and guardian stones, leapstones and shard pouches come only from fate embers (운명의 편린, rare chaos rift drops with hidden, changing loot tables: a parameter to estimate) and Chaos Gates (tradable lava and glacier breath, shard pouches, some gold). Before the binding, only leapstones and shards were bound.

**Fusion** comes from life-skill materials (farmed or bought) crafted for a flat gold cost. Its price tracks bots, who farm life skills; Steam player counts may show ban waves. Stricter anti-bot measures and the binding patch shrank the bots' effect.

**The July 2025 destruction stone jump** (user's account): KR announced that Chaos Dungeon rewards would become bound, the community hoarded, and a second spike came when it took effect. No other event moved prices as much. Settled (2026-12-03): it was a sale-unit change on 2025-07-23, not a price move (below).

## Sources

Research of 2026-12-03; raw copies in `ignored/domain_research_2026-12-03/` (`wiki/` Fandom pages as JSON, `wiki/patches/` 69 West patch pages as wikitext, `steam/`; `wt.py`, `grep_patches.py` to search them).

- Fandom wiki (lostark.fandom.com): patch pages (West dates), Advanced Honing, Honing, Chaos Gate, Fate Ember, Kurzan Front, Chaos Rift.
- Maxroll (cross-check of the advanced honing cuts; patch notes are sometimes wrong). Vortex and Inven / onstove for KR. steamcharts.com for players.
- Dates are West maintenance days unless marked KR.

## Item level

- T4: 1590 + 5 per normal level (+10 = 1640, +20 = 1690, +25 = 1715). Serca: 1675 + 5 per level (+11 = 1730, +25 = 1800).
- Each advanced level adds +1 on its piece (T4 only). Character item level is the mean of the 6 pieces (weapon + 5 armour); the vambrace counts for nothing.
- Transfer to Serca lands on +11 (1730), the level of T4 +20 with advanced 40.

The current path with item levels (one level on one piece = 5/6 of an item level):

| Step | Item level after |
| --- | --- |
| Start T4 +10 | 1640 |
| Advanced 1–20 | 1660 |
| +11 to +14 | 1680 |
| Advanced to 30 | 1690 |
| +15 to +18 | 1710 |
| Advanced to 40 | 1720 |
| +19, +20 → transfer, Serca +11 | 1730 |
| Serca +12 to +15 | 1750 |
| Vambrace to +15, +16 to +19 | 1770 |
| Vambrace to +20, +20, +21 | 1780 |
| Weapon +22 to +24 | 1782.5 |
| Armour +22 | 1786.7 |
| Weapon +25 | 1787.5 |
| Armour to +25 | 1800 |

Pre-Serca T4 after +20 with advanced 40 (1730): armour to +22 → 1738.3, weapon to +25 → 1742.5, armour to +25 → 1755. Without advanced honing the same steps sit 20 or 40 lower.

## Advanced honing timeline

| Date | Change |
| --- | --- |
| 2024-06-19 | Added (T3). |
| 2024-10-09 | Added on T4 (levels 1–20). |
| 2024-12-18 | Scrolls: Great Success +30%, x2 +20%; from Echidna missions and drops. |
| 2025-02-26 | Normal and advanced efficiency synced; an advanced honing support event. |
| 2025-04-23 | Levels 1–20: materials −50%, shards, silver and gold −20%; tempering −20%. Maxroll confirms. |
| 2025-06-04 | Levels 21–40 added (21–30 needs 1680, 31–40 needs 1700). |
| 2025-12-17 | Levels 1–20: materials −70%, shards and silver −90%, gold −50%; tempering shards and silver −90%. Plus an advanced honing support event for 1–20. |
| 2026-09-16 | Ancestor's Grace orbs per attempt 1 → 2; tempering materials changed. |

- Per attempt (wiki), levels 21–40: armour 1,000 guardian, 7,000 shards, 18 leapstones, 17 fusion, 44,000 silver, 2,000 gold, 20 glacier; weapon 1,200 destruction, 11,500 shards, 25 leapstones, 28 fusion, 55,000 silver, 3,000 gold, 20 lava. These match the constants JSONs; the JSONs' 1–20 values look undiscounted (before 2025-04-23), so the two cuts need applying.
- XP per attempt 10 / 20 / 40 at 80 / 15 / 5%; full breath adds +15 / +15 points to the better outcomes.
- So 1–20 cost three different amounts over time (full, −50%, −70% plus the shard and silver cuts) and was nearly free after 2025-12-17. 21–40 has not been cut.

## Normal honing

- T4 tap costs are the same across every table we hold, except 2026-02-04 (Guardians' Rage): **gold −20% for T4 +1 to +18** (gold only). A small exception to "normal costs never changed".
- 2026-09-16: T3 → T4 overhaul, new characters start at T4 relic.
- 2026-10-21: vambrace slot and Tremor books (Serca).

## Content tiers (income steps)

| Date | Kurzan Front / Chaos Rift | Chaos Gate | Other |
| --- | --- | --- | --- |
| 2024-10-09 | Kurzan 1640, 1660 | 1640 | T4 launch |
| 2025-01-22 | Kurzan 1680 | 1680 | |
| 2025-05-21 | Kurzan 1700 (Nefta) | 1700 | |
| 2025-07-23 | Kurzan and Chaos Dungeon solo-only; Kurzan weekly purification | | Paradise (keys 1580 / 1640 / 1680); Guardian Raid rewards go straight to inventory |
| 2025-11-19 | Kurzan 1720 | 1720 | Paradise season 2: key brackets 1580–1640, 1640–1680, 1680–1700, 1700–1730, 1730+ |
| 2026-02-04 | stones character-bound, amounts raised; Sevek Atun stones raised | | ember materials tradable, shards as pouches |
| 2026-04-15 | Chaos Rift 1730 (Serca materials) | 1730 | 1730 keys give Serca materials, bound superior fusion; rift embers |
| 2026-06-10 | Chaos Rift 1750 | 1750 | Shade 2, Hourglass 2 (1750); raid gold cut |
| 2026-07-15 | | | Paradise season 4 (to 2027-02-03) |
| 2026-09-16 | | | raid gold cut (Twilight Isle has a raid gold section) |
| 2026-10-21 | Chaos Rift 1770 | 1770 | Hourglass 3 (1770) |

- **1750 hell keys** (the user's "most recent" tier): not found in any West patch page.
- Chaos Gates run Monday, Thursday, Saturday and Sunday only. Tradable shard pouches per run: 1640 3–5 S; 1680 2–3 M; 1700 2–3 L; 1720 3–4 L; 1730 and 1750 4 L; 1770 5–6 L. Breath 2–8 each; gold as roster-bound bars. No drop rates or history beyond this.

## Fate Embers (tradable supply)

- Contents by bracket only, no rates. Harvest chest (1640–1719), L / M / S: 4 / 2 / 1 L shard pouches, 120 / 60 / 30 leapstones, 2,500 / 1,500 / 700 destruction, 5,000 / 3,000 / 1,400 guardian. Abundance (1720–1729) and Emergency (1730+, Serca materials) are larger.
- 2025-07-23: more ember drops added. 2026-02-04: ember materials tradable, shards as pouches. 2026-04-15: rift embers.
- The drop rate per run stays a parameter to estimate (`Community.md` has ~8% a rift run for 편린).

## The July 2025 jump (a unit change)

- Exact date 2025-07-23 (Welcome to Paradise maintenance). EUC destruction stones flat at 24–27 from 2025-07-09 (first data) to 07-22, then 100 on 07-23, 208 on 07-24, ~220–245 through mid August; NAE the same. Guardian stones 1.5 → 4.9; L shard pouches rise gradually (840 → 1,400 by August); leapstones do not move (15 → 12, falling). No pre-patch run-up, so no sign of hoarding in the two weeks before.
- **No binding announcement found before it.** KR LOA ON Summer (2025-06-21, Ruliweb summary) announced: Chaos Dungeon / Kurzan Front party play removed, CD gems halved, 50% of T3 raid gold character-bound, Paradise and hell keys, "4티어 재련 재료 소모처 추가" (new uses for T4 honing materials, no details), market price caps and a trust system. Nothing on stones becoming bound. KR's 6/25 notes (the West 07-23 content) have no stone binding either. The binding came in KR 2025-12-10 (with Guardian Raids no longer dropping stones / leapstones, ember materials tradable, Sevek Atun stones raised) and the West 2026-02-04. The arca.live LOA ON summary (403) and the official LOA ON page (empty shell) were not readable.
- What the 07-23 patch did change: Paradise (character-bound gold up to 150k a season, materials); character-bound gold, spendable on honing; raid gold moved from tradable to bound with bonus-chest ("more rewards") costs roughly halved; "honing materials from more rewards of end game raids adjusted"; Chaos Dungeon and Kurzan Front solo-only; Kurzan weekly purification; Guardian Raid rewards straight to inventory; Solo Mode exchange with T4 honing materials; Mokoko Bootcamp, powerpass, Challenge Express, Growth Support (population).
- **Settled: a unit change, not a price move** (user, 2026-12-03). Every destruction / guardian stone item went from being sold per 10 to per 100 at the 07-23 maintenance and loa-buddy reports the bundle price. Destruction ×8.7, i.e. ×0.9 per stone. Guardian stones were at the 1 gold floor per 10, so their old price was censored (×3.1 seen). Not in the official notes. Backfilled in D1 (`Market.md`); after the fix EUC destruction runs 240–256 before and 208–227 after.
- With the unit fixed there is no jump; the patch's real changes (bound gold, solo-only) are ordinary shocks.
- Vortex's KR price analysis (January 2026) lists Guardian Raids no longer giving tradable destruction stones; that is the KR 12-10 change, not July.

## Events (population)

Catch-up events have run almost without a break since early 2025: Mokoko Bootcamp, powerpasses, Challenge Express, Growth Support, Kazeros Challenge, Jump-Up Boost (2026-09-16 to 2027-01-20). Per the rules they enter as a rise in population, not as cost cuts. The calculator's honing event tables (`EVENT_*`): Feb 2026 +10 / +5 / +4 / +3 points of chance, costs ×0.6, advanced stages 1–2 ×0.3; June 2026 onward +20 / +10 / +8 / +6, costs ×0.8, advanced ×0.375.

## Fusion and bots

- Crafting: 2026-02-04 removed the Oreha fusion recipes; 2026-03-11 Abidos fusion cheaper and faster to craft; 2026-04-15 12 superior Abidos researches.
- Steam monthly averages (steamcharts, `steam/`): 55.8k (May 2024) → 19.3k (June 2024, −65%); Feb 2025 −36%; Oct 2025 −32%; Mar 2026 −20%; ~5.4k now. Monthly only: the site's chart data is sparse before the last month, so ban waves cannot be dated to the day from it.
- Announced ban waves: March 2022 (over 1M accounts), February 2024. None found for 2025–2026.

## Other patches (events.csv)

`scripts/market/events.csv` rows not above, with the pooled EUC move of the core materials from `Market.md` (−1 → +7 days, +7 → +28 days): 2025-09-17 Tarkal (−0.2% / +10.4%); 2025-11-19 Act 4 + Denouement, gates 1700–1730 (−6.1% / +16.4%); 2025-12-03 Denouement: The First (+16.9% / −11.0%); 2025-12-17 Act 2 / 3 Solo, solo modes pay half roster-bound (— / −9.8%); 2026-01-14 Thaemine Extreme (+0.1% / −1.3%); 2026-02-04 (−3.0% / −0.3%); 2026-04-15 Serca (+4.1% / −3.1%); 2026-05-13 Snowflake Argos (−7.6% / +14.4%); 2026-06-17 Horizon Cathedral, gates 1700 / 1720 / 1750, character-bound gold (−3.6% / +3.8%); 2026-07-15 Act 1 Extreme, Serca matching (−1.3% / +10.4%); 2026-08-12 Act 2 Extreme (+2.9% / —); 2026-09-16 (+5.8% / −16.1%); 2026-10-21 Belgardin 1750 / 1770 / 1780 (−8.1% / −4.2%); 2026-11-18 Soft Bean shop. The dates in the tables above are in events.csv too (kinds `income`, `honing`, `catchup`, `market`, added 2026-12-03).

## Income now

**A snapshot of October–November 2026, not a history.**

- Raids (`frontend/Data/income.json`, from the client): every gate's gold by band (tradable / roster / character bound), Clear Medals, materials and bonus chest. 3 gold raids per character, 6 gold-earning characters per roster. Normal / Solo / Matching pay half roster-bound; Hard and up tradable; Horizon character-bound.
- Content (`frontend/Data/income_community.json`, Tylobic, cross-checked in `Community.md`): Kurzan Front 1640–1720, Chaos Rift 1730 / 1750 / 1770, Guardian / Shade, cube, hourglass, Chaos Gate, field boss, hell chests, raid bonus loot. Rested ×2.
- Shops and Paradise (client): guild, Clear Medal, event shops, Crucible, weekly missions, Playtime Reward.

## Honing cost tables

- `crates/core/src/constants/` (wired: `T4 Nov 2026.json`, `Serca Oct 2026.json`): per piece type and level the tap cost, unlocks, chances, fail bonus, artisan, juice and books; advanced per stage with juice and scrolls (Serca's are placeholders).
- The older JSONs are not a cost history: identical tap costs, differing in units, events and fixes.
- The calculator gives each upgrade's full cost distribution; a per-upgrade export for the model does not exist yet.

## The plan rule: `simple`

`crates/core/src/optimizer/lab/simple.rs`, Maxroll's rule: each normal upgrade takes its best plan at buy prices (a juice or book goes on a tap where it saves more than it costs), then the greedy free-tap order (neglected here). Advanced stays as given, so the model sets it to full on grace (juice before 2024-12-18, juice and scroll after). Plans depend on prices, so compute them at each period's prices.

## Gaps

1. **1750 hell keys**: date and rewards (not in West notes).
2. **Fate ember rates**: per run and per bracket, and how they changed (estimate as a parameter).
3. **Chaos Gate history**: drops before the current tables; cube history.
4. **KR dates** for each change, for lags (only the binding is known: KR 2025-12-10, West 2026-02-04).
5. **Gold cuts** of 2026-06-10 and 2026-09-16: amounts.
6. **Floor-censored stone prices** before 2025-07-23 (1 gold per 10): only an upper bound.
7. **Daily player counts** (SteamDB) to date ban waves.
8. **Income before the binding**: the amounts behind "roughly doubled".
9. **Advanced 1–20 costs per period**: apply the two cuts to the JSON values and check against Maxroll.
