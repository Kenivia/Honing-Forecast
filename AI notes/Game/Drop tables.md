# Drop tables

What raids, guardians, chaos content, field content and the hourglass drop and how often, read from the client's own tables: `DropBase.Ratio` of the NA client 2026-12-24 unless said otherwise. How the drop tables work (chance, repetitions, mean amounts, pools without weights): `Game/Game files.md`, "The tables". Fixed raid rewards: "Income in the client" there. Raid tokens and exchanges: `Game/Exchanges.md`.

**To find more:** list the `DropBase` keys holding an item, then look for them in the tables with a `Drop` column (`git -C scanner_setup/game_files/history grep -l Drop <tag> -- '*schema.json'`). **Some drops are named by no table** (the server picks them); their content shows in the `ClassifyIndex` they share with others.

## Raids

From Overture up, at the last gate. Books and Sidereal Energy come with the free clear's reward, cards on every clear (`Game/Game files.md`, "Income in the client"):

| Drop | Chance |
| --- | --- |
| Relic book, one of 43 | 5%: Act 3 Hard, Act 4, Kazeros, Serca, Horizon Cathedral, Belgardin Matching and Normal. 10%: Belgardin Hard and Nightmare |
| Legendary or relic book, relic share unknown | 5%: Act 1 and 2 Solo and Normal, Act 3 Solo and Normal. 10%: Act 1 and 2 Hard, Overture |
| Legendary card, epic card, the boss's card | 5%, 7.5%, 5% (Horizon Cathedral: two legendary rolls and no boss card; Overture Solo 3%, 3.75%, 3%) |
| Sidereal Energy | 0.001 to 0.04%, by raid below |

- **Sidereal Energy** (66150010, tradable, one at a time; an independent roll with no pity or item level condition in its row), in %, Normal / Hard (Cathedral by level): Behemoth 0.001, Overture none / 0.001, Act 1 0.001 / 0.002, Act 2 0.002 / 0.004, Act 3 0.004 / 0.01, Act 4 0.01 / 0.02, Denouement 0.02 / 0.04, Serca 0.01 / 0.02 and Nightmare 0.04, Cathedral 0.004 / 0.01 / 0.02. None in Solo, Matching or bonus chests. The codex (`ItemDictionaryAcquisition`) names Belgardin, but the West's Belgardin has no row. The same since 2026-10-19.
  - Also past the 3 gold raids and on characters that earn no gold (inferred): the texts exclude only the gold (`sys.common.enterui_goldreward_group_info`), and the gold count (`ZoneEpicGate.GoldRewardGroupId`) is apart from the raid's own weekly reward (`PeriodRewardEnter`). A repeat clear in the same week has no roll.
  - Korea's Part 2 has it in the every-clear reward, and only in Cathedral (0.001 / 0.005, Master 0.01), Serca (0.001 / 0.005, Master 0.01, Nightmare 0.02) and Belgardin (0.001 / 0.01, Master 0.02, Nightmare 0.04). Older raids keep drop rows that no stage names.
  - The sure way: the bound one (66150110) for 1,000 Clear Medals, no limit, from 1490.
- The relic books are the item ids the market sells. Korea's Part 2: 10% in every Belgardin mode, in Serca Master, Nightmare and with companions from Hard, and in Cathedral Master; 5% in the other modes of these three; **no relic books in older raids**.
- No honing material in a raid has a chance, but the last gate's honing book is a draw of one of two, metallurgy or tailoring, without weights (Act 2 Hard and all from Act 3 up; `income.py` leaves such pools out).
- vairgrys.fyi has nothing we can't read: every gate of both its pages matches the client (133 NA, 86 Korean), except a quest item and a 0 gold row it leaves out, and how Argos' accessories are listed (silver in Korea, which it adds to the rest). It takes the rows of a pool as given too, without odds. It counts the title item once.

## Ark Grid cores

Raids from Act 4 up give cores at every gate with the free clear, and as many again in the bonus chest. **Raids do not all share one distribution:** each core is a draw of one of three smart drops (`DropBase.SmartDropIndex`), whose `SmartDrop` row names a pool for a success and one for a failure. The client has the pools, not the rates. **The rates are Korea's** (page 아크그리드 코어, 2026-12-23, with the same three draws and pools); the West's are taken to be the same (the user).

