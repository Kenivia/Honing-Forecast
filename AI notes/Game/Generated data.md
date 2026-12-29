# Generated data

The scripts that turn client tables into the scanner's and site's data. Reading the client, the patch check and the order to re-run in are in `Game/Game files.md`. `scanner_setup/game_files/game.py` is what they share (`table`, `text`, `box`, `listed`, `icon_info`, `icon_art`, `load_index`).

| Script | Writes |
| --- | --- |
| `scanner_setup/game_files/chests.py` | `scanner_setup/templates/chests.json`, `ChestIcons/` |
| `scanner_setup/game_files/decoys.py` | `decoys.json`, `DecoyIcons/` beside it |
| `scanner_setup/game_files/bonus_chests.py` | `frontend/Data/bonus_chests.json` |
| `scripts/game_files/honing.py` | the honing constants (`Game/Honing data in the game files.md`) |
| `scripts/game_files/paradise.py` | `frontend/Data/paradise.json` |
| `scripts/game_files/hell_keys.py` | `frontend/Data/hell_keys.json` |
| `scripts/game_files/income.py` | `frontend/Data/income.json` |
| `scripts/game_files/shop_items.py` | `frontend/Data/shop_items.json`, `public/Icons/Shop/` |
| `scripts/game_files/equipment_icons.py` | `public/Icons/Equipments/` |
| `scripts/game_files/combat_power.py` | `research/experiments/combat power/game_data.json` (research only: CP coefficients, cores, astrogems, gear stats, card sets, feasts and foods) |

## chests.py

Nothing is picked by hand. A chest is in the table when it opens, through any number of chests inside it, to a title of `scanner_setup/templates/items.json`. So adding a material (or an alias) there and running this again brings in the chests that hold it. The docstring has the row's fields.

**Which chests**

- **Gold and silver.** A chest that reaches no material is in only when everything it opens to, all the way down, is gold alone or silver alone (and nothing differs by class). One in for a material still lists its gold and silver.
- **What opens:** everything in `RandomBoxBase`, and bars of gold (`GainMoneyType` 1 silver or 2 gold with a `UseGainCount`), written as obtain-all chests of that much. A bar has no chest panel on its tooltip (`Screen scanner/Tooltips.md`, "Bars of gold").
- **`top`** rows can sit in a slot and get an icon template: English name, not past `ExpireDeadline` on the day the script runs, `Tier` 0 or 4 (1 to 3 are older tiers). Other rows are only there for being inside a top one.
- **Irrelevant by name:** a chest with "Cube" or "Engraving" in its title (`UNWANTED`) never counts as opening to a material, nor does one that only matters through such a chest. `UNWANTED_ICONS` drops by art the same way (five quest chests, three Conquest Campaign Upgrade Chests).
- **Irrelevant rows** (`irrelevant: true`): every other box drawn with the art and rarity of a top row, so that its slot can be told apart. English name, not expired, any tier, something listed. Their contents are what the tooltip lists. `by_class` ones hold every title any class has, and the reader only asks that each tooltip row be one of them; relevant rows keep a count, `extra`.
- **Not in the table:** chests the client has no contents for, irrelevant boxes with nothing listed, and relevant boxes of tiers 1 to 3. Such a slot reads as the chest it is drawn like and is set by hand.

**Rows and bands**

- **Items that read the same are one row** under the smallest id: same title, icon, rarity, kind, level, contents, `extra` and gold band. Chests are compared after those inside them were merged, so it loops until nothing merges. "(Bound)" is cut off titles. **A card is listed without "Card"**, as its tooltip does (`game.listed`).
- Some groups list the same rows and still open differently, because a chest inside is another one under the same title (the two "Trailblazer Supplies Chest: Crucible Level 3"). Where the icon matches too they end "Not included" in the manifest.
- **`binds`** is how the row's items are bound (a row is several items): the items that can sit in a slot, or all when none can. The scanner takes a chest's tradability from it (`Screen scanner/Tooltips.md`).
- **`content_binds`** is how each content is bound, since a content can be looser than its chest. Only "RosterBound" and "Tradable" are written.
  - **Gold always has an entry.** It is a currency with no item, so its band is the chest's: a bar's from `Item.Category` (`GOLD_BANDS`: 34300 plain and 34301/34302 deposit are "Tradable", 34303 roster, 34304 character), which agrees with every description. Any other chest's gold is "Tradable".
  - Looser contents occur only in obtain-all and random chests. No select-one has an option, however deep, looser than the chest.
- **Bars of one title can differ only in how their gold is bound** ("50,000 Gold Chest" is four items), so they are separate rows with `descs`, their English descriptions, which the tooltip reader tells them by.
- **`level`** is `ReUseBalanceLevel`; the game writes it across the slot.
- Art is cut lossless to `ChestIcons/<icon>.png`, 64 px. `make_msg_pack.py` names each template `<icon>@<rarity>`.

### Aliases in items.json

