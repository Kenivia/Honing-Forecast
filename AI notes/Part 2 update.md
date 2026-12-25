# Part 2 (2부) update

The Korean live game since 2026-12-23. The site models Part 1, which is what the West plays until its transition, and previews Part 2 honing ("The site" below).

**Numbers are in `research/combat-power-gate/data/tables.json`** (honing, polishing, infusion, gems, CP weights, conversions, item ids, raid gold), each part marked client, official, datamined, derived or community. Most are read from the Korean client itself. How CP is counted: `research/combat-power-gate/README.md`; prices: `prices.json` beside the tables.

## Timing

- **West:** maintenance starts 2027-01-18 (UTC; Jan 17 in the Americas), reopening aimed at 2027-01-20, now run by Smilegate. Part 2 comes with it. That Western numbers match Korea's is an assumption.
- **Korea:** 2027-01-20 a new raid and Consecration (축성, a random upgrade that can destroy the item; its tables are in the client but empty); first honing cap increase in summer 2027.

## Gear and growth

- **16 slots, no quality, nothing tradable.** Weapon power: weapon, vambrace, relic (성물), seal (인장). Main stat: helmet, pauldrons, chest, pants, gloves, belt (new), necklace, 2 earrings, 2 rings, bracelet.
- **Item level comes from grade and polishing (연마, "Refine" in the West) only.** 25 a grade (uncommon 1675 to ancient 1800), 5 a polish, 5 polishes, always succeeds, costs an unpolished copy and gold (silver for uncommon and rare). Ancient gear opens a random line per polish, rerolled for a tuning stone and gold; 5% of rolls are a flash, the best value, kept for good.
- **Honing (재련) is per slot:** weapon, vambrace and the 6 armour slots, 0-25. It gives attack amplification, no item level, and stays when gear is swapped.
  - The rate is fixed: no bonus after a failure. Artisan's rises by rate / 2.15 (as before) and the tap after it fills succeeds.
  - All the juice doubles the rate (an amount that differs by level; each unit adds its share).
  - Costs are stones, fusion, silver and gold. No shards, leapstones, books, advanced or special honing.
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

## What transfers

- **Gear** by the old piece's item level, never lower, rounded up to the next 5. Up to 1675 becomes uncommon 1675; to 1770 the item level stays (25 a grade, 5 a polish: legendary, polish 4 at 1770); then 1775 / 1780 / 1785 become relic polish 2 / 3 / 4 (1785 / 1790 / 1795), 1790 ancient 0 (1800), 1795 / 1800 ancient 2 / 3 (1810 / 1815). The weapon also gives vambrace, belt, relic, seal and bracelet; helmet the necklace; pauldrons and chest an earring each; pants and gloves a ring each (the honing grid's question mark lists these). Tables: Korea's https://cdn-lostark.game.onstove.com/uploadfiles/95efeae3f1f548ef938e7238176d1afa.html , the same in the West's growth systems article (Sources).
- **Character item level** is the average of the 16 slots (exact on all 381 Korean characters).
- **Honing level and Artisan's** stay with the slot. The vambrace keeps its own, the belt starts at 0.
  - **Level of a slot** = (item level of the old piece - 1675) / 5, rounded down, 0 to 25. So Serca +n becomes n, and T4 (1590 + 5 a level + advanced) starts counting at 1675. No table for normal gear was published. On 2,286 Korean pieces, 82% have exactly the item level their slot's level gives; the rest look honed, polished or replaced since, or are older gear.
