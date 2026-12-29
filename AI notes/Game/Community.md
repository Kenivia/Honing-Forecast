# Community

What the community has on income per piece of content, which source the site takes and why. Gathered 2026-10-25 and 10-26. The tables as read are in `research/income/COMMUNITY TABLES.md`. Raw copies: `research/income/income_research_2026-10-26/community/` (the Tylobic extract) and `research/income/Raids, Dungeons and Guardians Rewards.xlsx` (the sheet, September 2026).

## What the site uses

- **Tylobic, "Raids, Dungeons & Guardians Rewards"** (Google Sheet `1YQpWt8iOK6yO5_7r3rvZZKkoRy8Z0aEAPHy11gYZZQ8`; `/export?format=xlsx` works without login; Global, EUC prices): Kurzan Front 1640–1720, Chaos Rift 1730–1770, Guardian / Shade, cube and hourglass rows, copied into `frontend/Data/income_community.json` for the Income page's Auto income (`Frontend/Income.md`). Averages with no sample sizes.
- **The client for raids** (`Game/Game files.md`, "Income in the client"): it has every gate, and the odds of books and cards. Tylobic agrees on every gate but three (Serca Normal and Behemoth bonus chest prices, Kazeros Normal's split per gate); take the client. Global raid totals equal KR's after the 2026-06-10 and 09-16 cuts.
- **KR tools** (LoaGuard, gcalc) to cross-check and for what Tylobic lacks: field boss, hell chests. **Chaos Gate, Sevek Atun and the hourglass are in the client** (`Game/Drop tables.md`): all within 5% of LoaGuard. gcalc and LoaGuard agree on every shared quantity, so they share one unnamed upstream.

## How they compare

- KR and Tylobic are within about 10% for rift 1730 / 1750, Kurzan Front and guardian silver. Rift 1770 differs most (LoaGuard's round numbers look provisional); Kurzan Front 1700 destruction is 512 (KR) against 630 (Tylobic).
- Cube gems: the wiki has twice gcalc's and LoaGuard's; hourglass 1 and 2, leapstones, breath and silver agree.

## How each values a run

- **Rested** is taken as 2× by everyone, and is: a second draw of everything (`Game/Drop tables.md`).
- **Bound materials** at the tradable market price, shown apart. LoaGuard alone subtracts what the character owns.
- **Random drops** as expected values; accessories, relic books and 편린 left out by gcalc and LoaGuard as too variable. Sand and cube tickets are worth the content they open (a sand ≈ one hourglass, which fits the (1 + s) scaling).
- **Silver and card XP**: Tylobic leaves both out; gcalc counts card XP at 1.2 g, which dominates its cube totals.

## Rules (official notices, wiki)

- Chaos Rift (1730 / 1750 / 1770), solo, timed; shares Aura of Resonance and the rest bonus with Chaos Dungeon and Kurzan Front. One entry costs 100 Aura; 40+ rest bonus spends 40 and "increases rewards". Its honing materials are character bound. Fate Embers (운명의 편린) drop at some chance.
- Sand of Trial drops from the rift, at most 5 held; Haal's Hourglass (weekly, per character) spends all of it and scales its rewards by (1 + sands).
- Guardian Shade (1730+): Guardian Raid rewards, gems and 편린 at some chance.
- Cube and hourglass tiers by item level: 1640 and 1660 cube 1, 1680 cube 2, 1700 cube 3, 1720 cube 4, 1730 cube 4 and hourglass 1, 1750 hourglass 2, 1770 hourglass 3. Cube tickets 1–2 a week from chaos content plus a guild shop chest a week per tier.
- Paradise: each descent 1–20 floors; Rare / Epic / Legendary keys 5 / 6 / 7 descents; weekly keys by Crucible placement (season 4's counts unpublished); no 1770 key tier. `Game/Paradise Hell.md` has the simulation.
- Waymark Mission: 100 points per weekly objective, 300 a week, each 100 buys one of four (chaos stone chest, soaring stone kit, 3 Lava or 9 Glacier breath), up to 1,000 banked; per roster by its highest character (the client's tooltip).
- Playtime Reward: the client's six rows, once a day per roster, live since 2026-04-15.

## Open

- Guardians and chaos content by the client's odds instead of Tylobic's averages (`income_community.json`), which agree within 8% (shards 22%): not done. It would give the spread and the books and cards too.
- 편린 outcomes: the weights of the prizes. The rate is in the client (`Game/Drop tables.md`).
- The upstream of the KR tables.
- Hell floor distribution: unsampled; simulate from the rules.
- Cube gem counts: wiki against gcalc / LoaGuard, a factor of 2.
- Weekly Purification gold (Tylobic, 226,000 at 1720+) looks too large; unchecked.
- Login track contents, guild shop free items, Growth Support (solo) shop sources beyond the client.

## Don't try

- **Don't use LOAGAP** (`loagap.com/efficiency/chaos`): its Kurzan Front tables are from before the binding (stones tradable, about half everyone else's stones, e.g. 283 destruction at 1700 against 512–630).
- **Don't take Tylobic's raid rows over the client**: Serca Normal's bonus chest is 4,480 / 6,720 in the sheet against 4,160 / 6,080 in the game, and Behemoth's 1,250 / 2,000 against 720 / 1,630.
- **Don't read Tylobic's xlsx export ranges as is**: it turns ranges like `11-12` into dates.
- **Don't fetch xloa.gg, namu.wiki or arca.live**: JS only or 403. Fandom pages answer 402; its `api.php` works.
- **Don't look for global sources at zockify, lostark-helper, maxroll, mobalytics or icy-veins**: nothing current (zockify is 2022).
- **Don't take Vortex's floor-100 odds as sampled**: 0.0019% / 0.46% / 5.10% for 5 / 6 / 7 descents sit close to plain uniform descents (0.00003% / 0.36% / 4.43%), so they are computed.
