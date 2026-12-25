# Scanner pipeline

The scanner reads the player's material counts off a shared game screen, so they need not type them in. It is a beta page; `public/WIP.md` has the author's task list.

Code: `crates/scanner` (image processing), `crates/wasm` (wrappers), `frontend/Components/Character/InventoryScanner` (capture and page), plus scanner operations in the shared wasm worker. Testing: `Developing and testing.md`. What the game draws, measured: `How the game draws.md`. The page: `Slot grid.md`.

## Stages

1. **Capture** (TypeScript, main thread): a video track read as a stream of frames. It comes from the browser's screen share, or an uploaded image, video or debug capture drawn onto a canvas; all go through one frame reader.
2. **Frame transfer:** one frame per operation to the worker, which copies the pixels into wasm memory and calls Rust (`cropper_wrapper`). Nothing else goes in but the `full` flag, the OCR texts that came back and the hand edits.
3. **Worth a scan?** ("Skipping still frames").
4. **Locate the windows** by template-matching anchors, which gives roots, window origins and a brightness estimate ("Anchors and layouts").
5. **Detect the page:** the one lit tab of each window.
6. **Read slots**, on a fraction of the scans; numbers go off to be read ("Slots").
7. **Find the tooltip** and write what it says onto the hovered slot and the chest list (`Tooltips.md`).
8. **Read the currencies** (`Currency.md`).
9. **Result:** Rust returns a small result, not its state. The main thread first posts the next frame, then hands the result's lines to the OCR workers and the rest to the page.

Only the anchor search is expensive (FFT cross-correlation). Everything after is a cheap fixed-position comparison.

## Anchors and layouts

An anchor is fixed UI matched to get a *root*, which other things are placed from. `ANCHORS` in `anchor_to_slot/anchor_defs.rs` is the one place that describes them (variants as alternative templates, bounds, brightness curves, which inventory windows each locates).

- **A match always locates:** the root is the matched position minus the template's stored offset, never the bound's position, so a bound only has to be roughly right.
- **Templates are cut to whole screen pixels** (`whole_pixel_crop` in `interface/setup.rs`), and so is the search area. Slot icons are left alone: template and crop are stretched alike.
- **Slot grids and page tabs are defined per inventory**, from its window origin, so several anchors can locate one inventory.
- **Current anchors:** the highlighted Storage button (pet and NPC variants; locates nothing, its position wanders); per storage window its sort button and top-right icons; the lone inventory by the same two templates; the currency window at its default place, only while the storage layout is closed (no brightness, since it is see-through).
- **The storage layout is a special case** (`update_anchors`): the three windows always sit side by side at one of two placements (pet menu or NPC), so the layout counts as open while most of its seven anchors are found. While open, covered anchors are looked for on every scan, the lone inventory is not searched (its templates are in every storage window), and a window with both anchors covered keeps its origin.
- **The lone inventory** can be dragged anywhere inside the render area. Its default place is searched on every scan; the whole drag range is too slow for that, so `search_lone` rations it: both variants when the frame has changed enough or the anchor was just lost, otherwise one variant every so many scans. It never waits for a later frame, since a still screen sends none, and the second variant is looked for where the first one's root puts it, so a covered one is found again.
- **UI space** is 1440p coordinates in the 16:9 block the game lays its UI in, assumed centred in the capture. **Only a full-screen share of a full-screen game is supported.**

## Page tabs

- **A tab is lit when its active template passes and beats its inactive one by `PAGE_NUM_LEAD`**, dark the other way round, else it says nothing (a hovered tab lights a little, so the lead is what tells).
- **Slots are read only from the one lit tab.**
- **A tooltip is tied to the page last lit** (`last_pages`) until another tab lights up or its own looks dark for `DARK_SCANS` scans while uncovered: a tall tooltip covers its own window's tabs.
- Character storage's Gear Space tab has no template; while it is open nothing is read.

## Skipping still frames

