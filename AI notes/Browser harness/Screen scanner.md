# Driving the screen scanner

Page: `/chars/<region>/<char>/scanner` (sidebar link "Scannerbeta", match `/^Scanner/`). The capture card shows no preview.

## Feeding it frames

Screen share cannot be driven headless: set a file on the hidden input `Upload image or video` (needs "Show debug options", on by default in dev).

```js
export default async ({ page, hf }) => {
  await hf.open(page, "/chars/NA/Newchar/scanner");
  await page.getByLabel("Upload image or video").setInputFiles(file);
  await page.getByLabel("Frames scanned per second").waitFor();
  await page.locator(".grid canvas").nth(20).waitFor({ timeout: 30_000 });
};
```

- **Use debug captures (`.hfcap`), not videos**: a replay scans every recorded frame and repeats exactly; headless Chromium drops and doubles video frames. Stills work too.
- The file must be exactly the game's resolution. Test inputs: `Screen scanner/Developing and testing.md`.
- `Aspect` and `Brightness` are under "Troubleshooting" (hidden during a replay); a change needs `Apply`, and is then saved in localStorage, so it persists within an MCP session.
- The grid keeps its slots after `Stop`; a new capture wipes it.

## Names and waiting

- The first scan is slow (wasm, anchor search). Slots show `?` until their page has been looked at. Status is the border colour.
- Texts arrive after their frames: **wait for OCR to finish** (`window.__ocr_timings` stops growing) before reading the grid.
- Grid windows are groups `Roster storage`, `Character storage`, `Inventory`; a saved page not open in game is covered by group `<window> covered`. Injected scans do not turn tabs.
- Chest dashboard (hover or click a slot): inputs `Item`, `Amount`, `Tradability` (exact match), buttons `Save edit`, `Retry`, `Okay`. Currencies: group `Currencies`; inputs `Char bound`, `Roster bound`, `Tradable`, buttons `Save edit` / `Remove edit`.
- Manifest: group `Manifest materials` with `<label> Char bound` etc., groups `Selection chests` and `Obtain-all chests`, button `Export to calculator`; with slots missing, `Show the manifest without these`.
- Chest editing is on the calc page: `Edit chests`, then `New chest count` / `name` / `ownership`, `Option <n> material` / `amount`, `Add option`, `Add chest`.
- Income page: groups `Snapshots` (`.last()` is newest), `Snapshot dashboard`, `Income table`; button `Take snapshot`.
- While capturing, under "Troubleshooting": `Frames scanned per second` (`N fps scanned`) and `Lines waiting for OCR` (hidden in replays). Leaving the page pauses the loop and keeps the stream.
- Debug captures (`Screen scanner/Pipeline.md`): `Record debug capture`, `Stop recording`, `Download capture`; a finished replay says `Replay finished, re-run on this build.`
- To test the manifest without a capture, set `slots`, `chests`, `edits` (via `set_edit`) and `seen_pages` in `ScanStore.ts` from `page.evaluate`. **Import the module by the URL the app loaded** (from `performance.getEntriesByType("resource")`): a hot-reloaded file has `?t=`, and the bare path gives a second, unused instance.
- **A Vue warning on every slot kills the run** (Playwright keeps logged objects; the browser passed 4 GB). If the page hangs after capture starts, count console warnings first.

`tests/e2e/scanner.spec.ts` covers exports, covers, snapshots, character switch, chest editing and replays of local captures (skipped where absent). Its `CHECKED` captures must read every slot as hand-set in their end record; the spec's comments say what each is.

## Timings

`pnpm scanner-profile` replays captures and dumps `window.__scan_timings` (per scan, ms, with Rust stages; skip the first, startup), `__scan_renders` and `__ocr_timings` (`waited` 0 means no first reads: drop before a median). `__record_timings` while recording. Usage and the native comparison suite: `Screen scanner/Developing and testing.md`.

## Real screen share (headed only, game full screen)

- Chrome: `--auto-select-desktop-capture-source=Entire screen` with `viewport: null` (an emulated viewport scales the capture).
- Firefox: pref `media.navigator.permission.disabled: true`; flaky, check for the fps label and retry.
- **Covered, hidden or minimised windows cannot be tested through Playwright** (it disables throttling and emulates focus). Start the installed browser with its own profile: Chrome `--remote-debugging-port` over CDP (`Runtime.evaluate` with `userGesture: true`), Firefox `-no-remote -profile <dir> -remote-debugging-port` over WebDriver BiDi (`userActivation: true`).

## Measuring memory

- Sample the browser processes from outside (private bytes, available memory): the page's heap misses workers and frames.
- An attached client keeps logged objects alive, so start capture, then **disconnect**.
- Also measure the installed Firefox: one leak only reproduced there.
- Have an inventory on screen (results carry images only then) and something moving (a static screen makes no frames). Keep the window unobscured.
- Chrome warns when a video frame is collected unclosed: count that to test for leaks.
- Not measured since the scanner state stopped crossing the worker boundary every frame.