| Draw | Where (West) | Epic | Legendary | Relic | Ancient | Sure |
| --- | --- | --- | --- | --- | --- | --- |
| A, 9240 | Act 4, Kazeros and Serca Normal and Solo, Horizon 1 | 66.9% | 30.03% | 3% | 0.07% | legendary or better after 6 epics in a row |
| B, 9241 | Act 4, Kazeros and Serca Hard, Serca Nightmare, Horizon 2 and 3, Belgardin Normal and Solo | | 90% | 9% | 1% | relic or better after 29 legendaries in a row |
| C, 9246 | Belgardin Hard and Nightmare | | 84% | 14% | 2% | ancient after 69 others in a row |

- **In the long run, the sure ones counted in:** A 64.8 / 31.9 / 3.19 / 0.074%, B 89.6 / 9.4 / 1.04%, C 83.4 / 13.9 / 2.64%. What a streak is counted over (character or roster, bonus chests or not) is not known.
- **Recorded in the West,** 103 cores of 27 gates and 6 bonus chests: B 74 legendary and 4 relic, C 21 and 4. C fits. B is low, 4 relic or better where 8.2 are expected (as few or fewer comes up about 1 in 20 times): to be looked at again with more cores.
- **Chests with the same draws:** Ancient - Epic Core Chest and the 1,710 event chest (A), Ancient - Legendary Core Chest and the 1,720 and 1,730 event chests (B).
- **Crafted core chests** (Order or Chaos Sun, Moon, Star Core Chest I to VI): 95% relic, 5% ancient in Korea.
- An item id's last digit is the core's rarity, 3 epic to 6 ancient.

## Guardian Raids

One draw (rested: two). Named by no table. The averages are the community's:

| | Drop | Silver (mean) | Level 1 gems | Accessories | Bracelets | Astrogems | Luminous Gem Shards |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Argeos 1640 | 52074001 | 34,998 | 3 at 90% | 10 relic | 2 at 71.5%, relic | none | 5 |
| Skolakia 1680 | 52075001 | 39,500 | 5 at 88% | 15 relic or ancient | 2 at 71.5%, relic or ancient | none | 10 |
| Drextalas 1700 | 52076001 | 45,000 | 6 at 82% | 10 ancient | 2 at 57%, ancient | 2 at 75% | 15 |
| Krathios 1720 | 52077001 | 50,000 | 7 at 93% | 15 ancient | 2 at 75% | 4 at 89.4% | 20 |
| Shade I 1730 | 52078001 | 55,000 | 10 chests, 1 more at 60% | 15 ancient | 2 | 4 at 89.4% | 35 |
| Shade II 1750 | 52079001 | 57,501 | 10 chests, 2 more at 90% | 15 ancient | 2, 1 more at 25% | 4 at 89.4% | 40 |
| Shade III 1770 | 52081001 | 60,000 | 5 level 2 chests, 1 more at 20% | 15 ancient | 2, 1 more at 50% | 4 at 89.4% | 60 |

- **All of them:** Great Stone of Soaring 2 at 68.57%, legendary or relic book 11.4%, the guardian's card (Shade: a card selection pack) 4%, and a rune by a smart drop (9223, Shade 9245) whose rate is hidden (none in 12 recorded draws).
- **Beside each set:** ...012 the Fate Ember, 5.71%. The four before the Shades also have ...011, the first clear (`RaidNormal`), whose chest holds ...003, and ...002, a 0.4% rune with an unknown trigger.

## Kurzan Front and Chaos Rift

- **Clear reward:** `ReverseRuin.OnClearRewardDropIndex` (stage type 3 is Kurzan Front, 4 the rift), 51805036 to 51805043: silver, shards, a 15% roll of 100 destruction or guardian stones (or a mount, left out below), a 7% legendary or relic book.
- **Per monster:** 518020XX to 518023XX by `Npc.Grade` 1, 2, 4 and 5; XX 36 to 40 for Kurzan Front 1640 to 1720, 41 to 43 for the rift 1730 to 1770. Named by no table. The four give everything in the proportions 1 : 2 : 21.4 : 64.3 a kill.
- **A run is 20,000 points** (`ReverseRuin.ClearPoint`, the same at every stage). A kill gives 7, 14, 150 or 450 for grades 1, 2, 4 and 5 (seen in 8 recorded runs, not in the client), the proportions of the odds. So **a run's average is 20,000 / 7 = 2,857 rolls of the grade 1 set, whatever is killed,** plus the clear reward. What the last hit kills beyond the 20,000 drops too (0 to 3% more); what is still alive then vanishes without drops.
- **Fate Ember chance:** 514020XX to 514023XX, same XX and grades: 0.005, 0.01, 0.107, 0.321% at every level. That is 1/7 of an ember a run on average, 2/7 = 0.286 rested if it is drawn twice like the rest. A player's log has 0.243 (2025) and 0.312 (2026) a rested run, guardians perhaps included (`research/income/COMMUNITY TABLES.md`); Inven's old sample has half as many.
- **Fate Ember prizes:** one of a pool by level, 514000036 to 514000043, shared with the guardian of that level (17 at 1770, its least gold 50,000). Their weights are not in the client: the pools are named only by the drops, without odds.
- **Checked:** 2,095 drops in those runs (six rested, two not; rift 1770 and one 1730) where this gives 2,060, each kind within about 1 sd. With nothing fitted it also gives Tylobic's averages at every level, within 8% (shards 22%):

