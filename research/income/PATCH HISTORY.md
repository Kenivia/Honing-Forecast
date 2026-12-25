# Patch history

The dated changes and amounts behind `AI notes/Game/Domain knowledge.md`, from the official notes, the wiki and Nsbhyfr's sheets (sources there). West dates unless marked KR.

## Advanced honing

| Date | Change |
| --- | --- |
| 2024-06-19 | Added (T3). |
| 2024-10-09 | Added on T4 (levels 1–20). |
| 2024-12-18 | Scrolls: Great Success +30%, x2 +20%; from Echidna missions and drops. |
| 2025-02-26 | Normal and advanced efficiency synced; an advanced honing support event. |
| 2025-04-23 | Levels 1–20: materials −50%, shards, silver and gold −20%; tempering −20%. |
| 2025-06-04 | Levels 21–40 added (21–30 needs 1680, 31–40 needs 1700). |
| 2025-12-17 | Levels 1–20: materials −70%, shards and silver −90%, gold −50% (against the original); tempering shards and silver −90%. Plus a support event for 1–20. |
| 2026-09-16 | Ancestor's Grace orbs per attempt 1 → 2; tempering materials changed. |

- The constants JSONs hold 1–20 at the 2025-04-23 state. Relative to them the 2025-12-17 cut is ×0.6 materials, ×0.125 shards and silver, ×0.625 gold (`ADV_CUT_SCALE`); that gives the wiki's current table exactly (armour 1–10: 150 guardian, 300 shards, 2,850 silver, 475 gold).
- Per attempt, 21–40 (wiki = JSON): armour 1,000 / 1,200 guardian, 7,000 / 8,000 shards, 18 / 23 leapstones, 17 / 19 fusion, 44,000 / 56,000 silver, 2,000 / 2,400 gold, 20 / 24 glacier; weapon 1,200 / 1,400 destruction, 11,500 / 13,000 shards, 25 / 32 leapstones, 28 / 30 fusion, 55,000 / 70,000 silver, 3,000 / 4,000 gold, 20 / 24 lava.
- XP per attempt 10 / 20 / 40 at 80 / 15 / 5%; full breath adds +15 / +15 points to the better outcomes.

## Normal honing

