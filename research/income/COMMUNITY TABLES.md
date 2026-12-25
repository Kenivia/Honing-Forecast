# Community tables

The community's income tables as read on 2026-10-25 and 10-26, for cross-checking (`AI notes/Game/Community.md` says which the site uses). Per run, not rested.

## Sites

| Site | Region | Has | Notes |
| --- | --- | --- | --- |
| Tylobic's sheet | Global, EUC prices | Rift 1730–1770, Kurzan Front 1640–1720, Guardian Raids, raid gold and bonus loot, market prices (EUC, 2026-10-22) | No sample sizes; corrections by Discord DM |
| lostmokokos.com (`/daily`, `/raids`, `/gold`) | Global | Renders Tylobic's sheet with its own prices | Nothing beyond the sheet |
| LoaGuard, `loaguard.com/content-rewards/`, `/hell-rewards/` | KR | Rift, Kurzan Front, Guardian, Chaos Gate, field boss, hourglass by sand count, cube, 1700–1770; hell chest contents by ilvl and stage. Marks each row's source (실측 measured, official gem odds, ratio from the tier below) | Values rounded; the silver reference table is unexplained; JS only |
| 껨산기, `gcalc.kr/content-rewards` | KR | Kurzan Front and rift 1640–1750, guardian 1640–1750, cube 1–4, hourglass 1–2; unit prices; tradable vs total | No 1770; JS only |
| loagg.com (`/hell`, `/raid`) | KR | Hell bound gold per stage; raid gold and bonus-loot value (Open API prices) | Hell chest quantities did not load |
| loakraken (GitHub `loakraken/loakraken`) | KR | `lib/tools/data/`: `cube-rewards.json`, `raid-rewards.json`, `more-reward.json`; hell-reward verification JSON | No rift, Kurzan or guardian data |
| Official notices, lostark.game.onstove.com `/News/Notice/Views/13326`, `13339` | KR | Rules: costs, limits, bound status | No quantities |
| Fandom wiki | Global | Playtime Reward, Waymark Mission, Ebony Cube, event shops, patch pages | `/api.php?action=query&prop=revisions&rvprop=content&rvslots=main&format=json&titles=<Page>` returns the wikitext |
| Inven 4821/93735 | KR | 편린 roughly 8% a run, doubled when rested | 10 characters, a month |
| Maxroll paradise guide, Inven Global 25706, vortexgaming.io 552449 | Global | Paradise rules (descents, altars, falling point) | No sampled floor distribution |

## Chaos Rift

| ilvl | Source | Destruction crystal | Guardian crystal | Great leapstone | Shards | Silver | Hero gem | Rare gem | Common gem | Sand |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1730 | LoaGuard = gcalc | 313 | 1,116 | 14.9 | 38,078 | 205,750 | 0.125 | 0.375 | 2 | 0.2 (stage 1) |
| 1730 | Tylobic | 313 | 1,035 | 16 | 42,447 | 211,350 | | | | |
| 1750 | LoaGuard = gcalc | 369 | 1,229 | 20 | 52,600 | 230,926 | 0.2 | 0.3 | 1.2 | 0.2 (stage 2) |
| 1750 | Tylobic | 377 | 1,160 | 21 | 52,297 | 232,565 | | | | |
| 1770 | LoaGuard | 420 | 1,200 | 24 | 54,000 | 250,000 | 0.2 | 0.3 | 1.2 | 0.2 |
| 1770 | Tylobic | 469 | 1,422 | 27 | 63,747 | 232,871 | | | | |

Tylobic's gold value (EUC 2026-10-22, normal / rested): 1730 14,957 / 29,914; 1750 17,702 / 35,403; 1770 21,835 / 43,669.

## Kurzan Front

