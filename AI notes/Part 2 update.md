# Part 2 (2부) update

The Korean live game since 2026-12-23. The site still models Part 1, which is what the West plays until its transition.

**Numbers are in `research/combat-power-gate/data/tables.json`** (honing, polishing, infusion, gems, CP weights, conversions, item ids, raid gold), each part marked client, official, datamined, derived or community. Most are read from the Korean client itself. How CP is counted: `research/combat-power-gate/README.md`; prices: `prices.json` beside the tables.

## Timing

- **West:** maintenance starts 2027-01-18 (UTC; Jan 17 in the Americas), reopening aimed at 2027-01-20, now run by Smilegate. Part 2 comes with it. That Western numbers match Korea's is an assumption.
- **Korea:** 2027-01-20 a new raid and Consecration (축성, a random upgrade that can destroy the item; its tables are in the client but empty); first honing cap increase in summer 2027.

## Gear and growth

- **16 slots, no quality, nothing tradable.** Weapon power: weapon, vambrace, relic (성물), seal (인장). Main stat: helmet, pauldrons, chest, pants, gloves, belt (new), necklace, 2 earrings, 2 rings, bracelet.
- **Item level comes from grade and polishing (연마) only.** 25 a grade (uncommon 1675 to ancient 1800), 5 a polish, 5 polishes, always succeeds, costs an unpolished copy and gold (silver for uncommon and rare). Ancient gear opens a random line per polish, rerolled for a tuning stone and gold; 5% of rolls are a flash, the best value, kept for good.
- **Honing (재련) is per slot:** weapon, vambrace and the 6 armour slots, 0-25. It gives attack amplification, no item level, and stays when gear is swapped.
  - The rate is fixed: no bonus after a failure. Artisan's rises by rate / 2.15 (as before) and the tap after it fills succeeds.
  - All the juice doubles the rate (an amount that differs by level; each unit adds its share).
  - Costs are stones, fusion, silver and gold. No shards, leapstones, books, advanced or special honing.
  - **Consecutive honing (연속 재련),** when what is owned pays for 2 taps or more: the player sets the number of taps, all with the same juice. It ends at a success or after that many (patch notes /13623), also when the juice runs out and the rate or cost would change (client tooltip). Nothing like it was found for infusion.
  - Weapon, vambrace and armour have a table each; all 6 armour slots share one.
- **Infusion (마력 주입) is per slot:** relic, seal and the 6 accessories. 3 random lines, up to 3 alterations before saving; phases 1-11 raise the lines by 15% each and add base attack %. From phase 1 to 11 takes 516 infusions on average, 1,121 at most.
  - **Infusion scrolls** set a slot's phase and lines at once: grades 1-6 for accessories, 1-21 for seals. Every scroll of a grade holds the same.
- **Engravings:** no stones. 5 slots of level 0-7 per character, always succeeds, for engraving manuals (각인 비법서, 100 to 450 a level) and silver (50k to 5M). Relic grade is given to all; relic books still count.
- **Gems:** one kind, the slot decides damage or cooldown. New levels 11 (3 of level 10) and 12 (2 of level 11). 11 slots for tradable gems are shared by the whole roster; bound gems are per character and can't be fused.
- **Ark grid:** cores, cutting odds and fusion odds are the same; node effects are stronger. The extra reroll while cutting can't be bought any more (0 per gem in the client, its ticket gone).
- **Ark passive** only keeps the choice between a class's two styles, plus 32 stat points to spend freely (100 of a stat each, at most 16 in one). Prowess (기량) is new beside crit, specialization and swiftness: 100 of it is +2.86% damage and +2.51% ally attack buff. It replaces suppression, endurance and expertise.
- **Companions** (동료) add base attack: 0.04-0.5% each, by group and level.
- **Esther weapons** stay, polished with Esther energy, romantic kits and gold.
- **Gone:** accessory polishing, bracelets as random items, ability stones, card sets (now a passive), karma, evolution, leap, runes, the auction house (gems, accessory infusion scrolls and uncut astrogems are on the market).
- **CP gates content.** Raids need item level and CP. Hourly and daily income goes by a "reward CP" in 9 tiers, 0 to 16,100. Gold comes from 2 raids a week per character, on 6 characters.