- A thinned frame is compared with the last scanned one (`worth_scanning`); a tooltip or page turn passes, the cursor alone does not.
- The next `QUIET_SCANS` frames are scanned too, and so is any frame while something is unfinished (a hover waiting for texts, slots left by the budget, an unsettled currency).
- A change too small to count (a slot's number alone) waits for something bigger.

## OCR runs elsewhere

A scan never waits for OCR: a line takes tens of ms in the browser and cannot be interrupted. Text reading is in `crates/scanner/src/ocr` (`jobs.rs` job and queue, `text.rs` and `number.rs` strips, `recognize.rs` the engines, `shapes.rs` the font reader).

- **Jobs:** an `OCRLine` is the RGBA crop as captured, its frame's brightness estimate and its `Kind`. A line identical to one seen before (the estimate left out) gets the old id and is not read again. A job asked for again more urgently is sent again.
- **Out and back:** the main thread (`OcrRelay.ts`) hands jobs to OCR workers (more instances of the same worker, few, since each loads the model twice); texts come back with a later scan (`apply_ocr`). The reader makes the strip (`OCRLine::strip`, `TextParams`).
- **Digits only** for slot numbers and `Digits` lines: a second engine with its alphabet cut (ocrs fixes it per engine).
- **Order** (`pump`): lowest priority first, then a partly taken read, then the newest. A batch is one line, since a batch is what a new hover's first read may wait behind.
- Natively there is no second worker: `run_ocr_inline` reads the queue after each scan.

## Slots

- **A shortlist** (`SHORTLIST`) of icons by coarse cell colours, and only those compared in full.
- **Decoys** are templates of things we do not count that look like an icon of ours (`~<icon>@<rarity>`, `Game/Generated data.md`). An icon that scores under the closest decoy does not count. They are what makes the low slot limit safe.
- **Overlays** (`OVERLAYS` in `slots/constants.rs`): the item level and the clock. Each set an icon can have is scored with those parts left out, and the set that gains most over its `gain` is the one on the slot. The level applies only to icons with a levelled chest (`has_level`). Highlight and decoys are judged with the same parts left out. A new overlay is one more entry.
- **A slot is several icons:** every icon that passes within `ALTERNATIVE` of the best is kept, since chest trims and rarities score within a hundredth. A chest read off a tooltip counts when drawn with any of them.
- **The slot step runs on one scan in `SLOT_UPDATE_FREQ` under a time budget** (`SLOT_BUDGET`), so making it cheaper reads slots sooner, not faster.
- **Unchanged slots are skipped** (raw hash, then comparison). A slot back from lit is read again when it scores clearly better (`BETTER_LOOK`). Slots that match nothing are remembered too, with a stricter test.
- **A slot that matches nothing keeps its last icon** (something covers it), **unless a decoy beat every icon it passed as** (`look_alike`): the earlier look was lit by the hover glow.
- **The amount is a vote over the last few reads** (`vote_amount`), newest winning a tie, forgotten when the icon changes. A really changed number needs as many new reads.
- **Numbers are read by shape first** (`ocr/shapes.rs`): each candidate is drawn in the game's font with its shadow over the expected background and scored, then again with the hover highlight fitted. Under `MIN_MARGIN` it goes to the recogniser. The font is `public/fonts/<Language>.ttf` or a user's file (`check_font`); only English is checked against captures.
- **For the recogniser, a number is separated from the icon** (`ocr/number.rs`: compositing model, shadow test, colour test, stroke joining; "Don't try" says why each stays). The number crop is used as captured, never brightness-normalised.

## State between frames

- **All state stays in Rust** (`ScannerState`, a thread-local of the wasm worker) and is never serialised; it is built by the reserve operation from a `ReserveInput` (settings, buffer size, config, priors).
- **So the scanner worker is never restarted between frames.** A new capture, settings change or wipe terminates it.
- The config's pixels are msgpack bin and reach Rust as bytes (`serde_bytes`). Keep them bytes.
- **A `ScanResult`** (`interface/scan_result.rs`) has slot texts and statuses, hover, pages, currencies and new OCR jobs every time; slot images and chests only when changed. The loop's first scan asks for `full`, and a reply whose `full` does not match is ignored.

## Who owns the stream

- The capture stream and frame reader are one "frame source" on the main thread (`create_frame_source` in `FramePassing.ts`), held beside the worker bundle and shared by all characters, so leaving the page only pauses the loop and keeps the share permission.
- **Never `console.log` scanner results per frame:** they carry images, and Firefox keeps logged objects alive with DevTools closed (several GB a minute).
- **The scan belongs to the active character** (`ScanSwitch.ts`). Switching wipes it but keeps the stream; with anything unexported (`scan_unexported`) a dialog offers to move, wipe or cancel.
- A worker reply goes to whichever callback registered last, so the loop ignores replies it has handled or of a stopped loop.

## Where the time goes

Every scan is timed (`dev_utils/timing.rs`, `timed`), one record per scan in `window.__scan_timings` (`Browser harness/Screen scanner.md`). At a wide capture the frame copy and the result's way back are as large as the scan. OCR's long waits are bursts, not too few workers.

## Debug captures

A user records a session, corrects the grid and sends the file in; any later build re-runs it. Code: `dev_utils/capture.rs`, `Capture.ts`, buttons in `Stream.vue` behind "Show debug options". Tools: `Developing and testing.md`.

- **The file** (`.hfcap`, `HFCAP005`) is records of tag byte, u32 length, payload: `S` start (size, forced 21:9 and brightness as given, commit, priors), `I` per frame (XOR with the previous, LZ4), `E` end (JSON). Older versions are not read.
- **Only the end record's hand edits are right answers;** the rest is what the page showed, wrong readings included.
- The recorder worker gets each frame from the scanner worker (the cropper op's `forward` flag), with capped backlog and size. A capture starts from an empty state, so anything that restarts the scanner throws the recording away.
- **A re-run repeats exactly:** no budget, and each frame is scanned only once the last one's texts are back. A `.hfcap` uploaded on the page replays and ends with `Replay finished, re-run on this build.` and the end record on `window.__capture_reference`.

## Conventions

- **Constants are 1440p pixels** from window origins, scaled by the UI height, kept as floats.
- **The capture size is the game resolution**, taken from the frames; a frame of another size restarts the scanner.
- **UI height** is the smaller of the capture height and width x 9/16 (27/64 for the game's 21:9). The game draws over the whole width (`render_width`).
- **Forced 21:9 and brightness are each detected or given** (`Detected<T>`; set under "Troubleshooting" on the capture card). 21:9 is detected from letterbox bars on the first lit frame only (a capture wider than 2.1 is 21:9).
- **`Rect` knows its space** (`Space::Ui` or `Space::Screen`), asserted by `scaled` and `crop_buffer`; `pixel_size()` is the only rounding.
- **Fixed-position comparison** is mean absolute RGB difference over the template without its outermost pixels, unshifted; `confidence` asserts equal sizes and spaces. Slots use the lower `SLOT_CONFIDENCE` (safe thanks to decoys) and take the best icon, never the first; alternatives keep the default limit.
- **Brightness is normalised** once, by whoever made the crop. Left as captured on purpose: a slot's number crop and display image, an anchor's search area and brightness patch.
- **The brightness estimate only gets better:** each anchor variant gives one through its curve; the estimate is the average over the most anchors ever found together and passing a re-check, retaken as a window fades in. When none passes, the next anchor sets it. Only the buttons tell brightness.
- Pixels are RGBA across the boundary; the capture stays at native resolution, which the digits need.

## Not done

- Not made for Part 2 of the game (the router offers only the calculator at tier 2).
- Number reading has only been judged at 1080p and 1440p and degrades below; placement is checked from 720p to 2160p.
- A number read under the cursor, highlight or a fading tooltip can be wrong; the vote and the tooltip's amount cover it.
- A crop outside the frame (an inventory partly off the capture) panics.
- A session that finds only one brightness-telling anchor keeps its error. A brightness or 21:9 change in game is not picked up until a restart.
- "Roster page 1 inactive" and "page 2 active" are character-storage tab pixels, which look the same.
- With no inventory open over a moving world the roam search runs on most scans. The lone inventory's default place and range are measured at 1440p only.

## Don't try

The measurements behind these and many more: `research/scanner/PIPELINE EXPERIMENTS.md` (read it before optimising anything here).

**Anchors and pages**
- Don't correct positions afterwards instead of cutting templates to whole pixels: per-window offset spread fell from 0.110 to 0.049 px with whole-pixel cuts.
- Don't use text or a greyed-out button as an anchor variant: text is redrawn at each resolution and only just passed at 1080p.
- Don't make the Storage button the parent of the window anchors or place windows from it: covering it dropped the layout, and it wanders 1.7 UI units, ten times any other.
- Don't search the lone inventory over the whole frame on every scan: 180 ms a variant at 1080p, 590 ms at 3440x1440.
- Don't take the only tab that matched neither state as active: a hover label hid tab 2, and 13 page-2 slots were written onto page 1.
- Don't judge a tab by its active score alone: a hovered inactive tab also scores 0.82.
- Don't snap to whole pixels or add per-height offsets: matched positions' fractional parts are flat from 720p to 2160p.

**Slots and numbers**
- Don't compare every icon in full: 13 ms a slot against 0.7, and slots of a briefly shown page go unread.
- Don't drop the decoys: without them the highest look-alike (0.966) beats the lowest true match (0.946).
- Don't set the slot limit (0.935) to 0.95 or 0.9: 0.95 missed tooltip-hovered slots (4 against 19), 0.9 identified unknown icons.
- Don't use a fixed "passes without the rows" rule for overlays: a plain chest at 0.949 whole and 0.952 without was marked levelled.
- Don't count irrelevant chests' levels below the lowest counted level (1415), or leave theirs out above it: either way a look-alike takes the slot.
- Don't take only the best icon as the slot's: one slot scored 0.967, 0.963, 0.957 against three chests.
- Don't read a number without a vote: only 20 of 28 slots ended right.
- Don't drop the shadow test (690 of 1,392 reads wrong), the colour test (a "100" read "00") or stroke joining (a "64" read "54" on every read).
- Don't sharpen or binarise strips, and don't invert numbers: every variant read more wrong than a plain CatmullRom resize.
- Don't enlarge the number crop before clean-up: 2x gave 95 wrong of 2,638 against 31.
- Don't change the shape reader to colour, finer positions, capped differences or learned glyphs, or skip its lit second pass: capped differences gave 105 to 272 wrong against 18.

**Matching and brightness**
- Don't search one-pixel shifts or use structural similarity: shifts fit noise at 3x the cost, SSIM scored colour variants alike.
- Don't keep a brightness estimate taken during a fade, and don't average the icon groups into it (9 settings apart between 1080p and 1440p).
- Don't normalise a number's soft edge pixels like icon pixels: they move 12 to 25% as much.

**OCR and speed**
- Don't dedupe lines by near-similarity or include the brightness estimate in the repeat test: rows a digit apart are over 0.99 alike (lost a chest).
- Don't size OCR workers at half the threads: a live share queued 400 lines.
- Don't batch lines: a hover's first read waits 250 ms at batches of 4 against 109 at 1.
- Don't read titles for chest-panel tooltips or all lines at once: it cost 816k px against 477k.
- Don't serialise the state across the boundary each scan (620 ms a scan) or run OCR inside the scan (175 ms of it).
- Don't compare browser timings made an hour apart: the same build gave 13.1 and 16.4 ms.

**Capture and size**
- Don't size the buffer from the track's `getSettings()`: Chrome said 3440x1920 on a 1440 screen and nothing was found.
- Don't ask for the game resolution or round the height to guess it: 768p and 900p stills scanned at 720 and 1080 found nothing.
- Don't take 21:9 as 64:27: 13 px off at the right edge of 3440.
- Don't take the recorder's frame from the browser a second time (copy 6 to 18 ms), or keep the slot budget or recorded pace on a replay (results vary with load).
