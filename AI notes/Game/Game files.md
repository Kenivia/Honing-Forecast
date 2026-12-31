# Game files

How to read the installed game's own data (items, drops, skills, costs, texts, icons) at any version, and what to do after a patch. The scripts are in `scanner_setup/game_files`; those that turn tables into the site's and scanner's data are in `Game/Generated data.md`. `scanner_setup/codex` (old downloads from lostarkcodex.com) is read by nothing.

## Reading the game files

Read through `game.py` or `history.py`, **never by a path under `snapshots/`**: that folder is a cache which may be empty. Do not extract the installed client just to read it; `pnpm run check-game-files` stores it.

**Pick the client first.** `python scanner_setup/game_files/history.py list` has them.

| Client | What it is | How |
| --- | --- | --- |
| the scanner's | what the tracked scanner files were made from; can be patches behind | `game.py` as it is (reads `tables/`, `atlas/`) |
| `latest` | the newest NA client stored: what is live, if `check-game-files` ran since the last patch | `CLIENT=latest` |
| a tag | any stored one, the Korean Part 2 client (`kr-2026-12-23`) among them | `CLIENT=<tag>` |

```python
import sys
sys.path.insert(0, "scanner_setup/game_files")  # from the repo root
import game, history

game.table("Item").execute("select * from Item where PrimaryKey = 66110225").fetchone()  # sqlite3.Row
game.load_index(); game.text(key); game.box(item_id); game.icon_art("use_12_85")
old, new = (history.table(tag, "Item") for tag in ("2026-12-08", "latest"))  # several clients at once
history.file("latest", "XmlData/IconInfo.loa")  # any other file, by the end of its path
```

- `CLIENT` is read when `game` is imported (`CLIENT=latest python ...` in bash, `$env:CLIENT='latest'` in PowerShell, which stays set). It works for every script on `game.py`, but **a generator still writes its usual tracked file**: with an old client that puts old data there, so look at the `git diff`.
- `game.table` without `CLIENT` has only the tables listed in `extract/Program.cs`. The history has all of a client's (nearly 1000), so look there with `CLIENT=latest` before adding to that list. To find one, `history.tree(tag)` has every path: a table is `.../TableData/EFTable_<name>.db/<name>.jsonl`.
- The first read of a table restores it to `snapshots/<tag>/` (seconds; `GameMsg` and the first icon, which brings all sheets, take longest). Connections are read only: write nothing into `snapshots/`.
- `TableData/KOR`, `DEV` and `jss` hold other versions of some tables under the same names. `table` takes the one in `TableData` itself.
- The Korean client's `GameMsg` has no English and lower-case keys, and it has no icon sheets, so `game.text`, `load_index` and `icon_art` do not work on it: use `history.table` as `research/combat-power-gate/data/weights.py` does.
- `fonts.py` reads the scanner's client only.

## Checking for a patch

`pnpm run check-game-files` (`check.py`, about a minute) says whether the installed client has anything that changes the scanner. It runs `extract.py`, `chests.py`, `decoys.py` and `fonts.py` into `scanner_setup/game_files/check/` (`GAME_FILES` and `TEMPLATES` point `game.py` there) and compares with the tracked files, so nothing is touched until its question is answered with "y".

- **"y" does steps 1 to 5 below.** The site's generators and the checks stay by hand.
- **Whatever the answer, a Steam build the history does not have is stored there**; decrypting starts while the question waits.
- **What needs a look by hand** is listed apart: a material of `items.json` with other art, rarity or no item, and new items drawn like a material or of its category. After a "y" the new client is what the next check compares with, so **these are not listed again**.
- **Expired chests** are told from a patch by running `chests.py` on `tables/` too, so `tables/` has to be the client the tracked files came from: running `extract.py` alone breaks that.
- A build with nothing found is kept in `checked.txt` with a hash of the templates and not looked at twice (`--force` does). Exit code 1: something was found and not put in.
- It cannot see a change to how the game draws its windows (anchors, tooltips): that is `pnpm scanner-check` on a new capture.