- T4 tap costs are the same in every table held, except 2026-02-04 (Guardians' Rage): gold −20% for T4 +1 to +18.
- 2026-09-16: T3 → T4 overhaul, new characters start at T4 relic.
- 2026-10-21: vambrace slot and Tremor books (Serca).
- Honing events in the calculator (`EVENT_*`): Feb 2026 +10 / +5 / +4 / +3 points of chance, costs ×0.6, advanced stages 1–2 ×0.3; June 2026 onward +20 / +10 / +8 / +6, costs ×0.8, advanced ×0.375.

## Content tiers

| Date | Kurzan Front / Chaos Rift | Chaos Gate | Other |
| --- | --- | --- | --- |
| 2024-10-09 | Kurzan 1640, 1660 | 1640 | T4 launch; Argeos (1640); Sevek Atun |
| 2025-01-22 | Kurzan 1680 | 1680 | Skolakia (1680) |
| 2025-05-21 | Kurzan 1700 (Nefta) | 1700 | Drextalas (1700) |
| 2025-07-23 | Kurzan and Chaos Dungeon solo-only; Kurzan weekly purification | | Paradise (keys 1580 / 1640 / 1680); Guardian Raid rewards go straight to inventory |
| 2025-11-19 | Kurzan 1720 | 1720 | Paradise season 2: key brackets 1580–1640, 1640–1680, 1680–1700, 1700–1730, 1730+; Krathios (1720) |
| 2026-02-04 | stones character-bound, amounts doubled | bound gold | ember materials tradable, shards as pouches; guardians drop no stones or leapstones; Sevek Atun stones up, tradable, plus tradable leapstones; raid gold cut |
| 2026-04-15 | Chaos Rift 1730 (Serca materials) | 1730 | 1730 keys give Serca materials, bound superior fusion; rift embers; Sevek Atun Serca materials at 1730+ |
| 2026-06-10 | Chaos Rift 1750 | 1750 | Shade 2, Hourglass 2 (1750); raid gold cut; Sevek Atun 1750+ up |
| 2026-07-15 | | | Paradise season 4 (to 2027-02-03) |
| 2026-09-16 | | | raid gold cut |
| 2026-10-21 | Chaos Rift 1770 | 1770 | Hourglass 3 (1770); Sevek Atun 1770+ up |

- **Hell keys**: 1580 / 1640 / 1680 from 2025-07-23, 1700 and 1730 from 2025-11-19, 1750 taken as season 4 (2026-07-15, the user; in no West note). `frontend/Data/paradise.json` has Destiny and Netherworld rewards for all six.
- **The binding** came in KR on 2025-12-10 and the West on 2026-02-04.

## Amounts (per run or kill)

- **Guardian stones before 2026-02-04** (the same on every sheet from 2024-12 to 2025-08): Argeos 96 destruction, 292 guardian, 12 leapstones; Skolakia 147.7 / 448.5 / 18.1; Drextalas 187.3 / 569.3 / 21. Krathios never measured: taken as Drextalas × Drextalas / Skolakia per material (the user), 237.5 / 722.6 / 24.4. Stones tradable, leapstones bound.
- **Kurzan stones doubled at the binding**: Abidos 1 154 / 462 → 313 / 942; Nefta 1 280 / 832 → 590 / 1,643 (`pre_bound_share` 0.5 in `income.py`).
- **Sevek Atun**, tradable (2026-02 / 06 sheets): 1700 1,231 destruction, 3,869 guardian, 99 leapstones; 1720 1,639 / 5,015 / 114; 1730 496 / 1,547 / 41 Serca; 1750 705 / 2,185 / 49 Serca; 1770 (LoaGuard, KR) 1,026 / 3,018 / 63. Three kills a week (Tue, Fri, Sun), rewards once per roster.
- **Chaos Gates** (Mon, Thu, Sat, Sun): tradable shard pouches a run 1640 3–5 S; 1680 2–3 M; 1700 2–3 L; 1720 3–4 L; 1730 and 1750 4 L; 1770 5–6 L. Breath 2–8 each; gold as roster-bound bars.
- **Fate Embers**, by bracket only, no rates. Harvest chest (1640–1719), L / M / S: 4 / 2 / 1 L shard pouches, 120 / 60 / 30 leapstones, 2,500 / 1,500 / 700 destruction, 5,000 / 3,000 / 1,400 guardian. Abundance (1720–1729) and Emergency (1730+, Serca materials) are larger (`ember_scale_high` 1.5, a guess). More ember drops 2025-07-23; materials tradable 2026-02-04; rift embers 2026-04-15. Rates, gold and the chest mix from one player's log, in periods split at 2025-07-23 and 2026-04-15 (`research/income/COMMUNITY TABLES.md`), replacing an old Inven sample of ~8% a rift run.

## Raid gold

`research/forecasting/raid_gold_changes.csv`: 2025-02-26 Thaemine / Echidna / Behemoth part bound (totals kept); 2025-07-23 older raids moved to bound, Echidna / Behemoth totals cut; 2026-02-04 about −30% and T4 raids from fully tradable to half roster-bound (Act 3 70% tradable); 2026-06-10 Echidna, Behemoth, Acts 1–3 cut 3–35%, Act 4 / Denouement / Serca Normal half bound; 2026-09-16 Act 4 / Denouement / Serca −8 to −20%. The notes' totals do not always chain (Echidna Normal 12,000 after 2025-07-23 but 13,000 before 2026-02-04): `gate_gold` trusts each row's "before".

## What 2025-07-23 changed

Paradise (character-bound gold up to 150k a season, materials); character-bound gold, spendable on honing; raid gold moved from tradable to bound with bonus-chest costs roughly halved; raid bonus honing materials adjusted; Chaos Dungeon and Kurzan Front solo-only; Kurzan weekly purification; Guardian Raid rewards straight to inventory; Solo Mode exchange with T4 honing materials; Mokoko Bootcamp, powerpass, Challenge Express, Growth Support (population). Also the stones' sale unit, per 10 → per 100 (not in the notes): EUC destruction runs 240–256 before and 208–227 after once fixed.

## Events, fusion and bots

- Catch-up events: Mokoko Bootcamp, powerpasses, Challenge Express, Growth Support, Kazeros Challenge, Jump-Up Boost (2026-09-16 to 2027-01-20).
- Crafting: 2026-02-04 removed the Oreha fusion recipes; 2026-03-11 Abidos fusion cheaper and faster to craft; 2026-04-15 12 superior Abidos researches.
- Steam monthly averages (`steam/`): 55.8k (May 2024) → 19.3k (June 2024, −65%); Feb 2025 −36%; Oct 2025 −32%; Mar 2026 −20%; ~5.4k now. Monthly only.
- Announced ban waves: March 2022 (over 1M accounts), February 2024. None found for 2025–2026.

## Price moves around other patches

The pooled EUC move of the core materials (−1 → +7 days, +7 → +28 days): 2025-09-17 Tarkal (−0.2% / +10.4%); 2025-11-19 Act 4 + Denouement (−6.1% / +16.4%); 2025-12-03 Denouement: The First (+16.9% / −11.0%); 2025-12-17 Act 2 / 3 Solo, solo modes pay half roster-bound (— / −9.8%); 2026-01-14 Thaemine Extreme (+0.1% / −1.3%); 2026-02-04 (−3.0% / −0.3%); 2026-04-15 Serca (+4.1% / −3.1%); 2026-05-13 Snowflake Argos (−7.6% / +14.4%); 2026-06-17 Horizon Cathedral (−3.6% / +3.8%); 2026-07-15 Act 1 Extreme, Serca matching (−1.3% / +10.4%); 2026-08-12 Act 2 Extreme (+2.9% / —); 2026-09-16 (+5.8% / −16.1%); 2026-10-21 Belgardin (−8.1% / −4.2%). No consistent sign.
