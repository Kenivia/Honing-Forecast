# Domain knowledge

How Lost Ark is played, as far as the site, the market model (`Forecasting/Market model.md`) and the combat power research need it. **Part 1 unless said otherwise;** Part 2 systems are in `Game/Part 2 update.md`. Dated tables and amounts: `research/income/PATCH HISTORY.md`. Fill the gaps here as they are settled.

## How players act (from the user)

- **Honing in streaks (Part 2).** The game has consecutive honing: the player picks one setting and a number of taps, and it runs until a success, that number, or a material or the juice runs out. Players will use it, so judge honing policies by streaks and plan again only when one ends; tap by tap is a reference only. Before optimizing another system, look for a similar button in the patch notes and the client's texts.
- **A strategy that needs a decision at every step will not be followed.**
- **Owned stock is the normal case.** Nothing owned is not realistic.

**Honing path.** Characters raise item level step by step in a fixed priority, which changed at the T4 → Serca jump and at each advanced honing change. "Evenly" goes weapon then armour; the brackets are wide enough that the order within a step should not matter. `research/forecasting/timeline.py` (`path`) encodes it.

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

**Advanced honing.** T4 only; Serca has none (a character needs T4 advanced +40 to transfer), so the Serca advanced numbers in `Serca Oct 2026.json` are placeholders. Planned as full on grace: juice on grace before scrolls existed (2024-12-18), juice and scroll on grace after. By the time of a cut many players had already finished it.

**Costs and events.** Normal honing costs never changed, except T4 +1 to +18 gold (−20% on 2026-02-04). Event discounts mostly go to new characters with little bound stock: ignore them in costs and model events as a rise in population in every bracket. Free taps are neglected.

**Income history** changes mainly with new Kurzan Front / Chaos Rift tiers and hell key tiers (before Paradise there was no bound fusion). When the stones became bound, the bound amounts roughly doubled. The West runs a few months behind KR.

