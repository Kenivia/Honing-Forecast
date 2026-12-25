# Floating window

An always-on-top window over the game, so the user need not look back at the site. Today it shows how the inventory scan is going. **It is the proof of concept of the combat power optimizer's UI:** once the research (`research/combat-power-gate/README.md`) gives a policy maker fit for use, this window shows its next step. Set aside until then; the user chose it over a downloadable click-through overlay.

Code: `FloatingWindow.vue`, opened from the capture card (`Stream.vue`). It is a Document Picture-in-Picture window: the site's stylesheets are cloned into it and the content is teleported from the page, so it reads the same stores. It closes with the scanner page.

## Where this is going

- **The optimizer needs a report after every step** (each gem turn, each tap), so the plan is: the user shares the game, the scanner sees the state change, and the new suggestion shows here. Reading instructions on the site between steps is too tedious.
- **The inventory scanner will be replaced** by one scanner that finds everything the optimizer needs, so don't build more on the inventory-only parts. Capture, the scan loop, OCR and this window carry over.
- Not started: reading the gem cutting and honing screens, computing suggestions on the site, voice cues ("reroll") as an addition.

## What a browser allows

- The window is **opaque, takes clicks, has a title bar, and opens only from a click**, one per tab. No transparency, no click-through, and nothing can be drawn at a place in the game, such as a box around a button. It opens at the bottom right, over the game's own buttons there, so the user has to move it.
- Chrome and Edge from 116, Firefox from 151, not Safari. The button is hidden without it.

## Measured (2026-12-22)

A prototype redrawn on every scan, live game at 1080p in the storage view with the cursor hovering items, one screen, Chrome 159 and Firefox 162, 8 to 11 s a run. The capture asks for 30 fps, so about 29 scans/s is full speed.

| Browser | Without the window, scans/s | With it |
| --- | --- | --- |
| Chrome behind the game | 29.3, 29.4 | 29.3, 29.4 |
| Chrome on another tab / minimised | 29.4 / 29.5 | 29.2 / 29.3 |
| Firefox behind the game | 28.8 | 26.6, 28.1 |
| Firefox minimised | **0.4** | 29.0, 29.4 |

- **Firefox all but stops scanning when minimised, and the open window prevents it.** Its frame reader runs on video frame callbacks (`createCanvasFrameReadable`); Chrome reads the track directly. This holds for the scanner without the window too.
- In Chrome, timers of a hidden page drop to 1 per second, but not while the window is open. The scan loop does not use timers.
- In Chrome, the window was ready to draw 2 to 8 ms (median) after a result, and the game kept 57 to 59 fps with or without it (59 to 60 with no scan).
- **A share of the whole screen has the window in it**, and Chrome's "is sharing your screen" bar, both of which can cover a tooltip. **A share of the game window has neither**, at the same speed (checked in Chrome only). The scanner page's guide asks for the window.
- Not measured: whether the window changes what is read, other resolutions, the cost of computing a real suggestion.

## If a native overlay is ever needed

Not planned: the window is good enough so far. Only a native program can draw click-through over the game, capture without the picker, or take hotkeys while the game has focus.

- **Preferred: a thin shell (e.g. Tauri) that loads the site** in its own window plus a transparent overlay window the site sends "draw this here" to. The computation stays in the site's wasm and site deploys reach it at once, so the program rarely needs updating. Keep what the site may ask of it to that minimum. Its browser storage is its own, so saves come through cloud saves.
- A companion program beside an open tab can talk over localhost, but Chrome asks the user's permission for that, WebSockets included. Going through our server needs pairing and adds delay.
- A fully native app means a second UI and release path, for nothing the shell lacks.
- Costs either way: Windows warns about unsigned programs, and signing is paid. The overlay needs the game in borderless mode.
- **It must never send input to the game.** Automation gets accounts suspended; no official word on overlays was found.