A material goes by other titles drawn alike ("[Event] ...", "... (Roster)", "... - Bound"), each with its own row carrying the material's icon, rarity and label. To find more, list the items sharing icon and rarity with a known material under another title. "Enhanced Metallurgy: Hellfire [19-20]" shares the book's art and is left out, not knowing what it is.

The Serca books are drawn with the Hellfire books' art (`use_12_218` weapon, `use_12_219` armour) on the ancient background, the Hellfire ones on relic. A template is one icon on one rarity, so they have their own icons "Serca Weapon Book" and "Serca Armor Book" in `templates/Icons`, cut from the atlas, and a `body` ("Weapon 12-15") like the Hellfire rows.

## decoys.py

Run after `chests.py` and after any change to `items.json`: a decoy is whatever is not ours. What the scanner does with them: `Screen scanner/Pipeline.md`, "Slots".

- **The pool** is every icon of a named item on every rarity some item has it on. The art and rarity of a material's own items are left out, since our material art is a lossy copy and would be its own decoy.
- **A decoy** renders within `NEAR` of one of our templates and under `SAME` (the same picture under another name), scored as the scanner scores a slot at 1080p. `NEAR` sits under the slot limit, so a slot scoring a little off its template is still covered.
- **A chest template's art on another rarity is a decoy however far** (under `SAME`): under the hover highlight such a slot can pass as the template, and only a decoy that wins on the next clean look undoes that. A few rarities of chest art are the same picture as a template and stay out.
- **A decoy is not known to be irrelevant, only not in our tables.** A chest that should count and is missing from `chests.json` becomes a decoy, and is then refused where before it was only unrecognised.
- It uses `find_icon.py`'s icon cache.

## Bonus chests

After a raid gate the game offers more of its rewards for gold. It is no item but a drop, in every raid from Argos and Valtan to Serca.

