# Exchanges

What raid tokens, Clear Medals and event coins buy, in the West's client (2026-12-24) and Korea's of Part 2 (2026-12-23).

**Every offer with its contents, price, item level and limit is in `research/income/exchanges.csv`** (`python scripts/game_files/exchanges.py`, 10 s). This note has what the rows don't say. The West's Shadow raid, Cathedral, Extreme, Winter Festival and Clear Medal windows were compared with it in game: no difference in what was looked at (names, order, limits and some prices; not every row).

## Where each one is

| Exchange | NPC, West | In the client | Korea, Part 2 |
| --- | --- | --- | --- |
| Horizon Cathedral | Deni, Karmel ("Abyssal Dungeon Craft Workshop") | pack 52327000 | only its 3 material chests; cores and astrogems moved to the Ark Grid NPC and cost no shards |
| Shadow raids: Serca and Belgardin | Tene, Ebris ("Shadow Raid Workshop") | pack 52800010 | the same, without Fragmented Agony Thorns |
| Kazeros Extreme | Nunet | pack 40000000 | leftover rows: the raids are off, the coins expired 2026-11-25 |
| Ark Grid | Fisher, Nestor, Karil | pack 67500000 | also has the Cathedral's core and astrogem offers |
| Older Kazeros raids (Keystone, Karma, Horn, Globe), Behemoth | city NPCs | `Shop` 52325000, 52326000 | no NPC sells them; the looks moved to the Clear Medal shop |
| Clear Medal | Growth Boost button | `DirectShop` 90000 | `DirectShop` 3000 |
| Event shops | Event Shop button | `DirectShop`, dates in `DirectShopMeta` | the same |

- **Raid crafting windows:** `ItemAssemblyNpc.PackId`, then `ItemAssemblyPack` (offers, whether bound gold pays), then `ItemAssembly` (`NormalId` x `StackQty`, `MaterialId_XX` / `MaterialCount_XX`, gold in `Cost`, item level in `Level`, `LimitIndex`). Older raids and most NPCs use `Shop`, by `ShopNpc`.
- **Limits:** `AcquireLimit.RefreshType` 1 day, 2 week, 3 hour, 4 six hours, 5 once and never again ("Character Limit" in game); `ExpeditionLimit` 1 is per roster. `DirectShop.PurchaseLimit` is once per roster over the event ("Roster Limit" in game).
- `ItemAssembly.NormalRatio` is the chance in %, `GoodRatio` / `GoodId` a great success. Only Serca's two tradable books have one (10%, an Enhanced book instead; also on Korea's odds page). The 1 on Ark Grid offers is not a chance.

## Horizon Cathedral (Graced Shard)

Bound gold pays. Limits are once per character. Level 1 / 2 / 3 gives 10 / 30 / 60 shards a clear, the bonus chest the same again; the Clear Medal shop sells 20 a week.

| Offer | Shards | Gold | Item level | Limit |
| --- | --- | --- | --- | --- |
| Relic core, slot chosen, core random | 10 | 20,000 | 1700 | 1 |
| Relic core, chosen | 100 | 50,000 | 1720 | 1 |
| Ancient core, chosen | 400 + 400 Core Essence | 200,000 | 1760 | 1 |
| Ancient core, slot chosen, core random | 400 + 400 Core Essence | 100,000 | 1750 | none |
| Epic astrogem, chosen | 10 | 10,000 | 1700; 1720; 1750 (gives 2) | 1 each |
| Random astrogem | 10 | | | none |
| Metallurgy, one of: 1 Hellfire 19-20, 2 Artisan's 3, 1 Artisan's 4 | 10 | | | none |
| Tailoring, the same choice, **3 chests** | 10 | | | none |
| 2,000 crystallized destruction, 4,000 crystallized guardian, 60 great leapstones, 22,500 shards | 60 | | 1730 | none |

Random cores are 1 in 6 each (Korea's odds page); the crafted core chests I to VI are relic or ancient (`Drop tables.md`, "Ark Grid cores"). Everything is character bound.

## Serca (Agony Thorn)

Bound gold doesn't pay for the two books (`UseBoundGold` 0; the window shows a smaller balance than the Cathedral's).

Hard and Nightmare give 25 thorns a clear, the bonus chest 25 more. Normal and Solo give 200 Fragmented Thorns, and 200 more. The Clear Medal shop sells 20 thorns a week. Dismantling a transferred piece gives thorns too (`ItemDisassembly`).

| Offer | Price | Limit |
| --- | --- | --- |
| Metallurgy: Hellfire 19-20, **tradable** | 20 thorns, 3,000 gold | 2 a week, character |
| Tailoring: Hellfire 19-20, **tradable** | 10 thorns, 1,500 gold | 10 a week, character |
| The same books, roster-bound chests | 20 / 10 thorns | 1 / 5 a week, roster |
| Materials, random: 100 crystallized destruction, 300 crystallized guardian, 2 shard pouches (L) or 3 great leapstones | 5 thorns | none |
| Breath, random: 4 lava or 12 glacier | 5 thorns | none |
| Random astrogem | 5 thorns | none |
| 5 thorns (from 1730) | 100 fragments | none |
| Materials, random: 300 destruction, 600 guardian, 1 shard pouch (L) or 12 leapstones (from 1710) | 100 fragments | none |
| Breath, random: 3 lava or 9 glacier (from 1710) | 100 fragments | none |

