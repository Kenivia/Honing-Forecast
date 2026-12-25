# Currencies

Silver, gold and Destiny Shards are read apart from the slots, in `crates/scanner/src/currency.rs`, on every scanned frame. Shown above the slot grid (`CurrencyBar.vue`) and added to the manifest.

## Where they are read

A total is the number just left of its currency's icon: the icon is template-matched in a small bound from an origin, and the number cut from the columns left of it up to the first wide gap.

| Place | Origin | Currencies |
| --- | --- | --- |
| Inventory | the inventory window, lone or in storage | silver, gold |
| Currency window | the `Currency` anchor | silver, gold, shards |
| Bar at the top of the screen (`Bar ...` templates) | the game area's top left, anywhere along it | all three |

- **Bands.** Silver is always roster bound, shards character bound. Gold is tradable, roster bound, character bound and deposit (bought on the exchange, held back a few days; counts as tradable), and only its tooltip says how much of each.
- **The currency window is assumed at its first place** (it can be moved and collapsed), searched only while the storage layout is closed; a moved one is not read. It is see-through, so it has no brightness curve.
- **The HUD and currency window hug the game area's left edge** (`ScreenInfo.corner`, `Bound::Corner`), which at 21:9 or ultrawide is left of the UI block.
- **The bar** is hidden while the storage layout is open, and the user picks its currencies and order, so it is searched along its length, last place first. It is drawn at the HUD Size (80 to 110%), its templates cut at 90%: all sizes are tried (`HUD_SCALES`), the best passing one kept for the session.
- **Small coins score low** (about 10 px at 80% on forced 21:9 at 1080p), so the bar coins' limit is 0.8 and a match failing the checks below is searched past (`find_shown`).
- **An icon must show its contrast** (`MIN_CONTRAST`: template matching ignores it, so one faint through a tooltip scores high) **and its tint** (`MAX_TINT_SHIFT`: matching is on grey, so the gold coin also scores high on the silver one). A failed match is not remembered.
- Coin templates include the rim and a margin.
- **Text is what is a fixed step above the strip's median** (`INK_ABOVE`), not a fixed level. No brightness estimate is needed, so the bar reads with no window open.

## Gold's tooltip

- **It sits at an offset from the coin it was hovered from** (`PlaceSpec.tooltip`; the inventory's flips left, the others never). Flipped, it hangs off the number's left end, so the title is searched over a range (`LONGER_NUMBER`, `SHORTER_NUMBER`). Pushed up by the screen bottom, it is at `PUSHED_UP_TITLE` or a line lower.
- The title has to be yellow (a white line matches the same words).
- **A short owned amount fits beside "Gold Owned:"**, making the tooltip a line shorter (`ONE_LINE_SHORTER`, told by `LABEL_ONLY`).
- The cursor covers the coin meanwhile, so spots come from where the coin should be or was last found. Stills have no cursor, so only captures test this.
- **Six lines are read:** owned, roster-bound, character-bound (each before "/99,999,999,999") and D+1 to D+3 (after the colon). **Tradable is owned plus the three deposits.**

## Votes

- A `Field` is a total (pooled over the places) or a tooltip line. Three agreeing reads settle it for the session.
- **Three reads go out at once**, each with the next of six margins (`MARGINS`), since a tooltip is often up under half a second and the recogniser drops edge digits at some widths. The same crop does not vote twice.
- **Margins are small left/right pairs**; margins that round to the same crop when scaled down are widened.
- **A read with broken digit groups does not vote** (`grouped`: every group after the first a multiple of three; spaces dropped first), but uses up its margin. Six reads without three agreeing is an error.
- A still screen is scanned on while something is unsettled (`currency_unfinished`).
- **Gold is its tooltip's sum** once all six lines settled, whatever total was read. Before that it needs a hover, and a disagreeing total is an error.

## Results and edits

`currencies` in the scan result: status (the slots' `SlotStatus`), reason, value, bands. Not good counts as missing in the manifest. `CurrencyDashboard.vue` edits per band into `currency_edits`; the scanner is not told, and `shown_currency` prefers the edit.

## Testing

`scanner-check` holds currencies to known bands: `test_stills/currency 1440p`, `ignored/scanner_tests/stills/hud_size` (every HUD size at both aspects) and captures. `print_statuses` (`tooltip_test`, `capture_replay`) prints every field's votes. Not tried: other brightness settings and resolutions than those, a lossy recording, the inventory's tooltip not pushed up. Known gap: a number half cut off by a tooltip can settle wrong or disagree.

## Don't try

- Don't match an icon on score alone: faint shards through a tooltip scored 0.978; the gold template scores 0.92 on the silver coin.
- Don't cut coin templates to the face: 0.86 to 0.90 at 1080 lines, 0.96 to 0.99 with the rim.
- Don't use a fixed ink level: a dim "1" peaked under 90 and was cut off.
- Don't use wide or symmetric margins: from 3 px left or 4 on, lines lost digits, and a wrong value settled three times over.
- Don't try other resizing filters or padding for dropped digits: each fixed some lines and broke others.
- Don't require exactly three digits per group: a missed separator ("3.423587") is common.
- Don't read one at a time: gold took three hovers.
- Don't trust the total over the tooltip's sum (half covered gold read "428"), or place the flipped tooltip at one offset (a 6-digit total put it 20 px off).
- Don't take the first HUD size that passes: 100% scored 0.943 on a 105% still against 0.973.
- Don't keep a 0.9 limit for bar coins and the tooltip title: at 810 lines both score about 0.84.