- **`StagePerReward`**: a row per gate of a raid at a difficulty (`PrimaryKey`), the gate in `GateIndex`. The bonus chest is `PaidRewardDropIndex`; its price is `GameMoneyAmount` of the **`PaidActionCost`** row with `PrimaryKey = PaidRewardType` (80, or 79 for the old legion raids) and `SecondaryKey = PaidRewardCostSecondaryKey`.
- **Contents** are read as for chests. A `DropEntity` group of several rows is one of them per repetition, with no weights in the client; the chance of a whole row is `DropBase.Ratio` (`Game/Drop tables.md`). A `DropBase` row with `RewardType` 1 and no entity is a smart drop (`SmartDrop`): for these chests, Ark Grid cores of the player's class. Every row is gated by a `ClassifyType` 42 key of the raid.
- **Names:** `ZoneEpicGate.StagePerRewardId` is the `StagePerReward` key. The raid is `EnterUIName` or `GroupIdTitle` on one row of the zone only; old legion raids have neither and are named by the first line of `EnterUIDesc`. `SecondaryKey` is the difficulty: 0 Normal, 1 Hard, 2 Nightmare, 4 Solo, 5 Extreme (Horizon Cathedral's levels are in `ZoneLevelDisplayName`).
- **Item levels:** `OptimalItemLevelMin` of the `ContentsRequirement` row keyed by the gate's `ZoneEpicGate.ClassifyIndex`.
- The script writes one choice per gate whose chest holds a material other than gold and silver. Difficulties selling the same chest for the same gold are one row. The materials are taken as character bound.

## Shop items

For the Shop tab of the Choices page (`Frontend/Choices.md`): English title and `icon@rarity` of the items the shop's products and Mari's deals hold. The ids come from the site's live `/shop/nae`, `/shop/euc` and `/mari`, plus local private files when present, so a run elsewhere can find fewer. Run it again when the shop or Mari list new things; an id it lacks shows the scanner's name without an icon.

## Paradise and Hell keys

Paradise is "Hell" in the client (`TrinityInferno*`). A run ends on a reward level (Base, 1 to 10); the game offers three of that level's main rewards and the player takes one, plus the additional rewards (Destiny), or the Wealth ones when the run had Wealth. Netherworld has neither. Rules and simulation: `Game/Paradise Hell.md`.

- **`TrinityInferno`**: a row per key item (`SecondaryKey`) opening a season's Paradise (`PrimaryKey`: 4003 Destiny and 4004 Netherworld are season 4, 3003/3004 season 3). `InfernoType` is the mode: 1 and 2 Destiny, 3 and 4 Netherworld. The key's `ReUseBalanceLevel` is the item level, `InfernoRewardId` the reward set. `ClassifyType` 19 rows are keys sold all season; 21 and 35 are events.
- **`TrinityInfernoReward`**: a row per reward set and level (`SecondaryKey` 1, 10, 20 ... 100). `MainDropId1` to `20` are the main rewards with weights `Ratio1` to `20` (all 10), `SubDropId` the additional and `PlentyDropId` the Wealth ones (about ten times as much, given instead); both 0 on Netherworld.
- **Two sets can share an item level** (1730: T4 and Serca): the highest id is the newest, which `paradise.py` takes.
- `paradise.py` writes one choice per mode, item level and level from the newest two seasons' season keys. A select-one chest of materials is one option per material; what is no material gives only the additional rewards.
- `hell_keys.py` writes the exact expected bag of one key per key tier and grade, season 4 streak gold included, from `crates/arena`'s `hell_picks`.
- `paradise.json` stops at item level 1750: no 1770 Paradise in the client it was made from (newer builds not checked).

## income.py

Reads the raid gates, Crucible, playtime reward, weekly mission reward, and the guild, Clear Medal and live event shops into `income.json` for the Income page (`Frontend/Income.md`). An item is its options (select-one: one per pick; random: the average), a gate its gold by band, Clear Medals, materials and bonus chest. Tables: `Game/Game files.md`, "Income in the client".

- **Event shops are listed by hand** by `DirectShopMeta` id (`EVENT_SHOPS`).
- **A shop row without an `AcquireLimit` is dropped** (`shop_row`). The 2026-11-18 Soft Bean shop (10026, ended 2026-12-16) added no rows that way: its rows have `ShopLimitIndex` 0 and carry `DirectShop.PurchaseLimit`. Reading that as one limit over the event is the likely fix (open).
- Don't trust the community sheet for Serca Normal's bonus chest price: 4,160 / 6,080 in the game against 4,480 / 6,720 in "Raids, Dungeons and Guardians Rewards.xlsx" (`research/income/`). Its other T4 prices and amounts agree.

## Equipment icons

Writes `<T4|Serca>/<class>/<Piece>.webp` and `Sidereal/<class>/<level>.webp` (lossy, 64 px), the site's piece icons per class.

- **The honed sets** are the ancient (`Grade` 6) "Destined Hellfire" (T4, ids `13461xxxx`) and "Destined Tremor" (Serca, `13462xxxx`). `Category` is the piece: `101xx` weapons, 10201 helm, 10202 chest, 10203 pants, 10204 gloves, 10205 pauldrons, 10206 vambraces.
- **The class is a column**, `Item.For<Class>`. The client's names are not the site's, so the script maps the 30 advanced classes by hand. Base-class columns have no gear.
- **Vambraces are Serca only**, one per base class.
- **Sidereal weapons** (`Grade` 7, ids `11351xxxx`) change art with level: `ItemEvolutionAppearance` (`PrimaryKey` `1100000 + level`, `SecondaryKey` the weapon's `Category`). Never bordered.
- **The blue border** of Serca gear is baked into the icons from `scripts/game_files/icon_border_inherit.png`, downloaded from lostark.bible (the client's UI textures are Scaleform movies, where it was not found). The user left out lostark.bible's gold frame.

## find_icon.py

Says which icon a slot in a capture is drawn with: `python scanner_setup/game_files/find_icon.py <crop.png>`, or a capture with `--rect x,y,size` (`--frame`, `--brightness`, `--top`); `.tmp/find_icon.png` shows the matches.

- Each icon is scored on the closest 75% of its opaque pixels, so background, number and cursor do not count. It cannot be trusted on a slot with an item level across it.
- An icon with under 1,000 opaque pixels is never a match (Destiny Leapstone is one).
- The icons are cut once into `icons.npz`, again when their number changes.

## Known fault: chances read as certain

`game.box` ignores `DropBase.Ratio`, so `chests.json` lists contents with a small chance as certain, and the scanner's manifest (`gather` in `Manifest.ts`) counts them all. **The rows and amounts themselves have to stay**: the scanner finds a chest by the rows of its tooltip. Only the counting is wrong.

- **12 chests count too much**, all roster bound. Gold counted, on average, for certain: Hefty Gold Sack 3,370 / 222 / 170, Small Safe 9,830 / 555 / 430, Large Gold Chest 13,860 / 1,300 / 1,060 (two of each), Adventurer's Hefty Gold Coin Sack 3,200 / 252 / 200, Adventurer's Large Gold Chest 14,600 / 2,540 / 1,600. The averages take the plain gold at its minimum too. The four "Lucky ... Random Chest"s count their jackpot (5%: 3 or 4 more of the small chest that is certain).
- 51 more chests of the table have such a row and lose nothing by it: what has the chance is an island soul, or the chest counts for nothing.
- Raid rewards, bonus chests and `income.json` are not affected: no material or gold there has a chance.

## Don't try

- Don't take lostarkcodex.com's chests or amounts: shard pouches five times too high, and "Honing Support Selection Chest II" empty.
- Don't tell a bar's gold band by its art: on one capture art said "tradable" for Gold Chests that give roster-bound gold and "character bound" for 300,000 piles that give deposit gold. `Item.Category` is right.
- Don't put the Conquest Campaign Upgrade Chests (`use_11_161` to `163`) back: ten skin chests share their art and rarity, so every unhovered skin chest would need a hover (it failed the e2e check).