| Unrested run | Leapstones | Both stones | Shards | Silver |
| --- | --- | --- | --- | --- |
| Kurzan 1640 | 22 (Tylobic 21) | 1,249 (1,300) | 21,072 (17,767) | 174,971 (175,468) |
| 1660 | 28 (27) | 1,391 (1,515) | 28,164 (23,100) | 187,329 (180,143) |
| 1680 | 36 (35) | 1,718 (1,749) | 31,182 (33,684) | 193,850 (197,508) |
| 1700 | 42 (41) | 2,196 (2,301) | 34,908 (33,510) | 199,771 (192,386) |
| 1720 | 48 (48) | 2,799 (2,855) | 38,498 (42,654) | 206,679 (200,158) |
| Rift 1730 | 16 (16) | 1,409 (1,348) | 40,772 (42,447) | 212,557 (211,350) |
| 1750 | 20 (21) | 1,569 (1,537) | 54,563 (52,297) | 218,379 (232,565) |
| 1770 | 26 (27) | 1,948 (1,891) | 60,230 (63,747) | 225,086 (232,871) |

  The stones are one pool without weights: 1 destruction to 3 guardian (178 of 721 recorded drops; Tylobic and LoaGuard the same in the rift).

  Also 1.25 cards, 0.07 legendary or relic books, 0.143 Fate Embers, and astrogems: 1.4 at 1700, 2.6 from 1720.
- **Sand of Trial and cube tickets** are smart drops of the grade 5 set (9105 to 9108 tickets, 9109 sand) with `Ratio` 0: the client hides their rate. One sand in 8 runs (48 such monsters); the community has 0.2 a run. Chaos content has no gems any more.

## Rest bonus and dispatch

**The rest bonus is a second, separate draw of everything.** For the clear reward the client says so (`OnClearRewardRestBonusDropIndex` names the same drop); the rest is from recorded runs. A guardian's reward screen lists two whole draws (6 rested guardians: 15 accessories, the shards and 2 silver bags in each of the 12), a rested rift's clear reward is twice an unrested one's, and its monsters drop twice as much. The guardian ember (5.71%) did not fall in the 12 draws.

- **`TownDispatchMission`** (dispatching instead of playing) gives less than a run's average: Shade III 58403400 to 450, 90% of it; rift 1770 58461700 to 730, 90% of the stones and leapstones, 75% of the shards, 72% of the silver, Sand of Trial at 10%.

## Chaos Gate and Sevek Atun

In `NpcDrop` (`DropIndexNormal1` to `3` by NPC):

- **Chaos Gate:** 70600003, by tier 10014470 to 10014530. 10014510 is LoaGuard's 1730 and 10014530 its 1770, item for item; the levels of the others are not stored. 70600011 is a second set of bosses, with 5,000 to 12,000 gold at these tiers; how often they come is not known.
- **Sevek Atun:** within 5% of LoaGuard at 1770 (1,000 destruction and 3,000 guardian crystals, 60 great leapstones on average). 70160500 by item level (a legendary or relic book for certain among it), 70160520 a relic book for certain and a 20% card pack; whether both are given on every kill is not known.

## Haal's Hourglass

Levels 1 to 3 are `ClassifyIndex` 10044010, 10044020, 10044030.

- **Clear reward, fixed:** 73230201, 73230211, 73230221, named by no table. The community's numbers, before the sands (x (1 + sands), community):

| Level | Gem chests | Great leapstones | Each breath | Silver (mean) | Besides |
| --- | --- | --- | --- | --- | --- |
| 1 | 15 of level 2 | 10 | 10 | 200,000 | 5 Creation Fragments, 2 Soul Leaves, engraving pouch 1 |
| 2 | 6 of level 3 | 12 | 12 | 210,000 | 5 Creation Fragments, 1 Eternity Essence, engraving pouch 2 |
| 3 | 7 of level 3 | 15 | 14 | 220,000 | 6 Creation Fragments, engraving pouch 3 |

