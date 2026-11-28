# The Lost Ark Shop (F9)

What a pass reads there besides the currency exchange (`Overview.md`): Mari's Secret Shop and the products of the Crystal and Packages tabs. Code: `shop/`, apart from the Market and Auction House code: `mod.rs` (the window, and `shop::scan`, the one entry `run.rs` calls: which sections, how often), `mari.rs`, `products.rs` (tiles), `details.rs` (View Details), `preview.rs` (Chest Preview), `list.rs` (their scrolling lists), `exchange.rs`. **A deal or product is a purchase**: clicked are only tabs, Prev./Next, the page arrows, Leave, the top of a product's tile, View Details' rows (Ctrl+right-click), chevrons and X, and Chest Preview's menu entry, magnifiers, back and X. Anything that does not read fails the unit (Mari, or products): four tries, then the shop is closed and the section left out, the exchange unaffected.

## Mari's Secret Shop (section `mari`)

- The right panel of the shop's Home tab (the page F9 opens): 6 deals, priced in Blue Crystals, bought once per roster a period. A struck-out price is the bigger bundle's discount.
- **Periods are 12 h, changing at the same instant everywhere** (06:00 and 18:00 UTC in November 2026; NAE labels them 13~1 / 1~13, EUC 19~7 / 7~19). NAE and EUC showed the same items period for period.
- **Prev. reaches 6 periods back to front: 72 h**, so a reading every three days misses nothing. Prev. and Next grey out at their ends (crops `mari_prev_off`, `mari_next_off`).
- Read: Home tab (crop `mari_rotates`), back to the current period, the countdown to the next rotation, then page by page, each turn waited for by the period header changing. Period starts come from the countdown (rounded to the hour), not from the header's local times or a fixed UTC hour, which daylight saving may move. About 20 s.
- **No schedule in the client**: no table or string beyond the UI's labels; the list comes from the server. Finding a cycle needs a long record (D1 `mari`).
- Tylobic's sheet (`Forecasting/Community.md`) has a "Maris Shop" tab: a list of deals with quantity and crystals, no schedule. All 20 deals in common agreed; it calls the Delight Legendary - Rare Card Pack "Joyful" and lacks Honor Shard Pouch (L).

## Products (section `shop`)

- Tabs across the top (y 40): Home, Rec., Crystal, Packages, Special, Wardrobe, Stronghold & Services, Prestige, Essentials, All (54 pages, mostly cosmetics). Crystal (crystal bundles and bonus packs: the Royal Crystal to Crystal rates) and Packages are read; a few materials sit in Stronghold & Services, not read.
- A grid of 6 x 3 tiles, 219 x 254 from (547, 200): limit "left/limit" (none on the bundles; "[Monthly]" and the like are in the name), days ribbon (not read), name, price (a discounted one under the struck-through old one), currency (Royal Crystal, or the blue Crystal by its colour).
- **Read once a week**: the products change with maintenance, so a pass reads them only when `data/shop_read` is older than the last Wednesday 12:00 UTC (`shop/mod.rs`; delete the file to force it). They are the same in every region: whichever pass gets there first reads them. A failed read leaves the file alone, so every round tries again. Mari's shop is read once a round. `--quick` reads three products a tab and does not count.
- **Contents come from View Details**: clicking a tile's top flips it (end date, Buy at its bottom), clicking there again opens the window. Every product has one, crystal bundles included. Buy is at the bottom of the flipped tile and of the window: no click goes near either, and each is made only on a checked screen (`view_details`, `details_title` crops).
- The window opens right of a tile in the grid's left half and left of one in the right half (656 px apart). A product with skins also opens a preview panel on the far left, which closes with it.
- **The list**: 11 rows of 57 px, a wheel notch per row. A chest's contents are indented 47 px a level, marked by an "L" (`corner`; icon art can have the shape, so it must have nothing around it and the shallowest place wins). Counts are "x1200" at the right. Text is cropped to its own height, or the recogniser drops letters.
- **Numbers are read by the font** (`glyph.rs`), counts from after their "x": it matched the recogniser on all 2,833 counts of the 2026-11-28 runs, and says '?' where unsure instead of giving a wrong digit. Names stay with the recogniser.
- **The game lists at most three levels**, and nothing under some chests. Every row with nothing under it is asked for more:
  - **Chest Preview**: Ctrl+right-click a row; a chest gets a menu (`menu_preview`, see-through, so only its text is compared), anything else nothing. The menu opens below the cursor, which stays high enough for it to end above the window's buttons. **The preview can be dragged and the game remembers where to**, whatever it was opened from (a read failed four times after it had been moved), so it is found anywhere on screen by its title (`preview_title`; `ui::find`, the screen scanner's template matcher) and everything in it is placed from there. View Details does not drag. 10 entries of 50 px, a notch per entry; chests in it have a magnifier, back returns. Followed all the way down: progression chests are chains of different chests sharing names (Cadarum Isles: four 650-Crystal chests; Adventurer's Path: chests I to V).
  - **Achievement chests** (Level Complete packs) have no preview; their tooltip, beside the window, says "Contains a Chest of 2,600 Crystals".
  - "Chest of N Crystals" has no preview either: the name is the amount.
- **Left out** (`partial: true`): a chest listing more than 20 things (folded by its chevron in View Details; in a preview, not read on), and card packs, by name, not opened. The card package is otherwise some 900 rows. Closing a window unfolds everything.
- **Selecting a row can scroll the list** (sometimes to put that row first), and a cut-off name does not read the same twice: rows are found again by their ink (`show`), a highlighted row differing by under 70 pixels and another row by over 200.
- Names and counts are **as read, without spaces**; long names end in "...", and a "1" after "[" is lost ("[1st"). Neither window says whether a chest gives one of what it lists or all. Nothing is resolved to materials yet.
- 32 products (29 distinct) in about 12 min, about 370 entries. A further try of the unit keeps the products already read.

## What the Worker does with it

`GET /shop/<region>` gives one row per offer with the instant gold rate (`Frontend/External services.md`). Instant means selling Crystals to the exchange's highest purchase offer; Royal Crystals count at 238 per 100 Crystals' worth (the exchange's "Purchase Gold" lot). The user wants more cash to gold paths compared later (the Crystal tab is read for them). Periods recorded by hand before the scanner did: `ignored/market/shop/mari_observed.json`.

## In the game files

- **No offers** (checked on the 2026-11-18 tables): no product names, prices, periods or limits, Mari's deals included; only UI strings (`sys.ingameshop.*`), item definitions and `PaidProduct` (paid services' prices). They come from the server.
- **Chest contents are there** (`RandomBoxBase` -> `DropBase`/`DropEntity`; achievement chests have only their description) and agreed with the previews where compared. Not used: two chests can share a name ("Great Destiny Leapstone Chest" gives 20 or 10), and the shop only shows names. The screen scanner's `chests.json` cannot stand in for the walk: of 66 distinct chests read with contents (2026-11-28), 46 titles were not in it (spaces ignored), 6 were shared by chests that differ, 6 differed from the screen and 8 agreed.

## Checking

`shop_eval mari|grid|details|preview PNG..` runs the readers on kept screenshots (`ignored/market/shop/2026-11-28/`: Packages grid, Mari's six periods, View Details in `details/`). After a live read, check counts against their crops (`--strips`): a misread letter raises no error.
