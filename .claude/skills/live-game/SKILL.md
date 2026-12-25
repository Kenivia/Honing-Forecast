---
name: live-game
description: Drive the running Lost Ark client on this PC to look at a screen, take test stills or captures, or reproduce an inventory scanner misread. Use before the first lostark-market tool call or pnpm game-capture of a session, and before starting the game.
---

# The live game

1. **Ask first** unless the user has said the PC and game are free. Never press Buy, Bid or Confirm.
2. **Starting it:** `steam://rungameid/1599340`. Check first that the logged-in Steam account is the one wanted, and ask if it isn't clear. The game closes soon after entering the world when Windows runs out of commit memory: check that about 15 GB is free, and close your own dev servers and builds.
3. **Read** `AI notes/Game/Lost Ark client.md` for coordinates, menus and settings, then `AI notes/Screen scanner/Developing and testing.md`, "Reproducing a case in the live game", for the recipe.
4. Look with `screenshot`, act with `run`. All coordinates are 1080p client pixels; the cursor is never in a screenshot.
5. **A new case becomes a test:** keep the still or capture, with `expected.json` values checked by eye against tooltips.
6. **Leave the game as found:** Force 21:9 off, the HUD Size it had, inventory open.