## The history

Every client is a commit in the bare git repo `scanner_setup/game_files/history/` (local, gitignored, **no copy anywhere else**; commits there are allowed), through `history.py`, whose docstring has the commands (`list`, `diff`, `restore`, `import`, `verify`). NA clients are on branch `na`, the Korean one on `kr`. A tag is a client: a date for the imported ones, `<date>-b<Steam build>` for those `check.py` stores.

- **To read an old client by hand**, `history.py restore <tag> [part of a path]...` writes it into `snapshots/<tag>/` (`restore 2026-12-20 _Item.db` for one table), laid out as `decrypted/<archive>/...` and `extracted/atlas/`. That folder can be deleted again.
- **What a patch changed:** `history.py diff <tag> <tag>` counts rows by table; `git -C scanner_setup/game_files/history diff <tag> <tag> -- '*/Item.jsonl'` shows them.
- **Tables are text there**, a row a line with `schema.json`, so git keeps only changed rows. A restored `.db` has the same schema, rows and row ids, not the same bytes. Everything else is byte for byte.
- **Not stored:** the encrypted `.lpk`s (except the Korean `data4.lpk`, never decrypted), and `extracted/tables` and `fonts`, copies of files in `decrypted/`.
- Old snapshot folders are the user's to delete, once `verify` has passed.
- `dump_all/` is the program that decrypts whole archives.

## After a patch

Every generated file comes from the installed client, so run them all again, in this order, and read the `git diff` of what they write. Details of steps 3, 4 and 6 to 8: `Game/Generated data.md`.

1. `python scanner_setup/game_files/extract.py` (tables, fonts, icon sheets). `check.py` stores the client; `history.py diff` says what the patch added.
2. `fonts.py`: the fonts for the slot-number reader (`public/fonts/`).
3. `chests.py`.
4. `decoys.py`.
5. `python scanner_setup/templates/make_msg_pack.py`, then `pnpm run wasm` (the tables are compiled in).
6. `bonus_chests.py`.
7. In `scripts/game_files/`: `honing.py`, `paradise.py`, `income.py`, `exchanges.py`, `equipment_icons.py`, `shop_items.py`, `combat_power.py`.
8. `hell_keys.py`, if `paradise.json` or the Hell rules changed.
9. Check: `pnpm scanner-check`, a suite `cmp` against the last reference run, `pnpm test:rust` (honing constants), and the pages that show the generated data.

A new content usually needs more than a re-run. A new material goes into `items.json` (with aliases) before `chests.py`; a new event shop into `EVENT_SHOPS` of `income.py`; `paradise.py` picks up a new season by itself. Anything new the client added (a box kind, a column, a `ClassifyType`) is worth a look against the rules of the generators. Private steps: `AI notes/ignored/`.

**Where the files stand (checked 2026-12-25):** the `Item` table in `tables/` matches client `2026-12-08`, while the history also has `2026-12-20` (the 2026-12-16 patch, new chests) and a `2026-12-24` build. The scanner's and site's generators are still to be run for them (the user put that off).

## Setup: what extracts

None of this is tracked; `scanner_setup/game_files/reader/` is ignored whole.

- **lostark-explorer** (github.com/Poyoanon/lostark-explorer), unpacked at `reader/lostark-explorer-main/lostark-explorer-main`. Its Core library holds the NA/EU keys and reads `.lpk`. Its CLI only inspects and patches, so `extract/` is a small C# program on top of Core. Core targets .NET 8 and builds with the .NET 10 SDK.
- **The Lost Ark build of umodel** at `reader/umodel/umodel_lostark_v7.exe`: linked from the first page of the Lost Ark thread on gildor.org (topic 3055), a Google Drive zip with only the exe. The stock umodel does not open Lost Ark packages. It complains that `SDL2.dll` is missing, but what it loads is the x64 `SDL2.dll` from libsdl's releases **renamed to `SDL2_64.dll`**. It is on the allow list in `.claude/settings.json`, since Claude Code will not run a downloaded exe on its own.
- The game in its Steam folder, or the folder given to `extract.py`. No elevation needed.

