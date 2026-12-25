# Hover tooltips

How the item tooltip is read, in `crates/scanner/src/tooltip`, as the last step of every scan. What a tooltip looks like, where it goes and what the cursor covers: `How the game draws.md`; read that before changing a constant here. Colours are compared after brightness normalisation, so Rust constants sit a few levels below on-screen values. Pixel constants are 1440p.

Each frame: find the title bar, read the title, the "Amount Stacked" number, the bind lines and any chest panel, work out which slot is hovered, and write onto that slot.

## Finding the title bar

- **A bar is told by its whole width** (`SHORT` in `detect_title.rs`): five rows in a row run the title's width, 16 px short at most; rows above need only half and say where it starts.
- **A window's header is not a tooltip** (same flat blue-grey over a dark body): a bar ending at a located window's right edge on its header's rows is skipped (`WINDOW_WIDTHS`, measured from recordings).
- **Where it is looked for** (`find_title_bar_wrapper`): nothing without a located window; otherwise a bound around the windows. A hover is first looked for at its last place, and whatever is found first is kept, so this relies on there being no false bars.

## Hovers and reading

- **A hover** is a tooltip that stays put with title text in the same columns, kept across frames. The title check matters: tooltips pushed up by the screen bottom land in the same place for neighbouring slots, and their votes would mix.
- **Reading is deferred** (`Pipeline.md`, "OCR runs elsewhere"): votes are cast when texts come back, maybe after the tooltip has gone. So the hover keeps what only its frame could tell, stays until its texts are in, and with no slot yet waits for one (`SLOT_WAIT_SCANS`), since a just-opened page's slots are recognised a few at a time.
- **Title, amount, chest and description are each a read of their own**, voted until three agree, one read of each kind out at a time. A read that cannot be wrong (exact title, exact chest rows, a description naming a book) settles at once. Reads per kind are capped. The newest frame's lines are held while a read is out, for hovers that end first.
- **What is read first** (`looks_hovered`): the game lights the hovered slot, so a slot scoring a little under its best (`best_score`) is lit. A tooltip's lines are held (`HOLD_SCANS`, the highlight fades in) until a slot it can belong to is lit or unseen, else they go behind everything (`LOW_PRIORITY`).

## Title