## Income, events and shops

Amounts: `research/combat-power-gate/data/sources.json` (from the client; lists run over the reward CP tiers). Rewards go by the CP at the time of claiming, so upgrade before claiming.

- **Adventurer requests** (모험가 의뢰): 5 a day per character, 0.5 rest bonus per one missed. 6 on offer; each gives gear 4% of the time (0.25% per slot), else one of 12 rewards at 8% each: bound gold, destruction, guardian, either core, the 4 tuning stones, engraving manuals, astrogems, cards (official odds). Gear grade goes by average item level: rare, epic from 1725, legendary 1750, relic 1775, ancient 1800.
- **Golden Compass** (황금 나침반): weekly, one for the character and one for the roster. Each 100 XP from other content opens a slot (up to 6 and 4), the player takes one.
- **Guardian Frontier** (solo with companions, 15 stages): first-clear rewards per guardian and stage; weekly level 1 gems (41 at stage 1, 149 at 12, 208 at 15) and a gear pick, legendary from stage 6, ancient from 11. The patch notes pay only the best guardian a week, the official guide says all three.
- **Polishing:** copies come from requests, compass, raids and Frontier. Tuning stones from requests, Frontier first clears, the last gate of the hardest raid modes' extra chests, and the growth material shop (weekly 5 weapon, 5 treasure, 15 armour, 15 accessory, for 1,000 stones each).
- **Infusion:** cores are daily income. Controllers (마력 제어기, the line rerolls) are not: 3 of each kind a week per roster for crystals (35 accessory, 100 treasure), a few from events, the rest for cash or mileage (`tables.json`, `controllers`). Untradable. Players hold a good roll unsaved until they have controllers, since saved lines can't be altered.
- **Coin shop** (성장 이관 상점), no limits, everything bought is bound:
  - Coin I (10 each): 3 destruction or 30 guardian. 20: 1 fusion. 125: 1 accessory core. 375: 1 treasure core. Two character-bound coins make a roster-bound one from 1790.
  - Coin II: 50 for an accessory core, 150 for a treasure core.
  - Players' advice at launch prices: Coin I on guardian stones, never on cores (right only for few coins: `research/combat-power-gate/README.md`, "Growth coins and selection chests"). Tradable coins sell at a fixed 10 gold, 100,000 a day.
- **Ark Booster** (one free pass a person to 2027-03-17 in Korea): takes a character to 1725 and about 2,000 CP; its requests give about 680k bound gold.
- **Ark Booster Plus** (one character of 1700-1740): free and paid boxes at 2,000, 2,500, 3,250, 4,000 and 4,500 CP. Free ones total 400k bound gold, 6,000 destruction, 12,000 guardian, 1,600 fusion, 600 accessory and 300 treasure cores; paid ones double that again. Side missions add 224k bound gold.

## What transfers

- **Gear** by item level, never lower: up to 1675 to uncommon 1675, then in steps to legendary 1770 at 1765-1770, 1770-1775 to relic 1785, 1785-1790 to ancient 1800, 1795-1800 to ancient 1815. The weapon also gives vambrace, belt, relic, seal and bracelet; helmet the necklace; pauldrons and chest the earrings; pants and gloves the rings.
- **Honing level and Artisan's** stay with the slot. The vambrace keeps its own, the belt starts at 0.
- **Accessories:** ancient, quality 67 or more, with valid lines become infusion scrolls of grade 1 (high/high/high) to 6, trades left kept. The best bracelet becomes a seal scroll of grade 1-21. The rest becomes silver.
- **Ability stone** (best one only, total of its two engravings): 5 to 2 slots at level 7, 6 to 3 (4 + 2) or 4 (3 + 3), 7 to all 5, 8 to all 5 and an item; 4 or less to one slot at level 3-5.
- **Gems:** tier 4 the same level, tier 3 two lower, binding kept.
- **Stones, fusion and breaths** become the new materials with their binding. **Leapstones, shard pouches and books** become Growth Coin I, tradable ones for twice what bound ones give, so opening tradable pouches early loses value. **Quality and bracelet materials** become Growth Coin II. Loose Destiny Shards become coins too, at a rate no source gives (character-bound pouches give 3 per 1,000); only Honor Shards become silver.
- **Karma** materials become Growth Coin I, and each karma at level 22 or more gives something for its level (it arrives as Growth Coin II by mail; amounts under Gaps).
- **Where it arrives:** the universal storage (통합 보관함, the old window with a new look, also a button by the minimap), no expiry (무기한). One list holds the roster's shared entries and the logged-in character's own (karma and quality coins, its scrolls, bound gems, its own materials). Once claimed, materials go to the material storage tab of the inventory. Most roster-bound material chests turn into character-bound materials (`items.txt`), but unclaimed they stay in the shared part and any character can take them, even one made after the patch: Benji's new Tracer was offered 11,775 destruction and 4,500 guardian stones marked as stored per character (보관 단위: 캐릭터), stream of 2026-12-23 at 3:51. Which old items those came from was not shown.
- Auction listings are cancelled and mailed back at the West transition.

