# Overview

Honing Forecast is a Lost Ark honing (gear upgrade) calculator. Given the upgrades a character wants, the materials they own and market prices, it finds the juice / book / free-tap plan that minimises **average gold spent**, and shows the cost distribution per material.

The idea that drives most of the complexity: owned materials are subtracted from the cost *per outcome, before averaging*. Leftover bound materials are worth nothing (or a lower price), so gold cost is a piecewise-linear function of total consumption and `E[f(X)] != f(E[X])`. See `README.md` for the example.

Under way: the site's move to Part 2 of the game (`Game/Part 2 update.md`), and research into **combat power** as the goal instead of item level (`research/combat-power-gate/README.md`).

**How notes are kept, and how to treat notes on ongoing projects: `Working in this repo.md`.** Notes that must not be pushed are in `AI notes/ignored/`.

## Repo map

| Path | What it is |
| --- | --- |
| `crates/core` (`hf-core`) | All honing maths: domain model, average-gold evaluation, optimizer. `hf-cp` uses its coarse lattice |
| `crates/scanner` (`hf-scanner`) | Image processing of the inventory scanner |
| `crates/wasm` (`hf-wasm`) | Thin `wasm_bindgen` wrappers over core and scanner; the only crate the frontend loads |
| `crates/arena` (`hf-arena`) | Native test harness of the core: correctness, optimizer accuracy and speed, results in SQLite |
| `crates/combat_power` (`hf-cp`) | Research: combat power under Part 2. Unused by the site |
| `crates/hell`, `crates/simulation` | Paradise Hell; simulated buying players for the market model |
| `crates/market` | Private, not in this repo's git |
| `frontend/` | Vue 3 + Pinia + Tailwind app, alias `@` |
| `cloudflare/` | The Worker: prices, character lookups, analytics, cloud saves, market collector |
| `public/` | Static assets, changelogs, `public/WIP.md` (the author's roadmap), scanner config, OCR model |
| `scanner_setup/` | What builds, calibrates and tests the scanner: source icons, game-file extraction and history (`game_files/`), test stills, suite, browser scripts |
| `scripts/` | Changelog helper, pre-deploy check, analytics, market dataset, game-data generators (`game_files/`), arena scenario exports, lab runner, perf and guide screenshots |
| `tests/` | Playwright (`e2e/`), node suites, Vitest (`unit/`), real saves as fixtures |
| `research/` | By subject, heavy and raw data gitignored: `combat-power-gate/` (the focus), `combat-power-main/`, `theory/` (the problem's maths, Lean proofs), `experiments/` (Part 1 combat power, archived), `optimizer/` (arena scenarios, the lab), `forecasting/`, `income/`, `scanner/` |

Not source of truth: `dist/` (committed build output), `crates/wasm/pkg/`, `docs/` (out of date), `ignored/` (untracked raw data and retired scripts).

## Commands

- `pnpm dev` builds the wasm, then starts Vite. **Rust changes need `pnpm run wasm` again.**
- Checks: `Working in this repo.md`, "Checks". One-off browser scripts: `pnpm browse` (`Browser harness/Overview.md`). Latency: `pnpm perf`.
- `pnpm deploy` checks for a clean `main` whose `dist/` is not a staging build, then force-pushes it to `Production`, which the hosted site serves. It runs no tests. `pnpm no-test-build` builds wasm and site first ("No matching HTML proxy module": the shell's folder has a lowercase drive, `cd` to `C:/...`). The user deploys and commits.
- `pnpm cloudflare-deploy` deploys the Worker; `pnpm cloudflare-dev` runs it remotely, on the test database for cloud saves (`Services/Worker.md`). The test site's are `pnpm staging-build` and `pnpm cloudflare-deploy-test` (`Services/Cloud saves.md`, "Test site").
- `pnpm pull-analytics` downloads **and deletes** the analytics uploads; `pnpm analytics` does the same, then shows the plots (`Services/Analytics.md`).
- `pnpm market-dataset`, `pnpm forecast`: the forecasting dataset and its GUI (`Forecasting/`).
- `pnpm lab`: optimizer investigations (`Calculator core/Optimizer lab.md`).
- `pnpm check-game-files`: is there a new client; extracts and stores it (`Game/Game files.md`).
- `pnpm change-log` starts the next changelog file.
- **Updating dependencies** stays within the declared semver ranges. Both sides hold back new releases: Cargo by 10 days (`.cargo/config.toml`), pnpm by `minimumReleaseAge`.

## Cargo features

- `hf-core` has one feature, `trace`: it fills in `Probe`, the instrumentation struct. On in the arena, off in wasm.
- Browser-only code is picked by `target_arch = "wasm32"`; timing uses `web_time::Instant`.
- `my_dbg!` prints to the browser console in wasm and to stderr natively.
- The optimizer reports progress through a hook (`optimizer/progress.rs`) that `hf-wasm` sets.

## Glossary

- **Tap**: one honing attempt. It costs materials whether or not it succeeds.
- **Normal honing**: +N to +N+1, with a chance that rises after each failure (in Part 1).
- **Artisan / pity**: a meter that fills on failed taps; when full, the next tap is guaranteed.
- **Advanced honing**: a separate XP system in blocks of ten levels, with "grace" taps and its own consumables. Gone in Part 2.
- **Juice, books, scrolls**: optional consumables that raise a tap's chance. In code they share one id space ("juice ids").
- **Special honing / free tap**: an attempt paid with special leapstones; success skips the upgrade.
- **Bound / roster-bound / tradable**: the three ownership bands of a material. What a leftover unit of each is worth is the user's choice (nothing / taxed sell price / buy price) and must not fall across the bands. Main and Alt are presets of it.
- **Tier**: 0 is T4, 1 is Serca, each with its own materials and cost tables. Part 2 has its own.
- **CP**: combat power. **G**: a price of combat power, in gold per 1%.
- **Express / event**: temporary modifiers to costs and chances.

## Index

**`Game/`: how Lost Ark works, whatever uses it**

- `Game/Domain knowledge.md`: the user's rules on how players hone, costs, events, item levels, sources, income now.
- `Game/Part 2 update.md`: Part 2, live in Korea, due in the West on 2027-01-20: growth, honing in streaks, transfers, effect on the site, the steps for the day, gaps, sources.
- `Game/Game files.md`: reading the client's own data at any version, what its numbers mean (`enums.py`), and **what to re-run after a patch**. Start here for anything that needs game data.
- `Game/Client map.md`: what else the client holds, what of it is used, and how to tell whether content is live.
- `Game/Drop tables.md`: what raids, guardians, chaos content, Chaos Gate, Sevek Atun and the hourglass drop, with chances.
- `Game/Exchanges.md`: what raid tokens, Clear Medals and event coins buy, West and Korea; tokens at the change to Part 2.
- `Game/Generated data.md`: the scripts that turn client tables into the site's data: chests, decoys, bonus chests, shop, Paradise, icons.
- `Game/Honing data in the game files.md`: where honing costs and rates sit in the client, and the discounts not yet understood.
- `Game/Lost Ark client.md`: driving the game on this PC, its settings, how it draws.
- `Game/Paradise Hell.md`, `Game/Community.md`: the Hell simulation; the community's income sources and what the site takes from which. Their tables, and dated changes and amounts: `research/income/COMMUNITY TABLES.md`, `research/income/PATCH HISTORY.md`.

**`Calculator core/`: honing maths**

- `Calculator core/Domain model.md`: structs, index conventions, probability model.
- `Calculator core/Evaluation pipeline.md`: payload to result, method selection, invariants.
- `Calculator core/Optimizer.md`: what the annealer does, and may and may not change.
- `Calculator core/State space.md`: what a normal honing plan is, the exact best plan of one upgrade.
- `Calculator core/Arena.md`, `Calculator core/Optimizer lab.md`: the test harness; how investigations are run and judged.
- `Calculator core/Maxroll rule.md`, `Calculator core/Marginal value.md`: code with no UI. The first is a reference point in comparisons, the second is shelved.

**`Frontend/`: the app**

- `Frontend/State and persistence.md`: store, data scopes, localStorage, migrations, Part 2 on the site.
- `Frontend/Wasm contract.md`: payloads, workers, what must match Rust.
- `Frontend/UI components.md`: shared components and layout rules.
- `Frontend/Income.md`, `Frontend/Choices.md`: those two pages.
- `Frontend/Domain move.md`: pages.dev to honing-forecast.com, and the simple redirect still to come.
- `Frontend/Updates and changelogs.md`: reloading into a new build; changelog files.

**`Services/`: the Worker and outside data**

- `Services/Worker.md`: routes, limits, caching, testing, deploying.
- `Services/Market data.md`: the market database, its series format, the collector, the seeds.
- `Services/Market prices.md`: how the site picks and shows prices.
- `Services/Cloud saves.md`, `Services/Analytics.md`: saves of signed-in users; uploads and their analysis.
- `Services/Character import.md`, `Services/lostark.bible OAuth API.md`: import by scraping, API and Korea; the API's own documentation.

**`Screen scanner/`: the inventory scanner**

- `Screen scanner/Pipeline.md`: capture to recognised slots. `Screen scanner/Tooltips.md`, `Screen scanner/Currency.md`: what is read besides.
- `Screen scanner/Developing and testing.md`: test inputs, which check answers what, debugging a misread.
- `Screen scanner/Config and calibration.md`: template config, brightness. `Screen scanner/How the game draws.md`: measurements behind the readers.
- `Screen scanner/Slot grid.md`, `Screen scanner/Manifest.md`: the page; the scan as materials, merging, export, snapshots.
- `Screen scanner/Floating window.md`: the always-on-top window, the start of the combat power optimizer's UI.

**`Forecasting/`: prices, income, player behaviour**

- `Forecasting/Market.md`, `Forecasting/Market model.md`: price sources and dataset; the models and their GUI.
- `Forecasting/Simulation.md`: simulated buying players.
- `Forecasting/Relic books.md`: relic engraving book prices in Korea; its test data is locked.
- `Forecasting/HF analytics.md`, `Forecasting/Income variance.md`: what our uploads offer; whether constant income biases the forecast.

**`Browser harness/`: driving the site**

- `Browser harness/Overview.md`, then `Browser harness/Calculator.md`, `Browser harness/Screen scanner.md`, `Browser harness/Performance.md`.