| ilvl | Source | Destruction | Guardian | Leapstone | Shards | Silver | Cube ticket | Hero / rare / common gem |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1640 | gcalc | 332 | 899 | 19.0 | 21,989 | 180,002 | 0.2 (unlock 1) | |
| 1640 | Tylobic | 366 | 934 | 21 | 17,767 | 175,468 | | |
| 1660 | gcalc | 362 | 1,120 | 28.7 | 28,980 | 183,110 | 0.2 (1) | |
| 1660 | Tylobic | 345 | 1,170 | 27 | 23,100 | 180,143 | | |
| 1680 | gcalc | 454 | 1,318 | 36.4 | 31,290 | 194,203 | 0.2 (2) | |
| 1680 | Tylobic | 475 | 1,274 | 35 | 33,684 | 197,508 | | |
| 1700 | gcalc = LoaGuard | 512 | 1,601 | 42.4 | 34,442 | 198,990 | 0.2 (3) | 0.075 / 0.225 / 1.2 |
| 1700 | Tylobic | 630 | 1,671 | 41 | 33,510 | 192,386 | | |
| 1720 | gcalc = LoaGuard | 757 | 2,137 | 46 | 39,012 | 202,260 | 0.2 (4) | 0.1 / 0.3 / 1.6 |
| 1720 | Tylobic | 674 | 2,181 | 48 | 42,654 | 200,158 | | |

Tylobic's gold value (EUC 10-22, normal / rested): 1640 3,695 / 7,390; 1660 4,245 / 8,490; 1680 5,706 / 11,412; 1700 6,673 / 13,347; 1720 7,983 / 15,966.

## Guardian Raid / Shade

| ilvl | Guardian | Source | Silver | Lvl-1 gems | Hero / rare / common gem |
| --- | --- | --- | --- | --- | --- |
| 1640 | Argeos | gcalc | 33,707 | 2.8 | |
| 1640 | | Tylobic | 34,976 | 2–3 | |
| 1680 | Skolakia | gcalc | 39,920 | 4.1 | |
| 1680 | | Tylobic | 40,687 | 4–5 | |
| 1700 | Drextalas | gcalc = LoaGuard | 43,982 | 4.7 | 0.075 / 0.225 / 1.2 |
| 1700 | | Tylobic | 46,295 | 2–6 | |
| 1720 | Krathios | gcalc = LoaGuard | 49,890 | 6.3 | 0.175 / 0.525 / 2.8 |
| 1720 | | Tylobic | 50,275 | 6–7 | |
| 1730 | Shade I | gcalc = LoaGuard | 53,767 | 10.7 | 0.15 / 0.5 / 3 |
| 1730 | | Tylobic | 55,000 | 10–11 | |
| 1750 | Shade II | gcalc = LoaGuard | 59,950 | 12 | 0.2 / 0.6 / 3.2 |
| 1750 | | Tylobic | 57,500 | 11–12 | |
| 1770 | Shade III | LoaGuard | 60,000 | 5.5 lvl-2 gem boxes | 0.25 / 0.75 / 4 |
| 1770 | | Tylobic | 61,500 | 15–18 | |

- LoaGuard 1770: gem boxes measured 5–6, rested adds as many again; hero and rare gems estimated from the tier below; common gems measured; silver measured rested and halved.
- Tylobic's other guardian columns (1640 → 1770): ability stones 0–2, bracelets 0–2 (0–3 at 1770), fragments 5 / 10 / 15 / 20 / 35 / 40 / 60, 10–15 accessories.

## Ebony Cube (per ticket) and Haal's Hourglass (per clear)

gcalc and LoaGuard agree.

| Content | Lvl-1 gems | Leapstone | Lava breath | Glacier breath | Card XP | Silver |
| --- | --- | --- | --- | --- | --- | --- |
| Cube unlock 1 | 9 | 14 (T4) | 4 | 4 | 14,000 | 140,000 |
| Cube unlock 2 | 18 | 25 | 5 | 5 | 14,500 | 150,000 |
| Cube unlock 3 | 24 | 32 | 6 | 6 | 15,000 | 160,000 |
| Cube unlock 4 | 33 | 41 | 8 | 8 | 15,500 | 180,000 |
| Hourglass 1 (1730) | 45 | 10 (great) | 10 | 10 | 16,000 | 200,000 |
| Hourglass 2 (1750) | 54 | 12 (great) | 12 | 12 | 16,500 | 211,689 |

