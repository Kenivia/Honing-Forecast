# Performance benchmark

`pnpm perf` (`scripts/perf/bench.mjs`): latency of interactions and of route and character switches. Not page load or optimizer speed.

- Measures a production build (`.tmp/perf-dist`, never `dist/` or the dev server) in Chromium at 4x CPU throttle, stubbed prices, on a fresh profile and a real save (`tests/V10 config 2`). Rust changes need `pnpm run wasm`.
- **Judge a change with `--ab <ref>`**: it builds the ref beside the working tree and alternates them (both use the current wasm). `--compare <json>` across separate runs drifts 5-14%.
- Columns: **paint** = event to the first painted frame where the action's DOM condition holds; **block** = long-frame blocking in the second after. `faster` / `SLOWER` only when interquartile ranges do not overlap.
- Floor: an `--ab same` run flagged 1 of 46, all within −6% to +12%. A full `--ab` takes about 22 minutes (`--only real` halves it). Run nothing heavy alongside.
- Results: `ignored/perf/`. Diagnosis: `--profile` (self time by file and function; throttling inflates, read as shares), `--loaf <action prefix>` (long frames split into script, style, layout), `--trace` (load in DevTools). Other flags are at the top of the script.