- The bar is split into text lines by hand, each inverted and resized to the recogniser's line height. The name is in the rarity colour and the "[X n]" count white, so a coloured name is cut to its coloured part, ending at a word gap with no coloured pixel (a hyphen is too thin to count). Only the last "[X" is cut as the count, since names have brackets of their own. White names keep the count and it is cut off as text, as is "(Bound)". With the count attached the recogniser drops the "III" of "Pouch III", a different valid item.
- A pixel is coloured when its channels are a sixth of its brightest apart (ancient's pale tan has thin strokes).
- **Each read of a title uses another margin** (`TITLE_MARGINS`): the recogniser doubles a first digit at one and not the next, and a still screen gives the same crop, so the same read, every time.
- **Accepted titles** are the `title` values of `scanner_setup/templates/items.json`, compiled into the crate: 0.9 similar (normalised Levenshtein) and 0.05 clear of the next, or exact. A hover's title is the table's string or nothing. A chest's title matches nothing.
- **Numerals are compared apart** (`numerals`, `numerals_are` in `items.rs`), since one wrong numeral barely changes similarity. A read's digits (and roman words, in titles) must be closer in edits to this title's than to those of every title differing by numerals alone, with at most a third wrong. So "(1l-14]" is "[11-14]" not "[15-18]", and a lone digit or "II" must read right. It is by rivals, not by a list of look-alike characters, on purpose.

## Amount and tradability

- The number is the yellow run at the end of "Amount Stacked". The recogniser doubles or drops a digit at some crop widths, so it is read from two plain crops with different margins, with a third from the yellow colour alone to break a tie; no two agreeing gives no amount. The line may run a little past the yellow if what follows is not white (compression).
- **Which line:** white label, yellow to the end. It is the first of a pair one line apart (stacked, then total) whose number starts where "Amount Stacked: " ends (`STACKED_NUMBER_LEFT`), else the first candidate starting there, else none. The check is needed: other lines ("Owned Phoenix Plume(s) x1529") also pass. English only.
- **Tradability** is "Tradable" only when there is no red right-aligned line *and* no lines merged into one block above the amounts (a cursor beyond its usual reach merges the bind line and "Untradable"). Character against roster bound goes by how far the bind line extends; a hidden line casts no vote.
- **A chest's tradability also comes from the game's table** when no tooltip gave one: the one way every chest the slot can be is bound (`bound_alike`, `read_status` in `scan_result.rs`), character bound left out in roster storage. Materials still need the tooltip or the assumed tradability.

## Books and the icon

- **Books of one kind share an icon** and differ by honing range. The title has the range, and the description has a line per level and the gear, which `item_from_body` turns into the `body` key of an `items.json` row. The level is every digit before the bracket ("11" comes back as "1 1"). The description is the better source (the cursor covers long titles).
- **The description is read** (`read_body`) only when the hover's icon is shared by several materials (`shares_icon`) or its title is that of bars bound in different ways (`bars_differ`). `described_by` turns the lines into votes.
- **The tooltip's large icon** is compared with materials' templates (`tooltip_icon.rs`), voted until three frames agree, only frames leading the next template by a margin: it is scored over the closest 75% of pixels at the best of nine one-pixel shifts, which absorbs cursor and background. Skipped for chest panels, and tried a few times at most.

## Hovered slot

`hovered_slot`: candidates are remembered slots holding the tooltip's icon, in the column it sits against, level or below. In order:

1. The only one, unless it never lit during the hover and its own count is another number (then the hovered slot is one matching nothing).
2. The one level with the tooltip, unless others were seen lit and it was not: a pushed-up tooltip lines up with some row now and then.
3. The only one whose own count is the tooltip's (no number is 1); of several, the only lit one.
4. The only one no other tooltip was tied to with another amount.

- **Being lit picks nothing by itself:** the highlight fades over a few scans from the slot the cursor came from, and the cursor's tail lights the slot below.
- The icon comes from the title, else the description's material, else the picture; a chest's is any icon of the chests its rows read as. With none, no slot.
- **A tie is taken back when a rival turns up** (`untie_rivals` in `slots.rs`): the cursor hides the hovered slot, so another stack in its column can get its tooltip. A slot keeps the icons written and the slots that showed none of them then (`passed_over`); when one is later recognised as one, the first slot loses what was written and needs hovering again. It goes by the new slot's own icon, not its alternatives.
- The slots beside a tooltip are those of the page last lit, since a tall tooltip covers its window's tabs.
- **Writes:** `hovered`, `tooltip_amount`, `tradability`, `label`, kept while the slot holds the same icon. A hover only writes what it read (a fading tooltip must not blank a longer hover's). `tooltip_failed` when it ends with no amount. Hand-edited slots are not written. The tooltip amount is the full number where the slot shows 9999.

## Chests

A chest is one of `scanner_setup/templates/chests.json` (`Game/Generated data.md`) and **its tooltip's rows say which**. Its title is not used (OCR loses a numeral alone on a second line, and one title is several chests), nor its icon. The structs live in the scanner crate and TypeScript, not core.

- **Rows** are text lines right of the icon column; close lines are one row, the last being "xN". Rows end at the first big gap (the body seems to run on into the shortcut hints).
- **Reading:** each line alone, with a margin across that changes per read (`CHEST_MARGINS`), never reaching left of the text start (`text_left`): with the icon's edge in, the read collapses.
- **Fit** (`chests_listing`): every row is a content of its own, name 0.8 alike, count equal; a by-class chest may have up to `extra` unplaced rows. Chests with all contents present go first.
- **A tooltip that does not list everything** (10 rows at most, the last maybe under "Scroll"): when no chest is all the rows, only `by_class` chests, or ones with more than `ROW_CAP` contents and at least 5 rows read, count in part. Such a read never settles in one go. One known confusion: unlisted battle item chests are stored as the irrelevant "Battle Item Selection Chest".
- **Numerals:** row digits follow the title rule. **Roman numerals are not read** (the body font draws bare strokes): a title ending in one matches its stem plus any short ending (`tiered` in `chest.rs`), so all tiers score alike. With exact titles no two chests with different contents list the same rows, and ignoring the numeral costs one group ("Adventurer's Path Chest II" to "IV").
- **The header's yellow phrase only breaks ties** between kinds. **No yellow phrase (8 px wide), no chest panel**: a few yellow pixels of an item's border must not pass, since a panel means no title read.
- **Votes** go to all chests fitting best; narrowed to those drawn like the slot level with the tooltip, else like any in its column.
- **Stored** (`Chest`) from the first fitting read, since the browser often gets one or two frames; later reads replace it. Several ids left are usual and harmless unless they hold different inner chests (`Manifest.md`).
- **Irrelevant chests are read like any other**; when every chest it can be is irrelevant the slot shows as such, and a mix is listed under "Not included".
- A tooltip fitting no chest is not stored (unknown art, no contents in the client, or a misread).
- **Which slot:** the hover's resolved slot, else the level one if not pushed up and not holding something else (a pushed-up one lines up with a row about 1 in 15). A new read replaces the chest last seen in that slot, else a compatible one in the column.
- **Level or pushed up:** a pushed-up tooltip's shortcut hints end at the screen bottom. The hints box is only visible over a bright background; over a dark one, alignment with a row decides alone.
- The title bar's top can be found a few px low when something covers it; the bottom is not, so the top is counted back from it.
- **Bars of gold** have no chest panel: a hover with no rows is the bars of its title (`bars_titled`, `match_bar_title`), narrowed by the slots and stored the same way. Where bars of one title differ in gold binding, the description is compared with each `descs`. **A bar read before its description** keeps all of them and its slot asks to be hovered again (`unread_bar`), since the manifest would not know its band.

`cargo run --release --bin chest_rows -- "<name> | <count>" ...` prints the chests some rows read as.

## Known limits

- **Reading needs the brightness estimate right to a few settings.** Everything reads at every setting but 5 (title bar and body are one level apart there). On a compressed recording at setting 0 no tooltip is found.
- **Colour limits go by hue where possible**, which survives normalising. The chest panel's black is 6 or less (0 on screen, the body 12 to 20).
- The title bar's end is found in *captured* colours: on normalised ones it fails below setting 50.
- Short hovers on compressed recordings sit at the edge of colour tests, and which side moves with the estimate. Video recordings need a colour tolerance.
- A wrong slot is possible while the hovered one was never recognised; taken back once it is, unless it has no template.
- Two stacks of one item in a column resolve only if level with one, or counts differ and read right, or only one lit.
- Decay and Phantom books (purple, "[13-15]", "[16-19]") have no template and are irrelevant slots.
- Chests sharing an icon (II and III of a pouch) each need a hover unless they open alike.
- Titles and row names are English only. The recogniser returns `?` for unknown characters. Chest row icons are not read.
- No vote from a frame with a chest row under the cursor. A count range ("x100-2,000") fits no chest.
- A chest seen for a frame or two can be stored without its amount, or listed twice; two stacks of one chest in a column with one amount are stored as one.
- Tooltips cost OCR lines, not scan time; a burst of chest rows makes a hover's first read late.

## Don't try

Measurements and more cases: `research/scanner/TOOLTIP EXPERIMENTS.md`.

- Don't tell a header from a tooltip by pixels around the bar: the margin test failed under a large cursor, the header test on a tooltip level with a header.
- Don't accept half the title's width for every row: the header piece beside a tooltip was taken for whole hovers.
- Don't scan extra frames while lines are held: it moved which frames slots are read on and one (0.951 against 0.95) was never recognised.
- Don't end a hover when its texts are in (an Armor Book was read at scan 11, its slot at 12), nor wait for the slot forever.
- Don't cut a title or chest row at one margin: "300,000" read "3300,000", "20,000 Gold Bars" read "0.000" on every read.
- Don't lower the 0.9 title similarity: "Destiny Destruction Stone Pouch" is 0.86 alike to "Destiny Destruction Stone".
- Don't demand identical numerals ("(1l-14]" never told), or read the number from one crop (65 read 665).
- Don't take any yellow-ending line as the stacked one, or the first without a pair: a chest of 28 with 40 owned was stored as 40.
- Don't pick the level slot without checking it lit (a tooltip within 2 px of row 7 belonged to row 10), take lit slots first (a 50 went over its own 107), or tie the only candidate unconditionally (10 went onto a stack of 25).
- Don't untie by a slot's alternative icons: it took away four rightly tied chests.
- Don't require rows to be exactly a chest's contents (tooltips stop at 10), or count any partial fit ("Bracelet Bonus Rework Ticket x3" came out as a raid chest).
- Don't compare roman numerals as read, filter by the header's kind, or match the chest rows' icons (812 of 817 agreed with the text, none rescued).
- Don't tell a bar's gold band by art, smallest id or description colours.