Hourglass 3 (1770, LoaGuard), with s sands: each item is its base × (1 + s), s 0–5; base 7 lvl-3 gem boxes, 15 great leapstones, 6 태초의 조각, 1 stage-3 engraving pouch, 14 of each breath.

## Chaos Gate and field boss (LoaGuard)

- Chaos Gate 1730: 3,500 bound gold, 4 large shard pouches, 6 lvl-1 gems, 6 of each breath, 6,500 card XP.
- Chaos Gate 1770: 7 bound gold bars (1,000 each), 8 lvl-1 gems, 1 soul leaf, 8 of each breath, 1 rare card pack II, 5 large shard pouches, 2 태초의 조각.
- Field boss 1730: 21 lvl-1 gems, 470 destruction crystals, 1,583 guardian crystals, 39 great leapstones, 3 of each breath, 2,500 card XP.
- Sevek Atun 1770: 1,026 destruction crystals, 3,018 guardian crystals, 63 great leapstones, 3 lava and 4 glacier breath, 3 soul leaves, 1 태초의 조각, 1 lvl-3 gem.

## Hell and raid bonus loot

LoaGuard hell, 1750, stage 0, per chest: base 5,200 shards, 26 destruction crystals, 170 guardian crystals, 4 great leapstones (Abundance ×10, hell only), plus the chest's own reward: 12 lava / 36 glacier breath; 28 transferred leapstones; 75 superior Abidos fusion; 600 destruction or 1,800 guardian crystals; 9 destiny / 7 chaos stones; 4 bracelets; 5,500 bound gold; 3 rare gem choices; 9 ability stone kits; 30 great leapstones.

loagg hell bound gold per stage:

| ilvl | Stage 0 | Stage 5 | Stage 10 |
| --- | --- | --- | --- |
| 1640 | 3,200 | 16,000 | 96,000 |
| 1700 | 3,500 | 18,000 | 108,000 |
| 1730 | 4,500 | 22,000 | 130,000 |
| 1750 | 5,500 | 26,400 | 156,000 |

loagg raid bonus loot (clear gold / bonus cost / material value / net): 1780 Belgardin 75,000 / 24,000 / 48,346 / +24,346; 1770 Belgardin hard 62,000 / 19,840 / 41,995 / +22,155; 1750 Horizon 3 and Belgardin normal 50,000 / 16,000 / 33,878 / +17,878; 1740 Serca nightmare 54,000 / 17,280 / 33,878 / +16,598; 1730 Denouement hard 48,000 / 15,360 / 28,219 / +12,859, Serca hard 44,000 / 14,080 / 27,691 / +13,611; 1720 Horizon 2 40,000 / 12,800 / 12,979 / +179; 1710 Denouement normal 32,000 / 10,240 / 10,165 / −75, Serca normal 32,000 / 10,240 / 10,810 / +570; 1700 Horizon 1 30,000 / 9,600 / 10,730 / +1,130, Mordum hard 27,000 / 8,350 / 18,604 / +10,254; 1680 Mordum normal 21,000 / 7,010 / 5,515 / −1,495.

## Fate Embers (one player's log)

A friend of the user logged every ember opened, per calendar year; screenshots in `research/income/fate_embers/<year>.png` (both 2025 and 2026 sheets are headed "2025"; 2026 is the 588 sheet). Play assumed by the user: 2025 12 characters 5 days a week, all year; 2026 6 characters 6 days a week, 2026-01-01 to 12-05.

| Year | Embers | Tradable gold (k: count) | Material chests L / M / S | Embers a rested-equivalent run |
| --- | --- | --- | --- | --- |
| 2023 | 126 | 10: 12, 3: 6, 1.5: 5 | 3 / 8 / 16 | no play counts |
| 2024 | 699 | 50: 1, 20: 20, 10: 34, 3: 38, 1.5: 9 | 9 / 38 / 136 | no play counts |
| 2025 | 909 | 200: 2, 100: 4, 50: 6, 20: 28, 10: 66, 3: 10, 1.5: 1 (2,587 an ember) | 15 / 40 / 187 (26.6%) | 0.243 |
| 2026 | 588 | 300: 1, 200: 2, 100: 9, 50: 20, 20: 59, 10: 39 (7,092 an ember) | 7 / 13 / 72 (15.6%) | 0.312 |