- **Treasure monster** (the game's hint: "someone wandering Haal's Hourglass carrying treasure"): a run is one of 9 sets of three bosses, and can have one monster more. `ModHourglass` has 54 rows a level, one drawn a run (inferred) by `WaveStepChance` (sum 9,000): set in `NpcWaveIndex`, the extra in `NpcWaveHidden` where `HiddenWaveChance` is set. None 79.6%; Lost Tooki King, Full Giant Slime, Sparkling Crystal Dragon and Greedy Tuturi 5% each; Light Shining Treasure Chest 0.4%. Who is who: `NpcWave.MonsterGroup`, then `NpcWaveGroup.Index`. When it comes is not stored; the user: only at the last boss.
- **Its loot (`NpcDrop`), fixed,** at levels 1 / 2 / 3:

| Monster | Gems | Besides |
| --- | --- | --- |
| Full Giant Slime | 9 level 3 / 4 level 4 / 3 level 5 (73240001) | nothing |
| Lost Tooki King | the same | 50 / 50 / 60 platinum coins (73240101) |
| Greedy Tuturi | the same | 20 / 30 / 45 great leapstones (73240301) |
| Sparkling Crystal Dragon | the same | lava 15 / 25 / 40, glacier 15 / 65 / 0 breath (73240401) |
| Light Shining Treasure Chest | 9 level 5 / 12 level 5 / 5 level 6 (73240501) | 725 / 725 / 1,000 coins, 50 / 50 / 60 of each breath, 200 / 240 / 300 great leapstones |

- 73240111, 73240411 and 73240511 are smaller sets of the same kinds, named by no table. Sands don't raise the treasure monster's loot, only the clear reward (the user, from memory; not checked in a run). The Ebony Cube's lucky rooms (`ModCube`, `..._lucky_...`) use the same five monsters with their own tiers and chances; its tiers were not looked into (probably 10031060 to 10031090).

## Odds of random chests

**The client has none.** `RandomBoxEntity` lists what a random chest (`RandomBoxBase.Type` 2, 719 of them) can give, without a weight. Proof: the Dark Honing Materials Chest (61105734) has uneven official odds, and its rows have the same fields as any other chest's.

- **Where the game publishes odds, the chest says so:** `RandomBoxBase.ComponentDescProbability` is set (106 random chests in the West, 123 in Korea; mostly sold for money). The raid exchange chests and the crafted Astrogem Random Chest have it empty.
- **Official pages:** Korea's, `https://m-lostark.game.onstove.com/Probability/<name>`, 34 pages, copies in `ignored/part2_kr/txt/p_*.txt`. The West's one page (`https://www.playlostark.com/en-us/forward-link?id=odds`) has gems, cards, rapport and skins, no honing materials or astrogems.
- **The one honing chest with odds, Dark (Thaemine Extreme, page 이벤트 제작):** destruction, guardian, shards, leapstones 19.8864% each; lava and glacier 8.5227% each; metallurgy 0.5682%, tailoring 2.8409%. So the plain materials are even among themselves, and so are the breaths. A hint that the raid chests are even too, no more.
- **Astrogem chests** (page 젬 상자): by type 30 / 15 / 5% in each of order (Stability, Solidity, Immutability) and chaos (Corrosion, Distortion, Destruction), whatever the rarity; uncommon to epic 80 / 15 / 5%, rare to epic 90 / 10%. **Dropped astrogems have the same types:** 102 of chaos runs and guardians were 33 / 11 / 6 and 32 / 16 / 4 (chi² 1.9 on 5 degrees of freedom; even odds 47.5). Whether the crafted Astrogem Random Chest uses these is not known.
- No player's test of the raid chests was found (Inven's cost table assumes even odds). About 200 openings would show an outcome of 25% to within 6 points.
- `DropEntity.DisplayRatio` holds shown odds of a few lucky boxes (3 in the West) and of new content in Korea.

## Probably uneven

To be looked at again with more data; counts of 2026-12-30.

- **Honing support chests** (lava or glacier breath): the user thinks most are not even. Too few openings to tell, lava / glacier: Specter's pouch 2 / 5, Agonizing pouch 4 / 2, Tier 4 Breath Chest 1 / 5.

## Not in the client

Don't search for these again without a new patch to look in.

- **Points a chaos dungeon monster gives** ("Kurzan Front and Chaos Rift" has them from recorded runs). `ChaosDungeonTier`, `ChaosDungeonSchedule` and 103 other tables ship empty, and `PropDrop` keeps only its `Classify*` columns.
- **Weights of prizes inside a pool** (Fate Embers, books, cards), and the rates of Sand of Trial and cube tickets.
- **Amounts of the Ebony Cube:** `ContentsRewardDisplay` has placeholder counts of 1. Not looked for among the drops named by no table, where the hourglass's were.
