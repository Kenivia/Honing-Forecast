# Relic engraving book prices (KR)

A structural model of 18 relic books in Korea (14 of DPS, 4 of supports), with six learned parameters; the sizes of gold costs and of bound books are known or assumed: `research/forecasting/models/relic.py`, page `gui/relic_page.py` (`pnpm forecast`, "Relic books (KR)").

## The test rule

- **Trained on KR days 2024-07-10 to 2026-02-03** (`LOCK`; until 2026-12-28 it was the first third, to 2025-05-04, then the user extended it to have Paradise in it). Everything later, prices and trade counts, is held out until the user says it may be read: then set `OPEN = True`. `load` filters it out before it reaches memory. Don't read it in another way (the dataset, the GUI's data page, price talk on the web).
- **NAE and EUC come later** as a second test: they start 2025-07-09, nine months after the West's release, and have no trade counts. Not opened either.
- **Known to the model after the cutoff:** dates of raids, shops, the vambrace, and the raids' gold; nothing about what they do to books.

## The page

The slider **Training cutoff** goes through every week from 2024-10-01 to `LOCK`. Fits and forecasts are read from `research/forecasting/runs/relic/<hash of the settings>/` (not in git), so moving it takes no computing. **After changing the model or its data, recompute them:** `python -m forecasting.relic_cutoffs 8` in `research/` (8 processes; about 10 minutes). Fitting again moves the medians by about 2%, so this also replaces the recorded forecast's fit. Other pouches, bound books or sampler settings (sidebar) have no stored fit: the page offers to make one for the cutoff shown. Scenario sliders simulate anew, about a second. Forecasts always run to 2026-12-22, the day before Part 2.

## The model