The rest are card packs, card XP, silver, engraving chests, and in 2025 leapstone, support, shard and stone chests (short-lived, left out), in 2026 astrogems, cores and Abidos.

**The Discord log behind the sheets** (2026-12-05; trust it over the sheets). The friend's Discord archive, one message per drop with a timestamp and a free-text label: DiscordChatExporter HTML in the user's Downloads, kept out of the repo (`arl_ #archive - *.html`; the 2026 channels and their threads in `Downloads/ember_threads/`, from the CLI: `DiscordChatExporter.Cli export -c <channel ids> --include-threads All --utc -o <dir>/` with the GUI's token in `DISCORD_TOKEN`; the GUI export leaves threads out). `research/income/fate_embers/parse_discord.py <Downloads> <Downloads/ember_threads>` writes `discord_drops.csv`, one row per drop, every drop kept (UTC time, channel, message id, raw label, category, item, size: gold and silver amounts, chest S / M / L). It merges a label posted before its image, splits "left / right" and "+" messages, skips the year markers and tweet links.

- 2023-09-20 to 2025-12-31 is one channel. Yearly counts: 2023 156 (28 unlabelled images at the start), 2024 713, 2025 913; gold and chest mixes within one or two drops of the table.
- 2025-01-22 to 02-25 added 104 drops of a short-lived table (single honing materials, taps, transcendence, books) on top of the usual ~18 a week; without them 2025 is 2,894 gold an ember and 29.8% chests (totals a week unchanged).
- Within 2025 (a week, play unknown): to 07-23 17.8 embers, 38.8k gold, chests 0.21 / 0.90 / 4.69; 07-23 to 11-19 15.6, 52.1k, 0.47 / 0.65 / 2.88; 11-19 to 12-31 4.6 embers, 53.7k gold on 28 drops (one 200k), with gaps of 5–11 days. Gold an ember rises through the year. The late-2025 low is the player doing almost no chaos for six weeks after the Kazeros final act (2025-11-19, the user): weeks from 11-26 have 1, 1, 0, 4 drops, back to 15 from 12-24; `income.py` leaves 11-19 to 12-31 out (chests a run +18% against keeping it).
- 2026 has one thread per drop type (the thread name is the item, messages are running numbers). 607 drops to 12-03: gold as the table but one 10k fewer, chests 7 / 13 / 72 exact; the extra 19 are mostly epic astrogem, engraving stone, core essence and Abidos threads started in November.
- 2026 splits at 2026-04-15 (Chaos Rift 1730, rift embers), not 01-01 (a week): 01-01 to 04-15 ~9.3 embers, 23–34k gold (2.6–3.5k an ember, like late 2025), ~2 chests; 04-15 to 12-05 13–16 embers, 93–145k gold (6.7–9.9k an ember), ~1.2 chests, L almost gone. Gold is lumpy: 50k+ drops are 54–75% of it in every period.

## Prices behind the tables

- **gcalc, KR, 2026-10-25:** destruction crystal 8.3, guardian crystal 1.7, great leapstone 22; T4 destruction 1.6, guardian 0.3, leapstone 3.0; shards 0.098; silver 0.007; lvl-1 gem 144, hero gem 26,800, rare 98.3, common 3.5; lava 469, glacier 414; card XP 1.2. Lvl-1 gems priced at (lvl-5 겁화 + lvl-5 작열) / 162.
- **Tylobic, EUC, 2026-10-22, T4.1 / T4:** red 20.48 / 3.99, blue 4.96 / 0.76; leapstone 17 / 10; shards 0.074; fusion 142 / 103; glacier 417, lava 394; circulated 125, transferred 400 (estimates); lvl-1 T4 gem 198.4; cube ticket (1720) 19,995, Haal's Hourglass (1750) 20,652, Chaos Gate (1770) 16,186, Sevek Atun (1770) 43,805. Sheet totals check out as quantity × these prices.
- **loagg (Open API):** 운명의 돌파석 5, great leapstone 25, Abidos fusion 198, superior Abidos 269, circulated 100, transferred 250.