## What extract.py writes

All under `scanner_setup/game_files/`:

- **`tables/`**: the SQLite tables named in `extract/Program.cs` (from `EFGame/data2.lpk`, decrypted) and `IconInfo.loa` (`data3.lpk`). A script that needs another table adds it there.
- **`fonts/`**: everything under `Binaries/Fonts` of `font.lpk`: the fonts and a `FontMap.xml` per language folder, mapping the UI's text styles to files (the root's is Korean). `fonts.py` cuts each language's main style (`$YG760`) down to "0123456789+" into `public/fonts/<Language>.ttf`, which is shipped and tracked (`Screen scanner/Pipeline.md`).
- **`atlas/`**: the textures of the `EFUI_IconAtlas_*` packages as PNG, `<package>/Texture2D/<sheet>.png`. One package (A to Z) at a time, since umodel has crashed on the wildcard. It takes a package by its real name only with `-nameresolve`; on disk the names are scrambled.

Vite watches the whole project, so big folders are in `server.watch.ignored` in `vite.config.ts`.

## The tables

Every table has `PrimaryKey` and `SecondaryKey`; text columns hold keys into `GameMsg`.

### What a number means

**Look a column's numbers up before guessing or looking in game:** `python scanner_setup/game_files/enums.py AcquireLimit Shop` lists a table's columns with each value's name and count (2 s; `--client` for Korea's, `--find <word>` to search). From a script: `enums.enum("moneytype")[2]`.

- **The source is `EFGameMsg_Enums.xml`** (`decrypted/data1/Common/StringData`, both clients): 2,053 enums, 22,239 named values. The names are the developers' English, plain enough to read (`weekly`, `permanent`, `on_pickup`, `extreme_hard`).
- **Which column uses which enum is stored nowhere.** Mostly it is `<table><column>` or `<column>`; `KNOWN` in `enums.py` has the others. A `?` in the output is a guess by name.
- **UI text of a value:** `GameMsg` key `tip.name.enum_<enum>_<value>`. The key is there for nearly all, a text for only a tenth.
- **`ClassifyType` is `contentsmasktype`:** what kind of content switches the row on (21 event, 42 reward, 35 cash shop, 19 item, 39 stronghold). Whether a `ClassifyIndex` is on, by region: `RegionMatrix` (`Game/Client map.md`, "Is it live?"). What it stands for is not in the client.
- **Money has two numberings:** `moneytype` in drops and items (1 is silver, though named `gold`; 2 `trade_gold` is gold), `shopbartertype` in shops (3 item, 7 gold, 14 free).
- `ErrorDef_filtered.enc` beside it is not decrypted.

### The tables we use

- **`Item`**: `Name` and `Desc` are text keys, `Grade` is the rarity (0 common to 7 sidereal; 9 is sidereal too), `Icon` and `IconIndex` name the art, `Tier`, `ReUseBalanceLevel` (the item level asked for), `Category`, `GainMoneyType` and `UseGainCount`.
  - Binding is `BindType` / `BindTarget`: 0/0 tradable, 2/1 character, 2/2 roster (`BindType` 1 binds when equipped, skins only). `EnableMarket` is whether it can be listed.
  - Expiry: `ExpireType` 0 none, 3 a fixed date in `ExpireDeadline` (`2026-10-14-10`; UTC by the one tooltip compared), 1 a duration in `ExpireTime` seconds, 5 `on_next_oper` and 6 `on_abs_sched` (not looked at). The expiring item has the plain one's art, "[Event]" in its title and a clock on its slot (seen for type 3). One title is several rows with different deadlines, so a title says that a stack expires, not when.