## Effect on the calculator

- **Honing:** the model of a success chance plus Artisan's survives with new tables. The failure bonus, books, leapstones, shards, advanced and special honing go; vambrace and belt join.
- **Combat power:** new base attack formula and weights, known exactly (`hf-cp`); accessories, bracelet, stone, karma, evolution and the supports' HP part go; polishing lines and infusion are new random upgrades.
- **Gems:** shared by the roster, so characters no longer buy a set each.
- **Market:** new item ids. Auction and accessory collection has nothing to read.
- **Income:** new raid gold and reward CP tiers.

## Gaps

Left open on purpose for now (user, 2026-12-23):

1. **Esther weapons:** what they add to CP. Their stats and polishing are known.
2. **Consecration:** everything; not released yet.
3. **Coins:** how many Growth Coin II the quality of worn gear and karma levels give (not in the client). Seen in streamers' mail on 2026-12-23: karma 27 / 29 / 28 (levels read on 12-18) gave 48,000, unknown levels gave 122,800, a low-level character got none. Quality gave 183 to 7,500 per armour piece and 2,093 or 22,500 per weapon; the same amounts recur across characters, so it looks like a table by quality, with weapons at 3x armour, but which quality gives which amount is unknown. Karma could follow the level or a hidden count of Destiny Stones used (48,000 is 480 at 100 each); one known character cannot tell them apart. Leftover materials arrive in separate mail lines, so they do not blur these.

That the West will match Korea is assumed, not known.

## Sources

- **The Korean client of 2026-12-23:** `kr-2026-12-23` in the game files' history (`Screen scanner/Game files.md`, "The history"), from a community member. Which tables hold what: `Screen scanner/Game files.md`, "Part 2 tables".
- **Raw copies:** `ignored/part2_kr/` (gitignored): notices, guides and probability pages as text (`txt/`; `gear.txt` has the full gear and Esther tables, `acc.txt` the accessory ones), character pages (`chars/`), datamined pages (`datamine/`).
- **Players' guides and streams:** transcripts in `ignored/part2_vods/transcripts/` (gitignored; first line has date, channel and link, then timestamps). Machine-made, so Korean game terms are often garbled.
- Official Korean: patch notes https://m-lostark.game.onstove.com/News/Notice/Views/13623 , conversions and shop /13608 and /13625, maintenance of 12/24 /13630.
- Official West: https://www.playlostark.com/en-gb/news/articles/transition-key-dates , .../part-2-changes-gear-growth-systems , .../part-2-services-and-shop-changes
- **Datamined by the community (SekwahAR):** https://sekwahar.github.io/loa_datamining/ : slot honing, item conversions, reward CP tables of Paradise, class and engraving changes. Updated within hours of a Korean patch, so look here first after one. Another datamine: https://www.inven.co.kr/board/webzine/6271/4404884
- Roadmap: https://www.invenglobal.com/articles/30247/from-female-hawkeye-tracer-to-god-raids-lost-ark-winter-showcase
- Calculators: https://loalogol.kr/refining , https://loagg.com/calc/slot-honing . loalogol says juice triples the rate; it doubles it (client, and 6.00% on a 3% vambrace tap in game).
- loasplit's API refuses automated tools: don't use it.
