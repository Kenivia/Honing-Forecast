# Part 2 (2부) update

The Korean live game since 2026-12-23. The site still models Part 1, which is what the West plays until its transition.

**Numbers are in `research/experiments/combat power/part2/tables.json`** (honing, polishing, infusion, gems, CP weights, conversions, item ids, raid gold), each part marked official, datamined, derived or community. How CP is counted: `research/experiments/combat power/README.md`, "Part 2".

## Timing

- **West:** maintenance starts 2027-01-18 (UTC; Jan 17 in the Americas), reopening aimed at 2027-01-20, now run by Smilegate. Part 2 comes with it. That Western numbers match Korea's is an assumption.
- **Korea:** 2027-01-20 a new raid and Consecration (축성, a random upgrade that can destroy the item, numbers unknown); first honing cap increase in summer 2027.

## Gear and growth

- **16 slots, no quality, nothing tradable.** Weapon power: weapon, vambrace, relic (성물), seal (인장). Main stat: helmet, pauldrons, chest, pants, gloves, belt (new), necklace, 2 earrings, 2 rings, bracelet.
- **Item level comes from grade and polishing (연마) only.** 25 a grade (uncommon 1675 to ancient 1800), 5 a polish, 5 polishes, always succeeds, costs an unpolished copy and gold. Ancient gear opens a random line per polish, rerolled for a tuning stone and gold.
- **Honing (재련) is per slot:** weapon, vambrace and the 6 armour slots, 0-25. It gives attack amplification, no item level, and stays when gear is swapped.
  - The rate is fixed: no bonus after a failure. Artisan's rises by rate / 2.15 (as before) and the tap after it fills succeeds.
  - All the juice doubles the rate (an amount that differs by level; each unit adds its share).
  - Costs are stones, fusion, silver and gold. No shards, leapstones, books, advanced or special honing.
  - Weapon, vambrace and armour have a table each; all 6 armour slots share one.
- **Infusion (마력 주입) is per slot:** relic, seal and the 6 accessories. 3 random lines, up to 3 alterations before saving; phases 1-11 raise the lines by 15% each and add base attack %.
- **Engravings:** no stones. 5 slots of level 0-7 per character, always succeeds. Relic grade is given to all; relic books still count.
- **Gems:** one kind, the slot decides damage or cooldown. New levels 11 (3 of level 10) and 12 (2 of level 11). 11 slots for tradable gems are shared by the whole roster; bound gems are per character and can't be fused.
- **Ark grid:** cores, cutting odds and fusion odds are the same; node effects are stronger.
- **Gone:** accessory polishing, bracelets as random items, ability stones, card sets (now a passive), karma, evolution, leap, runes, the auction house (gems are on the market).
- **CP gates content.** Raids need item level and CP. Hourly and daily income goes by a "reward CP" in 9 tiers.

## What transfers

- **Gear** by item level, never lower: 1770-1775 to relic 1785, 1785-1790 to ancient 1800, 1795-1800 to ancient 1815. The weapon also gives vambrace, belt, relic, seal and bracelet; helmet the necklace; pauldrons and chest the earrings; pants and gloves the rings.
- **Honing level and Artisan's** stay with the slot. The vambrace keeps its own, the belt starts at 0.
- **Accessories:** ancient, quality 67 or more, with valid lines become infusion scrolls of grade 1 (high/high/high) to 6, trades left kept. The best bracelet becomes a seal scroll of grade 1-21. The rest becomes silver.
- **Ability stone** (best one only, total of its two engravings): 5 to 2 slots at level 7, 6 to 3 (4 + 2) or 4 (3 + 3), 7 to all 5, 8 to all 5 and an item; 4 or less to one slot at level 3-5.
- **Gems:** tier 4 the same level, tier 3 two lower, binding kept.
- **Stones, fusion and breaths** become the new materials with their binding. **Leapstones, shard pouches and books** become Growth Coin I, tradable ones for twice what bound ones give, so opening tradable pouches early loses value. **Quality and bracelet materials** become Growth Coin II. Honor shards become silver.
- Auction listings are cancelled and mailed back at the West transition.

## Effect on the calculator

- **Honing:** the model of a success chance plus Artisan's survives with new tables. The failure bonus, books, leapstones, shards, advanced and special honing go; vambrace and belt join.
- **Combat power:** new base attack formula and weights; accessories, bracelet, stone, karma, evolution and the supports' HP part go; polishing lines and infusion are new random upgrades.
- **Gems:** shared by the roster, so characters no longer buy a set each.
- **Market:** new item ids. Auction and accessory collection has nothing to read.
- **Income:** new raid gold and reward CP tiers.

## Gaps

1. The client's own CP table (`EFTable_BattlePoint`): exact weights, supports above all, the special polishing lines and Esther weapons.
2. Engraving slot costs above level 1.
3. Coins given for the quality of worn gear.
4. What each scroll grade holds, officially. A scroll sets a slot's phase and its 3 lines. On pages of the first day, DPS accessories repeat six sets, at phases 1, 2, 3, 5, 7 and 9, so likely grades 6 to 1; seals repeat about a dozen (`ignored/part2_kr/scripts/scrolls.py`).
5. Base attack % from companions (about 1.6-2.1% on big rosters).
6. The coin shop's limits, its special exchange tab, and which coin buys what.
7. Whether the West matches Korea.

## Sources

- **Raw copies:** `ignored/part2_kr/` (gitignored): notices, guides and probability pages as text (`txt/`; `gear.txt` has the full gear and Esther tables, `acc.txt` the accessory ones), character pages (`chars/`), datamined pages (`datamine/`).
- Official Korean: patch notes https://m-lostark.game.onstove.com/News/Notice/Views/13623 , conversions and shop /13608 and /13625, maintenance of 12/24 /13630.
- Official West: https://www.playlostark.com/en-gb/news/articles/transition-key-dates , .../part-2-changes-gear-growth-systems , .../part-2-services-and-shop-changes
- **Datamined by the community (SekwahAR):** https://sekwahar.github.io/loa_datamining/ : slot honing, item conversions, reward CP tables of Paradise, class and engraving changes. Updated within hours of a Korean patch, so look here first after one.
- Calculators: https://loalogol.kr/refining , https://loagg.com/calc/slot-honing . loalogol says juice triples the rate; it doesn't (datamined, and 6.00% on a 3% vambrace tap in game).
- loasplit's API refuses automated tools: don't use it.
