# The Lost Ark client

What screen-reading work (`Screen scanner/`) and game-file work depend on: how to drive the game, how it draws what we read, its life cycle, and what to redo when it changes. How the scanner is developed and tested: `Screen scanner/Developing and testing.md`. Private notes: `AI notes/ignored/`.

## Rules

- **Never press Buy, Bid or Confirm** in the Market, the Auction House or the shop.
- **Ask before using the game** when the PC may be in use, and **leave it as found**: Force 21:9 off and the inventory open. Read the current HUD Size before changing it, and set it back afterwards.

## Driving it

The `lostark-market` MCP server (in this PC's local Claude config) drives the game on this PC: `screenshot` (a crop, shrunk, for looking) and `run`, a command script (`click`, `rclick`, `dclick`, `move`, `drag`, `scroll`, `key`, `type`, `wait`, `shot`, `ocr`, `num`, `ref`, `looks`; `;` separates commands). `pnpm game-capture` records stills and debug captures.

- **Coordinates are 1080p client pixels** with the game full screen at 1920x1080. The inventory scanner itself reads any resolution.
- **Input** is plain `SendInput`, not elevated: moves land on the exact pixel, text is typed as unicode. Hold keys and buttons 150-225 ms: at the 10 FPS limit the game misses a press shorter than a frame.
- **Screenshots** are GDI captures of the game's monitor. **The cursor is not in them**, though a browser screen share has it, so stills and recordings never show what a cursor covers.
- A Claude Code session holds the MCP server's exe: a build that relinks it needs the sessions closed or the server disabled (`/mcp`). Never build a bin while it runs (Windows locks the exe; use `CARGO_TARGET_DIR=<scratch>`).

## Getting around

- **Esc** closes open windows first, then opens the Game Menu. With a popup up (the Event Notice at server select) Esc opens "Exit Game" instead.
- **Settings** is at (1022, 742) in the Game Menu. Under Video: Resolution, Screen, and **Force 21:9 Aspect Ratio** (checkbox 1176, 452, scrolled to the top). Under Gameplay > Display Settings (578, 491): **HUD Size** radios 80/90/100/105/110% at x 968, 1053, 1139, 1224, 1309, y 541. Apply (1088, 812), OK (1193, 812), Cancel (1298, 812).
- **Video settings are in `<install>\EFGame\Config\UserOption.xml`** (`VideoOption` tags), shared by every account on the install. The numbers run backwards: quality 3 is Low, 0 Very High; `AntialiasingUsed` and `AmbientOcclusionUsed_2` 2 are Inactive. Set them through the Video menu (also reachable from server select, Settings bottom right) rather than editing; the FPS limits (`FpsLimit*Use`, `*_fixed`, minimum 10) do take a file edit.
- **Every Apply or OK asks about unbound hotkeys** on these accounts; its OK at (919, 613) saves as is. A settings tooltip can cover the next control, so move the cursor off first.
- **At forced 21:9** the picture is 1920x810 at y 135 to 945; a 16:9 UI point moves to (240 + 0.75 x, 135 + 0.75 y). Windows docked right stay at the picture's right edge, not the 16:9 block's.
- **Alt+Y** toggles the Market (a fresh one each time). **F9** opens the Lost Ark Shop by default; it is a per-character keybind.

## How it draws

Facts about the client, not one reader.

- **The UI is laid out in a 16:9 block centred in the picture and scaled continuously** with its height. Nothing snaps to whole pixels, so an offset that depends on resolution is ours. The HUD and windows kept "inside the render area" (currency window, lone inventory) hug what is rendered, wider than the block at 21:9 or ultrawide.
- **HUD Size** scales the HUD (the currency bar at the top) from the render area's corner, and nothing else.
- **The brightness setting is a display gamma** applied before blending (`Screen scanner/How the game draws.md`, "Brightness"). The inventory scanner estimates and normalises it.
- **Windows and tooltips are translucent.** What shows through changes their pixels, so matches mask the background (alpha in a reference crop, ink pixels only) or happen over a steady one.
- **Numbers are drawn in ExuberanceF**, from `font.lpk` (`Binaries/Fonts/<Language>/FontMap.xml`), with monospaced digits. `public/fonts/English.ttf` is cut from it. Readers draw it themselves rather than learn shapes from captures (`Screen scanner/How the game draws.md`).
- **The serif gold UI font** (titles, headers) reads badly with any recogniser; check it by reference crops.
- **Players can swap the game's font files**, so the font is not the client's language.

## Life cycle

- **Launching**: through Steam (`steam://rungameid/1599340`), Steam logged in by hand. The process and a 1152x720 splash come first; the window can stay hidden for minutes (about 4 on a new account's first launch, which also shows a "Game Entry Narration Assistance" screen before server select).
- **The attendance window** ("Login Events") opens on the first log-in after 06:00 server time; Esc closes it.
- **The Market's 5-day averages** roll over at 00:00 UTC, not at the 10:00 UTC reset (checked from a PC on UTC; local midnight not ruled out).
- **The PC must stay awake with the screen on** to drive the game: a display that turns off wakes only to the Windows sign-in page. Sleep is not an option either (Modern Standby).

## When the game changes

A patch can change the tables and art, how a screen looks, and what it says. Check each:

1. **Tables and art** (every patch): `pnpm run check-game-files` updates the scanner's files and stores the client in the history; `history.py diff` against the last one (`Game/Game files.md`, "The history"). Then re-run every generator in the order in `Game/Game files.md` ("After a patch"); `git diff` on the generated files is the change list.
2. **Fonts**: `fonts.py`, then `scanner-check` (slots).
3. **A screen that looks different** (the inventory scanner finds no window or tab): `anchors.py add/locate` for its anchors and tabs (`Screen scanner/Config and calibration.md`).
4. **Tooltip and text changes**: `Screen scanner/Tooltips.md`, then a capture of the new tooltip as a test (`Screen scanner/Developing and testing.md`).
5. **Then prove it**: `pnpm scanner-check`, a suite `cmp` against the last reference run, and the e2e `CHECKED` captures.