- **`GameMsg`**: a table per language, `GameMsg_English` with `KEY` and `MSG`, with markup that `game.text` strips.
- **`RandomBoxBase`**: a row per chest, keyed by item id (a few keys are of no item). `Type`: 3 select one, 2 random, 0 and 1 obtain all (a few say otherwise in `ComponentDesc`, which nothing reads). Contents are under `RandomBoxEntityId`, or else `DropIndex`.
- **`RandomBoxEntity`**: the choices, one row each: `NormalId`, `NormalMinCount`. It has no index, so `game.box_entities` reads it once.
- **`DropBase`, `DropEntity`**: `DropBase` by `DropIndex`, then `DropEntity` by its `EntityIndex`. **The amount is `NormalMinCount` to `NormalMaxCount`, times `DropBase.Repetition`.** They differ for silver, shards and stones of open content (max about 1.35 times min): **use the mean**, the minimum alone is 15% low. Raids are fixed (24 old rows aside).
  - **`DropBase.Ratio` is the row's chance in %, rolled once per `Repetition`,** each row by itself. Below 100 it is a real chance (`Game/Drop tables.md`). `game.box` returns it; `bonus_chests.py` and the `drop` of `income.py` and `paradise.py` don't read it, as no material or gold in raids or Paradise has one.
  - An entity of several rows is a draw of one, without weights. **Don't take the rows as equally likely:** destruction and guardian stones are one pool of two and fall about 1 to 3 (143 to 420 in 8 runs). Several pools (852030000, 852040000, 852050000 to 852050300) hold the same 43 legendary and 43 relic books and otherwise look the same, which hints at weights only the server has.
  - Rows can be gated by item level (`MinEquipLevel`, `MaxEquipLevel`, inclusive; matching rows add up), and in Korea's Part 2 by reward CP (`Min/MaxRewardBattlePointGrade`). Without either, `ClassifyIndex` tells the tiers of a content apart.
- **`Money`**: a content with no `NormalId` is a currency, `NormalMoneyType` into here (18 Destiny Shard, 14 Honor Shard, 2 gold, 1 silver). Its icon is the large item art; the small coins the game's windows and HUD draw are not in the icon atlases (probably in UI packages `extract.py` does not pull).
- Contents that differ by class sit in one column per class (each ending in `Id`) with `NormalId` 0: a filled column is a class that gets the row. `game.box` returns them apart. Rows carry `ClassifyType`/`ClassifyIndex`, which gate them on an event or content.
- Honing (`ItemEnhanceCommon`, `ItemQualityOption`, `ItemEnhanceMaterial`): `Game/Honing data in the game files.md`.

## Icons

An icon is named `<Icon>_<IconIndex>` in lower case (`use_12_91`). `IconInfo.loa` lists each with its sheet and rectangle. **The index is not a position**: the sheets are packed, and `money_15` is on `money_0`.

- The file is a 16-byte header with the count at offset 12, then per icon: name (`Use_12_91.png`), sheet, x, y, width, height, language, a key and an int. A string is a 4-byte length and that many bytes ending in a NUL; an empty one is the length alone. A key (`DecI`) means the icon is encrypted, on a sheet the packages lack (art of unreleased things): `game.icon_info` leaves it out, `game.icon_list` names it.
- Item icons are 64 px on 1024 px sheets, or 128 px (`shop_icon_*`). The art is lossless. A few icons that items name are on no sheet.
- An icon with text on it has a sheet per language, `<icon>_usa_english`; `game.icon_art` takes that one.

## Income in the client

