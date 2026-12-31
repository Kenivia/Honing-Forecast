# Client map

What the game's files hold, what we have used, and where to look first for something new. How to read them: `Game/Game files.md`. Counts: NA client 2026-12-24.

**"Used" means a note or script names the table,** not that every column is understood. "Guess" is from its name, its columns and, for about 50 of the larger ones, a row.

## How much is used

| | Used | Rest |
| --- | --- | --- |
| Tables with rows (691 besides the texts) | 75 | 616 |
| Their rows (2.75 M) | 21% | 79%, mostly combat numbers: `NpcStat` alone is 858,000 |

- **Texts** (`GameMsg`) are used, as are the enums and the icons.
- **103 tables of 795 are empty,** and 46 more have rows but no data columns: the server's own, stripped (`ChatPoint`, `NpcExtraDrop`, `PropDrop`, `DropDist`, `DropOptionValue`, `DropMoney`, `LifeTierBalance`, ...). Nothing to find there; two more signs that odds stay on the server.
- For honing, income and exchanges the used part is most of what matters. The largest gap is combat: what skills do.

## Tables we could use

| Table | What it gives | Checked |
| --- | --- | --- |
| **`RegionMatrix`** | `PrimaryKey` / `SecondaryKey` are a `ClassifyType` / `ClassifyIndex`: whether that content is on, for this client (`Enabled`) and each region (`KOREnabled`, `USAEnabled`, ...) | yes, below |
| **`ItemDictionaryAcquisition`** | where an item comes from, as text keys (raid, mode, NPC) | yes: Agony Thorn lists Serca Hard and Nightmare, the workshop, Clear Medals |
| `ItemUsageInformation` | what an item is used for | a row |
| `PeriodReward` | the weekly reward limits, with Korean descriptions | yes |
| `StagePerRewardBoost`, `PaidServiceFeature` | extra raid rewards under conditions; what the paid perks do | columns |
| `MarketMaxPrice`, `MarketMaxPriceGroup`, `MarketProduct` | price caps and what can be listed | columns |
| `Calendar`, `ContentsTimeTable`, `WorldEvent` | content schedules | columns |
| `YozPotEntity` | skin jar odds (`Ratio`) | columns |
| `Skill`, `SkillEffect`, `SkillFeature` (tripods), `CombatEffect`, `AbilityFeature` (engravings), `ArkPassiveOption`, `ItemGradeOptionStatic`, `ItemSet` | what a damage model would need | columns |
| `NpcStat`, `NpcBalance` | monsters' HP and defence by level | columns |

### Is it live?

`RegionMatrix` answers it. Every gated row of the nine tables checked (shops, drops, crafting, items, ...) is switched on in the client it ships with: **a row that is there is on for that region.** Only `ZoneEpicGate` also keeps rows that are off (25): check it before calling a raid mode live.

- **Checked with the Extreme raids:** Act 1 to 3 are off, Denouement Normal and Hard on, its Nightmare off by its second index (cancelled in the West). In Korea's client all are off.
- It is the state on the day of the build, so an event's end date is elsewhere (`DirectShopMeta`, the token's `ExpireDeadline`).
- **817 entries are on for Korea and off for the West** (238 events, 65 rewards, 36 raids): a list of what may come. What an index stands for is written nowhere (`Comment` is blank): find the tables that use it.

## The other tables, by subject

| Subject | Unused tables | Rows | Mostly |
| --- | --- | --- | --- |
| Monsters and NPCs | 55 | 1,007,000 | stats, AI, spawn groups, rapport |
| Skills, buffs, engravings | 65 | 542,000 | skill effects, tripods, stat scaling |
| Items, older gear systems | 88 | 244,000 | transcendence, sets, fixed stats, Paradise orbs |
| Looks, camera, interface, chat | 78 | 151,000 | word filter, fonts, footsteps, map symbols |
| Market, cash shop, passes, boosts | 51 | 108,000 | preset characters of events, price caps |
| Raids, zones, schedules | 98 | 53,000 | secret dungeons, MVP, calendar |
| Life skills, sailing, stronghold, guild, cards | 131 | 36,000 | achievements, research, pets |
| Quests, tutorials | 31 | 19,000 | |
| PvP | 19 | 1,100 | |

Grouped by the start of their names, so a few sit in the wrong row.

## Beside the tables

| Where | What | State |
| --- | --- | --- |
| `data1` | 18,100 projectiles, 12,714 NPC functions, 4,095 quests (`.loa`) | stored, unread |
| `data3`, `data4` | 4,414 action sets, 5,900 effect and sound files, 60,000 look files | stored, unread; only `IconInfo.loa` used |
| `leveldata1.lpk`, `leveldata2.lpk` (1.1 GB) | about 1,000 maps: placement of monsters and props (`DeployData`), triggers, minimap, walkable area (`NaviMesh`) | the list was read, nothing extracted; not in the history. `ArchiveInspector` opens them |
| `ReleasePC/Packages` (34,000 `.upk`) | models, textures, levels, the interface's windows (guess) | only the icon atlases read, by umodel |
| `ReleasePC/WwiseAudioPackage`, `Movies` (381 `.ipk`, 12 GB) | sound; films | unread |
| `ReleasePC/*.u`, `Binaries` | the game's code | unread |
| `ErrorDef_filtered.enc` | error messages (guess) | encrypted |

Korea's Part 2 client: 816 tables, 741 with rows, 106 the West lacks (companions, polishing, infusion, sea fishing); what we use of them: `Game/Game files.md`, "Part 2 tables".

To count again, compare the table names in `history.tree(tag)` with those in the notes and scripts.