## Belgardin (Spectral Shade, Deathly Hand)

Normal and Solo give 30 Shades a clear, Hard and Nightmare 30 Hands, the bonus chest the same again. Not in the Clear Medal shop. No limits, no gold, character bound. **A Hand buys as much as two Shades.** Both also pay the vambrace's limit breaks (Hands only at 20).

| Offer | Shades | Hands |
| --- | --- | --- |
| Materials, random: 500 crystallized destruction, 1,500 crystallized guardian, 5 shard pouches (L) or 9 great leapstones | 20 | 10 |
| Breath, random: 5 lava or 15 glacier | 20 | 10 |
| Soaring Stone Engraving Setting Kit | 10 | 5 |

The odds inside Serca's and Belgardin's random chests are not published anywhere we found (`Game/Drop tables.md`, "Odds of random chests"). Even odds are the best guess.

## Kazeros Extreme (West, until 2027-01-13)

Act 3 ran 2026-11-18 to 12-16 for Lightning Coins, Denouement runs 12-16 to 2027-01-13 for Light and Darkness Coins. One entry a week per roster: Normal 150 coins, Hard 200 (item level 1730 and 1770 in Act 3); the first clear 100 more and a Chaos Coin. The client's third mode, Nightmare, was cancelled in the West. **All limits are per roster and for the whole event; coins are worthless after 2027-01-13.** Each act's coin buys its own set:

| Offer | Coins | Gold | Item level | Limit, Act 3 / Denouement |
| --- | --- | --- | --- | --- |
| Ancient core, chosen | 100 + 2 Chaos Coins | 200,000 | 1780 | none / 1 |
| Ancient core, random | 50 | 50,000 | 1770 | 2 / 2 |
| Relic book, chosen | 100 | 30,000 | 1730 | 1 / 1 |
| Relic book, random | 20 | 5,000 | 1780 | 2 / 2 |
| Epic astrogem, chosen | 20 | 10,000 | 1730; 1770 | 2 each |
| Fixed epic astrogem, chosen | 100 | 10,000 | 1780 | 1 / 2 |
| 1,500 crystallized destruction and 3,000 crystallized guardian | 15 | 3,000 | 1730; 1770; 1780 | 4 each |
| 100 superior fusion | 10 | 5,000 | 1730; 1770; 1780 | 2 each / 3 each |
| Rare hell key ticket | 10 | 15,000 | 1730 | 4 / 4 |
| Metallurgy chest (2 Hellfire 19-20, 1 Tremor 12-15, ...) | 5 | | 1730 | 2 / 3 |
| Tailoring chest | 5 | | 1730 | 5 / 5 |
| Chaos stone (quality): weapon; armour | 50 | | 1730 | 1; 2 |
| Processed Destiny Stone; setting kit | 1; 3 | | 1730 | 100; 40 |

## Clear Medals and events

- **Clear Medals, West:** limits are per week and character (per roster for ability stones, accessories, bracelets and Phoenix Plumes); epic astrogems and the reset ticket only once. Best known: 3 metallurgy chests at 600, 15 tailoring at 200, 1,000 crystallized destruction for 350, 3,000 crystallized guardian for 1,050, 50 superior fusion for 350. "Share Reward" sells the raid tokens.
- **Clear Medals, Korea:** honing materials are down to 100 destruction, 300 guardian and 50 fusion a week at 70 a pack, from 1700, all still character bound. No raid tokens. A relic book of choice costs 1,200, without a limit.
- **Live in the West on 2026-12-29:** Winter Festival (10028, to 2027-01-13; its banner says January 20) and Maharaka Returns (10023, to 2027-01-20). Yoz's Jar is in the window, but in no table.
- **Live in Korea:** Pheyto Snowflake Festival (9999, to 2027-03-24). Permanent shops that are new: growth materials (tuning stones), growth coins, Pheyto Members, companion expedition (`Game/Part 2 update.md`).

## Tokens at the change to Part 2

- **No raid drops a token in Korea's Part 2 client,** nor does any chest in it. The exchanges left there are leftovers for them.
- **Korea replaced the tokens a player still had by Growth Coin I** (official list, `ignored/part2_kr/txt/items.txt`), character bound: Agony Thorn, Graced Shard, Deathly Hand 50 each; Spectral Shade, Keystone, Karma, Thunder Globe 30; Thundercrack Horn 15; Alcaone's Eye, Behemoth's Scale 5; Agris's Scale 1. Fragmented Thorns, Core Essence and Extreme coins are not on it.
- **So if the West does the same, tokens are worth more kept than spent on materials now.** Coins at 10 for 3 new destruction or 30 guardian stones, the materials by Korea's conversion, random chests with even odds (a guess):

| Spent now | Coins if kept | Coins the materials come to |
| --- | --- | --- |
| 5 thorns, material chest | 250 | 27 |
| 10 Hands, material chest | 500 | 122 |
| 20 Shades, material chest | 600 | 122 |
| 10 Graced Shards, metallurgy chest | 500 | 25 |
| 60 Graced Shards, material chest | 3,000 | 1,730 |

- Cores and astrogems carry over, so they are not in this comparison; in Korea the Cathedral's core offers go on for gold (and Core Essence) alone, under the same limit ids.
- Nothing official says yet that the West converts tokens this way.