**Tradable supply now.** Tradable destruction and guardian stones and leapstones come from the Sevek Atun field boss (the largest source since 2026-02-04) and Fate Embers (운명의 편린, rare chaos and guardian drops; their chance and prizes are in the client, `Game/Drop tables.md`, the prizes' weights a parameter to estimate); Chaos Gates give tradable breath and shard pouches. Before 2026-02-04, Kurzan / Chaos and guardian stones were tradable and only leapstones and shards were bound.

**Fusion** comes from life-skill materials crafted for a flat gold cost. Its price tracks bots, who farm life skills; Steam player counts may show ban waves. Stricter anti-bot measures and the binding patch shrank the bots' effect.

## Sources

Raw copies in `research/income/` (gitignored):

- `domain_research_2026-12-03/`: `wiki/` Fandom pages as JSON, `wiki/patches/` 69 West patch pages as wikitext, `steam/`; `wt.py`, `grep_patches.py` search them.
- `patch notes/<date>/<slug>.html` + `.txt`: every playlostark.com news article from 2024-11-26 on (`fetch.py`, from the saved news page in `Main page/`) and the 23 full release pages from Arkesia Ignited (2024-10-09) on (`releases.py`; `<slug>-notes` where a news article has the same slug); `index.csv` lists them. grep the `.txt` copies. Release pages sit in the maintenance-day folder or the announcement day before it. `reddit/`: Nsbhyfr's drop sheets (chaos, guardian, field boss, 2023-04 to 2026-06) and TjallingOtter's event shop sheets (2024-07 to 2026-03). `korean/`: saved KR pages (Inven, fmkorea, arca.live, LoaGuard). `imgur/`: 2026 event shop sheets.
- Fandom wiki (patch pages with West dates; Advanced Honing, Honing, Chaos Gate, Fate Ember, Kurzan Front, Chaos Rift). Official patch notes are sometimes wrong: cross-check honing changes with Maxroll. Vortex and Inven / onstove for KR, steamcharts.com for players.
- Dates are West maintenance days unless marked KR. Every dated change is a row of `scripts/market/events.csv` (kinds `income`, `honing`, `catchup`, `market`, `raid`, `mode`, `event`, `shop`), with a source link.

## Item level

- T4: 1590 + 5 per normal level (+10 = 1640, +20 = 1690, +25 = 1715). Serca: 1675 + 5 per level (+11 = 1730, +25 = 1800).
- Each advanced level adds +1 on its piece (T4 only). Character item level is the mean of the 6 pieces (weapon + 5 armour); the vambrace counts for nothing.
- Transfer to Serca lands on +11 (1730), the level of T4 +20 with advanced 40. Past +20 a piece maps by the frontend's `T4_TO_SERCA`: +21 → +12, +22 → +13, +23 → +14, +24 → +16, +25 → +18, so item level is unchanged up to +23 and gains 5 at +24 and 10 at +25 (a T4 character at the cap, 1755, lands at 1765).
- **Transfer cost** (the user, 2026-12-05): thorns, a crafting material from the Serca raid, 50 a week; the weapon takes 40, each armour piece 15, weapon first. Only binding in the first weeks after the launch; later other sources make it immediate.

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

## What the research found

- **Honing costs over time**: the constants JSONs hold advanced 1–20 at its April 2025 state; the 2025-12-17 cut (`ADV_CUT_SCALE` in `timeline.py`) reproduces the wiki's current costs exactly. 21–40 was never cut. Grace orbs per attempt went 1 → 2 on 2026-09-16. Prices start 2025-07-09, so earlier states are not needed.
- **Content tiers** (Kurzan Front 1640–1720, Chaos Rift 1730 / 1750 / 1770, guardians, Chaos Gates, Sevek Atun, hell keys) each have a release date; `income.py` rolls today's amounts back by them (`CONTENT_FROM`, `HELL_FROM`).
- **The binding** (West 2026-02-04, KR 2025-12-10): Kurzan / Chaos stones character-bound and doubled, Guardian Raids lost stones and leapstones, Sevek Atun raised and tradable, ember materials tradable.
- **Raid gold**: cut or moved to bound several times since 2025-02; `research/forecasting/raid_gold_changes.csv` holds each change's totals and `gate_gold` walks today's gold back.
- **July 2025 stone prices**: a sale-unit change (per 10 → per 100) on 2025-07-23, fixed in D1 (`Forecasting/Market.md`). There is no price shock there.
- **Events** run almost without a break since early 2025 and enter as population, not costs. Event shops with honing materials are in `research/forecasting/event_shops.csv`.
- **Bots**: Steam monthly averages fell from 55.8k (May 2024) to ~5.4k; announced ban waves only in 2022 and 2024.

## Income now

A snapshot of October–November 2026, not a history.

- Raids (`frontend/Data/income.json`, from the client): every gate's gold by band (tradable / roster / character bound), Clear Medals, materials and bonus chest. 3 gold raids per character, 6 gold-earning characters per roster. Normal / Solo / Matching pay half roster-bound; Hard and up tradable; Horizon character-bound.
- Content (`frontend/Data/income_community.json`, Tylobic, `Game/Community.md`): Kurzan Front 1640–1720, Chaos Rift 1730 / 1750 / 1770, Guardian / Shade, cube, hourglass, Chaos Gate, field boss, hell chests, raid bonus loot. Rested ×2.
- Shops and Paradise (client): guild, Clear Medal, event shops, Crucible, weekly missions, Playtime Reward. Raid tokens and what they buy: `Game/Exchanges.md`.

## Honing cost tables

Where these numbers are in the client: `Game/Honing data in the game files.md`.

- `crates/core/src/constants/` (wired: `T4 Nov 2026.json`, `Serca Oct 2026.json`): per piece type and level the tap cost, unlocks, chances, fail bonus, artisan, juice and books; advanced per stage with juice and scrolls.
- The older JSONs are not a cost history: identical tap costs, differing in units, events and fixes.
- `crates/arena/src/bin/plan_costs.rs` exports the expected use per upgrade (`Forecasting/Market model.md`).

## The plan rule: `simple`

`crates/core/src/optimizer/lab/simple.rs`, Maxroll's rule: each normal upgrade takes its best plan at buy prices (a juice or book goes on a tap where it saves more than it costs), then the greedy free-tap order (neglected here). Advanced stays as given, so the model sets it to full on grace. Plans depend on prices, so compute them at each period's prices.

## Gaps

1. **Hell keys by placement**: modelled as 3 rare keys a week for everyone (`Game/Paradise Hell.md`).
2. **Fate Ember prizes**: their weights, and rates before the current client; one player's log, timestamped per drop 2023-09 to 2026-12 (`discord_drops.csv`, `research/income/COMMUNITY TABLES.md`) but without play counts (the model's periods assume them); the 1720+ chest size is a guess.
3. **Chaos Gate history**: drops before the current tables; cube history.
4. **KR dates** for each change, for lags (only the binding is known).
5. **Sevek Atun and Chaos Gate**: Sevek Atun amounts before 2026-02-04 and below 1700; Chaos Gate gold below 1720 and at 1750 (today's amounts of both are in the client, `Game/Drop tables.md`; 1720 3,000 from a loakraken issue, backed by KR 1730 going 3,000 → 3,500 on 2026-01-07). KR sources say Chaos Gate gold is character-bound; one West line says roster-bound.
6. **Floor-censored stone prices** before 2025-07-23 (1 gold per 10): only an upper bound.
7. **Daily player counts** (SteamDB) to date ban waves.
8. **Event shops**: the "[Event] 10,000 Gold Bars" of Maharaka Returns are roster-bound (item 40621250), but `research/forecasting/income.py` (`SHOP_BAND`) still counts them character-bound.

## Don't try

- **Don't look for a cause of the July 2025 stone "jump"** (EUC destruction 26 to 220 on 2025-07-23): the sale unit went from 10 to 100 stones, and D1 is already fixed.
- **Don't apply the 2025-04-23 advanced honing cut to the constants JSONs:** they include it. Only the 2025-12-17 cut applies (`timeline.py`).
- **Don't trust the official notes alone for honing changes:** check Maxroll or the wiki's patch history.
- **Don't take Fate Embers as the only tradable stone source:** Sevek Atun gives more since 2026-02-04.
- **Don't search more sites for Chaos Gate gold or Sevek Atun before the binding:** Inven, Maxroll and the KR notices have no numbers; namu.wiki and arca.live refuse fetches, and Fandom needs its `api.php` route (`Game/Community.md`).
- **Don't date ban waves from steamcharts:** its data is monthly before the last month.
