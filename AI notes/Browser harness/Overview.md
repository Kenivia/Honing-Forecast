# Browser harness

How an agent drives the site in a real browser: Playwright, Chromium and Firefox (a patched build, not stock). Per section: `Calculator.md`, `Screen scanner.md`, `Performance.md`.

## Setup

1. `pnpm install`
2. `pnpm exec playwright install chromium firefox && pnpm exec playwright-mcp install-browser firefox` (again after upgrading either: they pin different Firefox builds).
3. `pnpm dev` (port 5173; builds wasm first). Rust changes need `pnpm run wasm`.

## Three ways

| Way | Use it for | How |
| --- | --- | --- |
| Playwright MCP | one-off debugging | `pw-chrome` / `pw-firefox` tools (`.mcp.json`) |
| `pnpm browse <script.mjs> [--firefox] [--headed] [--stub]` | without MCP (subagents), loops, timing. `BASE_URL` for another port | `scanner_setup/browser/browse.mjs` |
| `pnpm test:e2e` | repeatable checks in both browsers | `--project=firefox`, `-g "name"` |

- MCP keeps one headed browser state for the session. Calculator snapshots are large: prefer `browser_find` / `browser_evaluate`.
- A browse script goes in the scratchpad and exports `default async ({ page, hf }) => {...}` (`hf` is `tests/e2e/helpers.ts`). It gets a fresh profile and prints page and console errors.
- e2e starts or reuses `pnpm dev`. Failure traces in `tests/test-results/` (`pnpm exec playwright show-trace`). **Two runs at once wipe each other's traces**: give each `--output=<dir>`.

## Traps

- **Never wait for network idle**: it does not resolve here.
- Saving is debounced: wait about a second before reloading.
- **Gold is not reproducible** (randomised optimizer), even with stubbed prices.
- Live prices hit the deployed Worker on every fresh load: stub anything run repeatedly.
- Screen capture does not work headless: upload a file (`Screen scanner.md`).
- Find elements by accessible name; if one is missing, add an `aria-label` rather than selecting by position or class.
- Helpers import with the `.ts` extension and use only erasable TypeScript (`pnpm browse` loads them through Node).

## Guide screenshots

`pnpm guide-shots [names...]` (`scripts/guide_shots/shoot.mjs`, names are the keys of `SHOTS`) re-takes `public/Guide/` against the running dev server. The `scanner` shot replays a local capture and is skipped without it. The optimizer is randomised, so identical pieces may swap order: the Guide text does not name them.