- **Raid clear rewards:** `StagePerReward.RewardDropIndex` (the free clear), `UnlimitRewardDropIndex` (accessories, stones, bracelets, cards on every clear; in Korea's Part 2 all but the gold), with cores, books and Sidereal Energy in the free clear's, `PaidRewardDropIndex` (the bonus chest), `FirstClearRewardDropIndex` (the title item, on every gate's row). Checked against vairgrys.fyi/raid_rewards, which reads the same rows (`Game/Drop tables.md`, "Raids"). **A gold entity's band is `DropEntity.NormalType`**: 2 tradable, 4 roster bound, 5 character bound (`trade_gold`, `bound_gold`, `bound_gold_pc`). The limit of 3 gold raids a week per character is `ZoneEpicGate.GoldRewardGroupId` 50001 / `GoldRewardGroupLimitCount`; the 6 gold-earning characters are in `GameMsg` text only.
- **Paradise Hell:** descents per key `TrinityInferno.JumpCount`, key transmutes `TrinityInfernoKeyTrans`, altars and the risky descent `TrinityInfernoEvent`, altar weights `TrinityInfernoLucky` (`SecondaryKey` is `trinityinfernoluckytype`: 0 extra descent, 1 extra chest, 2 Wealth, 3 at least 16 floors, 4 extra life), Wealth chance `TrinityInfernoReward.PlentyPropRatio`. Descents are uniform 1 to 20 by `GameMsg`.
- **Paradise Crucible:** `TrinityDivine` (season 4 is `PrimaryKey` 4002, stage in `SecondaryKey`, unlock date in `ContentsOpen*`, 0 for open at the start), rewards in `TrinityDivineEnergyPhase`, season dates in `ContentsSeason`. `DivineWeeklyReward` is the same leftover list on every stage. Weekly ranking chests are in `UnityRankingBase` (`PrimaryKey` 3).
- **Playtime reward:** `PCRoomDailyReward`, six rows by minutes, no dates or item levels.
- **Weekly mission rewards:** `GuideWeeklyMissionReward` (four choices per band; which band is which item level is not stored), points from `GuideMission`.
- **Shops:** `DirectShop` (by `ShopMetaId`; `DirectShopMeta` has event dates), costs in `BarterType` / `BarterItemIndex` / `BarterQuantity`, `ConditionType1` item level and `ConditionType2` guild research, limits in `AcquireLimit` or `PurchaseLimit`. Guild, Clear Medal, Gold, coin and event shops are all there. Event token drops are in `EventContentsReward`.
- **Raid exchanges** are not in `DirectShop` but in `ItemAssembly` (the newer raids) and `Shop` (the older). What they sell, how limits read, tokens: `Game/Exchanges.md`.

## Part 2 tables

`kr-2026-12-23` in the history is the Korean client of the Part 2 patch. Korean archives need other keys (profile `KrPart2` in the gitignored reader); `data4` is there but not decrypted; `GameMsg` keys are lower case, unlike in the tables naming them. Nothing of the scanner reads it; the core's Part 2 constants come from it by way of `research/combat-power-gate/data/tables.json` (`scripts/game_files/honing_part2.py`).

- **`BattlePoint`**: combat power (`research/combat-power-gate/README.md`, "CP in the client").
- **`ItemEquipSlotEnhance`, `...Option`**: honing by slot, costs and what a level gives.
- **`ItemEnhanceSecond`**, its `Option` and `EstherMaterial`: polishing.
- **`ItemEquipSlotEnchant`**, its `Option`, `GradeGroup`, `OptionGroup`: infusion. **`ItemEquipSlotEnchantScroll`**: what each scroll holds.
- **`ZoneEpicGateCompanion`**: the raid modes with companions, keyed like `ZoneEpicGate`. **Its `StagePerRewardId` is the only link to their rewards** (Belgardin 224016 to 224018, Serca 223016 to 223018, Cathedral 202128 to 202130): all gold character bound, no Sidereal Energy. `ZoneEpicGate`'s own row, with `Companion` 1, is the party mode.
- **`EngraveSlotEnhance`**: engraving slots. **`CompanionPCEffect`**: base attack from companions.
- **`Consecration*`**: there, but empty.

## Not in the client

Don't search for these again without a new patch to look in. For drops: `Game/Drop tables.md`, same heading.

- **Mari's Secret Shop and cash shop listings:** only UI text; the server sends the stock.
- **Contents of old gear chests, "Raid: Ur'nil", "Illusion Gift Chest", "Cryptic Treasure Chest", "Weekly Purification Mission Reward Chest III":** chests by category with no `RandomBoxBase` row (128 live items), in none of the tables searched.
- **Login track (attendance) rewards:** only UI text. `PremiumAccountDailyReward` is the paid Daily Perks.
- **Free shop items** (guild "free" weekly rewards): no `DirectShop` row has a price of 0.
