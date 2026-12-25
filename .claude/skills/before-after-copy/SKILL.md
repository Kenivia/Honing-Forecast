---
name: before-after-copy
description: Build a copy of the committed tree (HEAD) beside the working tree to compare a change before and after - scanner suite, tooltip_test, timings, arena, or a dev server of the old code. Use when a comparison needs the old build and the working tree has already changed.
---

# A copy of HEAD beside the working tree

Put copies in the session's scratchpad. Never restore files in the working tree for a comparison: it holds the user's uncommitted work.

**Whole tree** (for `pnpm scanner-suite`): `git archive HEAD | tar -x -C <copy>`, and build there, since the scanner bins load `public/` from the tree they were built in. Point the copy's `ignored/scanner_tests` at the real one with `New-Item -ItemType Junction` in PowerShell (`mklink` from Git Bash mangles its switches). Then copy `<copy>/target/scanner-suite/before` into the real `target/scanner-suite/` and `cmp`.

**Scanner only** (for `tooltip_test`): `git archive HEAD .cargo/config.toml crates/scanner public/ScannerConfig.msgpack public/text-recognition.rten scanner_setup/templates/items.json scanner_setup/templates/chests.json Cargo.lock | tar -x -C <copy>`. Without the root `Cargo.toml` (cargo would want every workspace member), with `.cargo/config.toml` (it sets `HF_ROOT`). Build in `<copy>/crates/scanner`, run from the real repo root so still paths resolve.

**Frontend:** with `node_modules` as a junction to the real one, never run `pnpm` in the copy: its dependency check may reinstall and empty the real folder through the junction. Use `node node_modules/vite/bin/vite.js --port N` and `npx vitest`.

**Arena:** use a snapshot instead (`AI notes/Calculator core/Arena.md`).

**Clean up:** remove junctions first, with `(Get-Item <junction>).Delete()`, so that deleting the copy can't reach the real folders.