Price = what the next roster in line pays. Rosters differ in what they pay for combat power; each week's books go to the highest, who leave a book's market at 20. Log price = log gain + spread × z(share of the book's users not done) + 0.5 × log(raid gold) + log(share of it left for books) + random walks (one shared, one of the support books, one per book, all of one size).

| Learned | Meaning | Value (5-95%) |
| --- | --- | --- |
| `spread` | how fast a DPS book gets cheaper as its richest buyers finish | 1.30 (1.08-1.53) |
| `spread_sup` | the same for the four books of supports, who differ more in what they pay (many didn't bother) | 2.14 (1.76-2.52) |
| `base` | books a week of a kind with drop rate 1 at launch, log | 7.58 (7.42-7.74), 2,000 |
| `raid` | books each raid release adds, log; also stands for difficulty and access | 0.19 (0.13-0.24), +21% |
| `shock` | weekly movement of prices the model doesn't explain, log | 0.06 |
| `noise` | the same for books dropped, log | 0.09 (0.07-0.11) |

| Known or assumed | Meaning | Value | From |
| --- | --- | --- | --- |
| `LINK` | how strongly prices follow raid gold: 0 not at all, 1 fully | 0.5 | assumed, the data can't tell; a slider on the page |
| `CUTTING` | thousand gold a character at 1700+ spends a week on cutting astrogems, from Act 4 on, without end (the user) | 36 | 4-5 epic gems a week (the user) × 9 turns × 900 gold |
| `SHOP` | gold a roster spends in event shops per gold paid for the pouches that were sold on | 2 | pouches opened at home and other wares; fitted it was 2.2 |
| `GAUNTLET` | the vambrace, by item level | 33-195k a character a week | the West, below |
| `pouch` | untradable choice pouches a roster gets a month, from Act 3 (2025-01-22) | 0.5 | the user |
| `netherworld` | untradable random books from Paradise's Netherworld (나락), from 2025-11-12, spread over all 43 kinds, × what its odds give | 1: 0.77 a week for a character at 1700, 0.94 at 1730, 1.11 at 1750; 4.4 to 5.8 for a roster | client odds, `netherworld.py` (rules: `Game/Paradise Hell.md`): 3 rare keys a character a week, 10% become a Netherworld key, the player leaves after the first strike (the user) and takes the books whenever offered |

- **A roster is six characters:** a main at the front and alts 14, 19, 21, 25 and 30 item levels behind (medians of 120 rosters, HF analytics). Each clears its best 3 raids at that week's clear gold, cuts of older raids included. Alts reach a new level slowly (63% in 20 weeks, assumed; low alts rarely hone), the main in 6.
- **Honing is a steady cost that keeps its share of the gold** (the user), so it moves nothing in the model, Serca honing included. From the West: the item level of a fixed place in the line (lostark.bible shares, `population.py`) times the gold of the steps passed (`step_costs`), tap gold a character a week from 2 weeks before Serca to 26 after: the top 10% of characters 33, 44, 26, 26, 24k by period (-2-5, 5-10, 10-15, 15-20, 20-27), the top 10% of mains 26, 44, 33, 36, 44k. No burst that ends; the launch weeks lie between two pages. After the vambrace item level no longer shows the spending. In Korea the climb between raid levels costs a main 47-52k a week in T4 and 63k in Serca, about as much more as raid gold grew.
- **New systems take no burst of gold in the model** (advanced honing 21-40 with Act 3, the ark grid with Act 4), though dear books did fall after both: see Fewer parameters.
- **The vambrace** (with Belgardin, KR 2026-08-05) costs what the West spent on it after 2026-10-21, by item level (`GAUNTLET`), at full for 7 weeks and half after, for good. From gear lookups of 141 rosters of site users (scripts/analytics; each roster one weight, characters that spent nothing included, gold spread evenly between lookups), tap gold a character a week in weeks 1-2, 5-7 and 8-10: nothing below 1750, 40, 27 and 18k at 1750-1769, 100, 82 and 52k at 1770-1779, about 200, 200 and 112k from 1780. The user: they are veterans, so a stand-in for how people treat the vambrace, not for who buys books.
- **The next buyer stands a little behind the front:** at Belgardin the main is put at 1760, not at the 1770 of its Hard mode. In the West mains 8-10% down the line of rosters were at 1758-1766 thirty weeks after Serca, as Korea was at Belgardin (1738 at Serca, 1747-1753 ten weeks on, much as the model has them). So a roster pays 33-37k a week for the vambrace, then 19k. With the main at 1770 it is 44-93k and grudge ends 3k lower.
- **Prices follow raid gold only in part** (`LINK`): extra gold may go into the alts that earn it (nine tenths of it, in the model), or to rosters that are done with the book. The likelihood is the same from 0 to 1 (1578.8 to 1577.7); fitted with a flat prior it is 0.34 (-0.89 to 2.48). Forecasts prefer a weak link: from many dates (as below) error 0.132, 0.139, 0.154, 0.170, 0.182 at 0, 0.25, 0.5, 0.75, 1. But all of them share one autumn (raid gold +45%, grudge 320k to 150k), so this is not used to set it.
- **Event shops take gold too** (the user): the Golden Frog (KR 골두껍이, 2025-04-30 to 05-27) sold a roster 6 random pouches a week for 20,000 gold each, 5 gem shard pouches for 2,000 and a character 50 honing boxes for 28,000 in all (official notice 13110, item table). Thaemine Extreme's pouches cost 20,000 as well, Snowflake Argos's none.
- **The ark grid also takes gold for good** (the user's idea): gems keep coming and each costs gold to cut. An alt that reaches 1700 earns about 30k more a week and spends about as much on gems, so it adds little to what is left for books.
- **Gold left is not gold spent on books.** What a roster pays moves 1:1 with the share left, and by `LINK` with raid gold itself; all other spending (normal honing, accessories, ...) is assumed to keep its share of it, and a change of that share ends up in the shared random walk. Trades of the 18 books are worth about 8% of all raid gold (3 to 27% by week, with 200k rosters). Costs are measured against all raid gold: if only half of it is free to spend, they move prices twice as much.
- **Drops and event pouches are told apart** by the 18 books' counts each week: random pouches add the same number of every kind, drops come at 1 : 2 : 3. Golden Frog sold about 11,000 of each kind a week, Thaemine Extreme a flat 2,500 for exactly its six weeks, Snowflake Argos 4,000 falling to 900. Events after the cutoff that aren't running yet are taken as 2,500.
- **Combat power and supports:** from its announcement (2025-05-20) the four books' prices move within weeks to the ranking of their combat power gains, measured on 6,000 real supports (per 5 books at item level 1700: Magick Stream 0.89%, Drops of Ether 0.52%, Awakening 0.40%, Expert 0.30% through HP; the shown combat power follows the table with slope 1.00-1.01). Before, Awakening was cheap for its gain and Expert dear; Magick Stream and Drops of Ether already sold at theirs, so little changed for them. Only the ranking among the four is moved: their common rise is not explained.
- **Supports** (24.6% of characters) use the same four books and no others here. These drop for everyone (Magick Stream and Drops of Ether at 3 times the rate) and only supports need them. They open no pouches (the user: most rosters aren't pure support). Their books count in the fit from 2024-09-04, when their prices had settled. As a group they kept pace with DPS books though they fill up faster; that average drift is taken out of the fit, or it bends `spread_sup`.
- **Bound books are not in the supply:** `raid` and the starting supply are fitted on trades, so they stand for everything tradable (raids, embers, gates, bosses). Bound ones lower what a roster still has to buy, **only while it hasn't finished the book** (the user): each week's sales count against what is left to buy that week, so later bound books don't undo earlier purchases.
- **A pouch is opened for the dearest DPS book its player uses,** by the week's prices (in the forecast, each path's own last week). So pouches move to grudge once it is dearer, and the two stay near each other. Which books are used together comes from real characters.
- **Leaving players are not a parameter:** a leaver takes both books and need along, so the share done stays the same. Assumes a playerbase of steady size.
- **Fixed:** 200k rosters (a community estimate of about 150k players in April 2025, arca.live/b/lostark/135130456; `spread` makes up for it. The Golden Frog's pouches sold on make 79k rosters buying all 6), 6 weeks for a raid's books and gold to arrive, 4 for combat power's ranking.
- **The common level of prices counts in the fit only from February 2025** (`LEVEL`, after Act 3's fall): before, prices rose 0.8 (log) while buyers filled up, which nothing here explains. The ratios of the books count from the start.
- **Weekly draws have fat tails** (Student-t(4)), cut at 10 steps: uncut, one path in a few thousand got 500,000 times the books in a week and broke the forecast.
- NUTS, about 25 s; forecasts take 1,000 paths.
- **Demand against supply** (page tab): demand can't be observed, and in a week it equals what is sold. So the tab compares books sold since launch with the books players would have bought in all at one fixed price, that of the last training week without an event, worked back from the (simulated) price. The lines meet that week; wanted above sold means a price above that week's. All books together are added up at that week's prices, or the cheap ones with high drop rates dominate.

## Inputs

- `relic_books.csv`: combat power gain per 5 books (client's table, relic step 0 to 4; Part 1; of supports measured, above) and relative drop rate, read off training trade counts.
- `relic_calendar.csv`: KR dates, the main's item level at each raid release, sources. Checked against the West's events (`scripts/market/events.csv`): each came about three months earlier in KR. The Extreme raids of April-June and September-November 2026 gave untradable choice pouches (West notes), so they are not in it. The West's Golden Frog of May 2026 has no KR date found.
- `relic_raids.csv`: clear gold per raid and difficulty with every change, from the KR notices of 2025-06-25 and 2025-12-10; a KR table by item level from winter 2025 gives the same totals. **Assumed:** when the cut announced in March 2025 took force, the West's gold for Horizon Cathedral and Belgardin, and a cut in June 2026 (the West's of 2026-09-16).
- `netherworld.py`: books a character gets a week by key tier, from `frontend/Data/paradise.json` and the altar odds.
- `inputs/relic_sets.csv` (not in git): share of characters per set of books used together, West, December 2026.

## Forecast made in May 2025 against what came (39 weeks, 2025-05-07 to 2026-01-28)

The only test on data nobody had looked at. Two forecasts of the model as it was then (no `sink`, `grid`, rosters, `spread_sup` or ranking), frozen before the rest was opened: with `netherworld` 3 and half of supports buying before combat power, and without. Their runs are gone. Mean log error:

| | With both | Without | Same as last price |
| --- | --- | --- | --- |
| DPS books, ratios | 0.258 | 0.260 | 0.336 |
| DPS books, common level | 0.231 | 0.241 | 0.192 |
| Support books, ratios | 0.633 | 0.608 | 0.626 |
| Support books, common level | 0.255 | 0.184 | 0.267 |

- **Ratios of DPS books work out of sample:** a quarter less error than no change. Adrenaline reached grudge's price in June 2025 and stayed within 8% of it, as forecast (1.04 in July). 94% of DPS prices fell in the 90% band.
- **The level doesn't:** close on average until August 2025 (mean error 0.09, the rebound after the Golden Frog shop included), then too high: it misses the swings around updates (grudge 323k in August against 245k, 190k in October against 265k, 150k in January 2026 against 239k).
- **Support books: no skill.** Awakening rose 2.9 times against DPS books from the week of the combat power announcement (2025-05-20) and stayed there, Expert 1.5 times; Magick Stream fell to 0.4 and Drops of Ether, after a jump, to 0.9.

## Backtests of the model as it is

Fitted before each cutoff, forecast to 2026-01-28, mean log error against keeping the last price. **The design was made after seeing these months,** so this shows that it fits together, not that it predicts.

| Cutoff, weeks | DPS level | Support level | DPS ratios | Support ratios | Top 5 DPS books |
| --- | --- | --- | --- | --- | --- |
| 2025-03-03, 48 | 0.100 / 0.535 | 0.236 / 0.216 | 0.354 / 0.462 | 0.581 / 0.649 | 0.217 / 0.227 |
| 2025-05-04, 39 | 0.132 / 0.189 | 0.344 / 0.270 | 0.233 / 0.336 | 0.584 / 0.612 | 0.211 / 0.210 |
| 2025-08-17, 24 | 0.113 / 0.306 | 0.127 / 0.444 | 0.241 / 0.228 | 0.102 / 0.164 | 0.275 / 0.427 |
| 2025-11-09, 12 | 0.082 / 0.174 | 0.111 / 0.229 | 0.169 / 0.167 | 0.049 / 0.045 | 0.069 / 0.211 |

- The 90% band holds 86 to 95% of prices.
- **From every weekly cutoff** (the page's slider; to 2026-01-28, DPS level): from January 2025 on the error is 0.148 against 0.288 for the same price, better at 45 of 56 cutoffs. Before mid November 2024 it is worse (0.5 to 1.0 against 0.3: launch). **It also loses when the cutoff falls in a passing dip,** as it takes the low price for lasting: June 2025, after the Golden Frog (0.32-0.38 against 0.20-0.23), and mid September to October 2025 (0.18-0.34 against 0.14-0.17). Letting shocks fade did not help (Don't try).
- **The dearest books come out too high after a new system:** grudge at the end of January 2026 (150k in fact) 219k from August, 180k from November; 138k and 137k from March and May. It fell 19% in Serca's first weeks, which nothing in the model explains.
- **Not explained: the level of support books** from May 2025, when combat power was about to come (no better than no change).

## Fewer parameters

Until 2026-12-29 the model learned fourteen numbers, and most hardly moved the forecast (the user: "way too many variables"). From their 5% to their 95% value grudge in December 2026 moved by 1k or less for `flow` (price drop per 1% more sold that week), `grid` (gold on gems), `opening` (gold the T4 launch took) and `shop`, 17k for `sink` (burst of gold into a new system), 31k for `link` (which only repeated its prior), 39k for `raid`, 25k for `spread`, 17k for `base`. The three price shocks were one number (0.058, 0.063, 0.059).

Mean over backtests from 2025-03-03, 05-04, 08-17 and 11-09 to 2026-01-28 (they overlap, so differences of 0.01 mean nothing; score is the CRPS per DPS book, lower is better):

| Version | Learned | Score | DPS level | Error a DPS book | Top 5 | Grudge, December 2026 |
| --- | --- | --- | --- | --- | --- | --- |
| Before | 14 | 0.171 | 0.117 | 0.228 | 0.159 | 107k |
| **The model now** | 6 | 0.164 | 0.108 | 0.235 | 0.194 | 90k (29-294) |
| Supports with the spread of DPS books | 5 | 0.166 | 0.116 | 0.236 | 0.185 | 80k |
| With bursts of new systems at 0.25 (and slow rise) | 6 | 0.164 | 0.127 | 0.234 | 0.185 | 99k |
| Without any gold | 6 | 0.180 | 0.159 | 0.260 | 0.242 | 75k |
| Price stays the same, with shocks | 4 | 0.261 | 0.302 | 0.358 | 0.265 | 142k |

- **What went with no loss:** `flow`, `sink`, `opening`, the slow rise (buyers paying more again only over 13 weeks, the user's idea), fresh buying power with each season (3%), rosters giving up on the Netherworld after 2 or 3 finished books (the user's; it moved the end by 2k).
- **What it lost:** the fall of dear books after a new system, so the top 5 are off by 21% instead of 17%, and the 90% band holds 88% of prices instead of 94%.
- **Fixed sizes were checked by refitting:** `LINK` 0 gives 74k at the end, 1 gives 105k, no gold on gems from the start 86k.

## What the data to February 2026 shows

- **Prices fall after a new system opens** (not in the model): by about 32% within 2 weeks of Act 3 and 6 weeks of Act 4, by 13% in 3 weeks after Serca; after Act 2 they rose.
- **The Golden Frog's 36% drop has two causes:** its price of about 100k a roster a week (at once), and filling up. From 2025-04-23 to 05-28 DPS books fell 0.42 (log), of which rosters filling up explain 0.27, 0.16 of it more than at the usual pace. Part of the drop was made up in its last week (combat power announced, closing in sight), little after.
- **What looked like more supply in summer 2025 was Thaemine Extreme's pouches,** not the seasonal update: drops didn't rise. Drops did double in the first week of 2025-06-25 and 2025-08-20 (a rush on day one, not an error in the data), so the supply noise has fat tails.
- **Serca's fall (KR, January 2026) was a dip, mostly in dear books, with no cause in the patch notes.** Grudge by day: 180k on 01-07, 196k on 01-10, 135k on 01-20, 155k on 01-31. By 02-01 books over 100k stood 9% below the week before Serca, those of 50 to 100k 2%, cheap ones 21%. Gems at level 10 fell 4 to 7%, so no general shortage of gold. The notices (13339, 13350, 13354, 13360) name no source of relic books, no shop and no change to these engravings; Serca's workshop sells none. What players said on 01-19 (fmkorea 9398712903, few comments): Serca drops more books (two in Nightmare for four players), whoever wanted to read them was done, and event books were expected for February. Drops sold did rise by about 30%. Untested: the end of Paradise season 1 on 01-14 (keys used up before it; season 2 from 01-21, when prices turned), and thorns, which hold back most of the transfer to the second week.
- **`netherworld` can't be told from prices yet:** with 11 weeks of it, 3 times the odds forecast as well from November as the odds themselves (DPS level 0.115 against 0.104). **`pouch`:** 0 to 1 a month fit the same, 2 is clearly worse.
- **Random pouches and drops can be told apart:** a pouch event adds the same number of every kind (Golden Frog: about 1,530 a day of each), drops add 1 : 2 : 3 by drop rate (Act 3, 2025-06-25, Serca). 2025-12-10 was a mix.
- **Few finish:** 110k grudge books sold by late April 2025, enough for 5,500 rosters. Books read without a sale are not counted.
- **Gain × usage × books sold explains 92% of price differences** between the 14 DPS books (to May 2025), but a plain regression on the same three does as well.

## Forecast recorded before the rest is opened (run e3b8eedeeb0d, from 2026-02-03)

Median and 90% band in thousand gold; now: grudge 150, Keen Blunt Weapon 121, Awakening 48, Expert 28, Magick Stream 8.5.

| | 2026-06-24 | 2026-09-09 | 2026-12-16 |
| --- | --- | --- | --- |
| Grudge | 124 (57-262) | 103 (40-265) | 92 (29-278) |
| Keen Blunt Weapon | 102 (46-214) | 85 (32-218) | 78 (25-245) |
| Awakening | 31 (12-78) | 23 (7-73) | 17 (4-64) |
| Expert | 18 (7-42) | 13 (4-41) | 10 (3-37) |
| Magick Stream | 4 (2-10) | 3 (1-9) | 2 (0-7) |
| Adrenaline ÷ grudge | 0.97 (0.52-1.69) | 0.94 (0.46-1.97) | 0.89 (0.41-2.01) |

**Score the two before it as well,** both with fourteen parameters:

| Median (90% band) | 2026-06-24 | 2026-09-09 | 2026-12-16 |
| --- | --- | --- | --- |
| `link` fitted: grudge | 146 (62-318) | 130 (47-348) | 113 (33-342) |
| Keen Blunt Weapon / Awakening / Expert / Magick Stream | 115 / 36 / 20 / 5 | 101 / 27 / 16 / 3 | 95 / 20 / 11 / 2 |
| Raid gold counts fully: grudge | 164 (71-339) | 151 (58-421) | 143 (41-429) |
| Keen Blunt Weapon / Awakening / Expert / Magick Stream | 129 / 41 / 23 / 5 | 126 / 34 / 20 / 4 | 116 / 26 / 15 / 2 |

Grudge at the end by what is assumed after the cutoff: `LINK` 0 / 1 76k / 111k; no vambrace 95k, twice the spending 89k; nobody cuts gems any more 127k, 1.5 times as much 74k; `netherworld` 0 / 2 times the odds 103k / 69k; `pouch` 0 / 1 a month 99k / 80k.

**Horizon Cathedral's gold is character-bound** and counted like any other. Left out, with the next best raid in its place, grudge ended at 178k instead of 182k (an earlier version, raid gold counted fully): only 3 raids a week pay, and the one it replaces pays 38-42k against 40-50k. If it takes a paid slot and its gold is worth nothing for books, 110k, mostly because after the June 2026 cut (assumed) its 40k would beat Act 4 Hard's 38k for alts too. Bound gold can pay for cutting astrogems (KR notice 2025-08-20) and honing, which frees tradable gold, so counting it is probably closer.

**What moves it:** with median parameters and no shocks grudge goes from 150k (2026-01-28) to 86k (12-16): buyers filling up -53%, raid gold +21%, its costs nothing in total (gems weigh less as gold grows, the vambrace takes that back). Raid gold itself rises 46% (532k to 775k a roster a week): 73k from alts still reaching the raids up to Serca, 113k from Horizon Cathedral, 57k from Belgardin; nine tenths of it goes to alts, which are assumed to follow the main at fixed gaps.

**The band is wide because of the weekly shocks, not the parameters:** grudge at the end is 71-100k with the parameters' uncertainty alone, 29-281k with the shocks alone (mostly the one all books share). What is set by hand counts as certain, so its uncertainty is missing from the band.

## How far ahead it is of use

Grudge from 2026-02-03 (150k), 50% and 90% bands: 4 weeks 129-168k and 107-209k; 8 weeks 119-176k and 89-234k; 26 weeks 82-165k and 50-267k; 46 weeks 58-146k and 29-278k. Chance of being below today's price: 55% after 4 weeks, 69% after 26, 76% after 46. One book moves about 10% a week for reasons not in the model. For a 90% band of × 1.5 either way 46 weeks ahead that would have to be 3.6%, so nearly 90% of the weekly movement would need an explanation. Shorter horizons, and comparing scenarios (the shocks are the same in both), are where the model says something.

## Next

**Data that would help** (looked up 2026-12-29, nothing collected yet):

- **Legendary engraving books in Korea:** also read 20 and done, 43 kinds. loachart has daily candles from 2022-02-26 and trade counts from 2023-02-20 (item names `(전설)원한 각인서`; checked for 6 kinds, through a page of the site). Nearly five years against 82 weeks. Cut them at `LOCK` too.
- **A panel of Korean rosters** from the official API: `siblings` gives the roster, `engravings` each engraving's grade and level (`ArkPassiveEffects`: steps of 5 books). Would show who has finished, whether alts follow, and where more gold goes (`LINK`). From 2026-12-23 it shows Part 2, where relic books still count but slots, manuals and gear differ. How many have finished by now is part of the test: store, don't read. The sample of names is the hard part (rankings lean to the top).
- **A question to site users who are not done:** which book next, at what price, and where 50k more a week would go.
- **When things were announced,** not only released (broadcasts, patch previews): Korean notices are archived.
- **What it can bring:** knowing the four demand and supply parameters exactly leaves the 90% band at the end as it is (29-281k against 29-278k). Only explaining weekly movement narrows it: `shock` × 0.75 gives 38-207k, × 0.5 50-158k, × 0.25 65-123k. Data on players makes the model right, not sharp.

- **Korea ahead of the West:** the same updates come 3 months later, so a Western forecast could use what Korean books did. On 15 honing materials (July 2025 to May 2026, dates matched by update) Korea's 13-week move correlates 0.49 with the West's item by item (0.3 on the same calendar date), and 0.5 of it takes the error from 0.78 to 0.65 (EUC; fitted on the same data). It says nothing about the materials' common level (correlation -0.5). Books not looked at: locked.
- **The launch is only partly explained:** prices rose 0.8 (log) from July 2024 to January 2025. Honing itself is steady (the user), so what held them down at first is open; the common level of those months is left out of the fit.
- **Dear books after a new system** fall more than the model says, probably because the new system is the better buy. The gold per 1% of each system (`research/combat-power-gate/`) could say so without a learned number.

## Don't try

- **Don't put `LINK` on the gold left after costs** instead of on raid gold: DPS level error 0.130, 0.161 and 0.081 in the three backtests against 0.099, 0.102 and 0.068, and the same forecast.
- **Don't average vambrace spending over heavy spenders:** by gold over character-weeks it looks like 160, 65 and 18k at 1770+, 1750-1769 and 1730-1749; counting each roster once and grouping by the level at the time, the last is about nothing.
- **Don't expect much from giving lasting drops their own price effect:** 0.22 (against 0.09 for event pouches) and 0.5 log likelihood. Not worth a parameter.
- **Don't take honing as a fixed amount of gold:** it makes every change of raid gold count more. The more of it, the worse: log likelihood 2 below at 20k a character a week, 10 below at 35k; error from many dates 0.193 and 0.272 against 0.170.
- **Don't let event shop gold come out of savings that refill** (4 to 20 weeks): forecasts as well, but no longer explains the drop at the opening.
- **Don't let the shocks fade back to the model:** it fits far better (20 log likelihood, 5-6% of the gap closing a week) but only by following the launch catch-up. From many dates its forecasts are worse (error 0.27 against 0.19) and 33 to 56% of prices fall in the 90% band 13 to 26 weeks ahead. A lasting and a fading part together gain nothing over a random walk, and the books' own shocks add up as a random walk too. Unexplained moves over 13 or 26 weeks look small for a random walk only because the history is short.
- **Don't look for the shared shock in Korean material prices:** the weekly moves of 13 materials and gems explain none of it on left-out weeks, the same week or the week before. Only level 10 gems move along a little (correlation 0.2 to 0.4).
- **Don't count raid gold a week later:** it removes the shocks around the cut of 2025-12-10 (+0.26, -0.24) but forecasts the same from many dates (0.190 both).
- **Don't shrink what a roster has to buy for all sales so far when bound books come in:** it undoes purchases of rosters that finished, and made the end of the forecast swing from 198k to 22k with 0 to 12 bound books a week.
- **Don't go back to more parameters without data for them** (see Fewer parameters). A version with 33 (rosters, joining, leaving, a usage correction per book, a step per raid, a release pulse, a gold elasticity) backtested only slightly better on ratios (0.152) and worse on the level (0.153); most of its parameters stayed at their priors.
- **Don't fit `pouch`, `netherworld` or `LINK` on the training window:** the likelihood is flat in them.
- **Don't judge the model by its fit across books:** see the 92% above.
- **Don't price support books at their combat power gain outright** (level from DPS books): with a spread DPS books allow, it wants Magick Stream to triple. Only the change of ranking works.
- **Don't let every character of a roster want books equally** (a roster pays by how many of its characters use the book): log likelihood 5 below for 2 characters, 13 for 6. Rosters buy for the main.
- **Don't bring back a supply effect of seasonal updates:** with event pouches apart it is worth 2 log likelihood.
- **Don't lift all four support books at combat power** (more supports buying): log likelihood 12 below no effect.
- **Don't trust the forecast past Part 2** (KR 2026-12-23): engravings work differently there.