- **Sidereal weapons** go by evolution and Ella, in the tables above; each pair has its own old item level. The most common one, evolution 7 with Ella 2, becomes 1735 and honing 12. The slots copying it had 1735 too on 12 of 13 characters; from an old 1800 up they are those of a +25 weapon (1815). For the pairs in between, that they copy its new item level is assumed.
- **Accessories:** ancient, quality 67 or more, with valid lines become infusion scrolls of grade 1 (high/high/high) to 6, trades left kept. The best bracelet becomes a seal scroll of grade 1-21. The rest becomes silver.
- **Ability stone** (best one only, total of its two engravings): 5 to 2 slots at level 7, 6 to 3 (4 + 2) or 4 (3 + 3), 7 to all 5, 8 to all 5 and an item; 4 or less to one slot at level 3-5.
- **Gems:** tier 4 the same level, tier 3 two lower, binding kept.
- **Stones, fusion and breaths** become the new materials with their binding: 25 T4 or 5 Serca stones to 1, 5 T4 or 1 Serca fusion to 1, breaths 1 to 1 (lava to Great Ember, glacier to Great Needle). **Leapstones, shard pouches and books** become Growth Coin I, tradable ones for twice what bound ones give, so opening tradable pouches early loses value. **Quality and bracelet materials** become Growth Coin II. Honor shards become silver.
- **Chests:** Korea's official list of replaced items (`ignored/part2_kr/txt/items.txt`, a datamine in English in `datamine/conv.txt`) gives many chests one fixed result by name. Chests it does not list have their contents converted by the rules above, and options with nothing left are dropped. The site converts every chest's contents: of the 47 chests in our table that the notice turns into honing materials, 41 come out the same once options worse than another are dropped; the others (Knight and Minister's fusion, small Destiny stone pouches) are off by a few materials or are another version under the same title.
- **Karma** materials become Growth Coin I, and each karma at level 22 or more gives something for its level (one notice says coins, another accessory growth items; amounts not found).
- Auction listings are cancelled and mailed back at the West transition.

## Effect on the calculator

- **Honing:** the model of a success chance plus Artisan's survives with new tables. The failure bonus, books, leapstones, shards, advanced and special honing go; vambrace and belt join.
- **Combat power:** new base attack formula and weights, known exactly (`hf-cp`); accessories, bracelet, stone, karma, evolution and the supports' HP part go; polishing lines and infusion are new random upgrades.
- **Gems:** shared by the roster, so characters no longer buy a set each.
- **Market:** new item ids. Auction and accessory collection has nothing to read.
- **Income:** new raid gold and reward CP tiers.

## The site

Honing only, the same problem as before (no combat power). How it works: `Frontend/State and persistence.md`, "Part 2". All regions behave the same, KR included.

**On the day of the West's update** (the transfer is a deploy, not a date):

1. Compare the West's rates, costs and conversions with Korea's; the generated tables are Korean.
2. Add the West's market ids of the five new materials to `ITEM_SLUG_TO_LABEL` (`MarketDataFetcher.ts`) and to the market scanner. Until then the prices are the fallbacks, from Korea's first day.
3. Check that a lostark.bible import still gives gear in a form `ApplyResults.ts` reads.
4. Set `VITE_PART2_LIVE=true` in `.env.production` and deploy. It can't be undone: a V16 save isn't read by an older build.

Not made for Part 2 yet: the inventory scanner, Income and Choices (hidden).

## Gaps

Left open on purpose for now (user, 2026-12-23):

1. **Esther weapons:** what they add to CP. Their stats and polishing are known.
2. **Consecration:** everything; not released yet.
3. **Coins:** how many the quality of worn gear and karma levels give, and the coin shop (limits, special exchange tab, which coin buys what).

That the West will match Korea is assumed, not known.

## Sources

- **The Korean client of 2026-12-23:** `scanner_setup/game_files/snapshots/kr-2026-12-23/` (gitignored), from a community member. Which tables hold what: `Screen scanner/Game files.md`, "Part 2 tables".
- **Raw copies:** `ignored/part2_kr/` (gitignored): notices, guides and probability pages as text (`txt/`; `gear.txt` has the full gear and Esther tables, `acc.txt` the accessory ones), character pages (`chars/`), datamined pages (`datamine/`).
- Official Korean: patch notes https://m-lostark.game.onstove.com/News/Notice/Views/13623 , conversions and shop /13608 and /13625, maintenance of 12/24 /13630.
- Official West: https://www.playlostark.com/en-gb/news/articles/transition-key-dates , .../part-2-changes-gear-growth-systems , .../part-2-services-and-shop-changes
- **Datamined by the community (SekwahAR):** https://sekwahar.github.io/loa_datamining/ : slot honing, item conversions, reward CP tables of Paradise, class and engraving changes. Updated within hours of a Korean patch, so look here first after one. Another datamine: https://www.inven.co.kr/board/webzine/6271/4404884
- Roadmap: https://www.invenglobal.com/articles/30247/from-female-hawkeye-tracer-to-god-raids-lost-ark-winter-showcase
- Calculators: https://loalogol.kr/refining , https://loagg.com/calc/slot-honing . loalogol says juice triples the rate; it doubles it (client, and 6.00% on a 3% vambrace tap in game).
- loasplit's API refuses automated tools: don't use it.
