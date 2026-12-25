# Working in this repo

How notes are kept, environment traps, and the checks that catch things. Read this before a large edit.

## Notes and memory

`CLAUDE.md` has the rules; this is how they work out here.

- **Where things go:**

| What | Where |
| --- | --- |
| The site, calculator, scanner, services, game knowledge | `AI notes/`, by subject (`Overview.md`, "Index") |
| A research topic | `research/<topic>/README.md`, its next steps in a plan file beside it if long |
| What must not be pushed (`CLAUDE.md` lists it) | `AI notes/ignored/`; its `Index.md` says what is where, `crates/market/notes/` included (own local git repo) |
| A procedure for a tool or system, needed now and then | a skill: `.claude/skills/` (tracked), `~/.claude/skills/` if private or useful in other projects |
| How the agent should behave in every session | memory, and only that |

- **Write the current state,** short, for someone about to change the thing. No changelog, no session story. Say how to redo or check something rather than when it was done.
- **What failed goes in "Don't try"** at the end of the note it protects: "Don't X: why", with the one number that shows it. Not in a separate file: those were almost never opened. Long evidence goes to `research/`, with a link.
- **Before ending a turn,** update every note and memory your work made wrong, without asking.
- `docs/` is out of date: never a source.

### Ongoing projects

Findings of a project still under way go stale quickly, and several sessions may work on it at once. Now: **combat power**, mainly `research/combat-power-gate/`.

- **Its README starts with a Status block:** ongoing or archived, the date it was last checked, what can be relied on, what has to be checked again. Update it with your work.
- **Treat its notes as claims.** Before building on one, check it against the code, data or a small run. Say in the note how it was checked; mark what wasn't `(unverified)`.
- **When something turns out wrong, correct it everywhere** (search the topic's folder), and say plainly in your report that an earlier claim was wrong. Mark results made by replaced code as out of date, or remove them.
- **Re-read a note right before writing it,** edit only the lines you mean to, and don't undo what you don't recognise: another session may have written it.
- When the project settles, cut the README down to what holds.

## Line endings: LF everywhere

`.gitattributes` has `* text=auto eol=lf`, `core.autocrlf` is `false` here, VS Code writes `\n`. If a file has CRLF, convert it; never write CRLF back. CRLF makes multi-line replacements silently miss.

- Python text-mode writes emit `\r\n`: pass `newline="\n"` to `open()` or `Path.write_text`. Printed output ends in `\r\n` too: `tr -d '\r'` before feeding it to bash.
- PowerShell `Set-Content`, `Out-File` and `Add-Content` write `\r\n`.
- Check with `git ls-files --eol | grep -E 'w/(crlf|mixed)'`, in `crates/market` too.

## Searching

- **`git grep` searches every tracked file in about a second.** `grep -r` or `find` from the root does not finish: `research/optimizer/lab` alone is 23 GB, and the game files are large. Name folders for what isn't tracked (`crates/market`, `ignored/<folder>`).

## Scratch space

`.tmp/` is gitignored, for throwaway scripts that must sit in the repo (for example `pnpm browse` scripts that import a package). Clear it with `pnpm run remove-tmp`. The test runner builds into `.tmp/tests/`. Make no other scratch folder in the root: it would not be ignored.

## Rust

- **After editing Rust, format every file,** as rust-analyzer does on save (plain defaults, edition 2024): `git ls-files -z '*.rs' | xargs -0 rustfmt --edition 2024`, and `crates/market`'s own files the same way with `git -C`. `cargo fmt` misses what is outside the workspace.
- `.cargo/config.toml` sets `HF_ROOT` to the repo root, absolute, with a trailing separator. Write paths as `concat!(env!("HF_ROOT"), "/scanner_setup/...")` for `include_str!`, or through the arena's and scanner's `ROOT`, never with chains of `../`. A copy built outside the repo needs `.cargo/config.toml` with it.
- rust-analyzer has its own `target/rust-analyzer` and checks only the saved file's package, so errors in dependent crates show only once you build. Cargo never removes stale builds: `cargo clean` when `target/` grows past about 30 GB.
- Windows locks a running exe. Build beside it with `CARGO_TARGET_DIR=<scratch>`.

## Dev server

- `pnpm dev` (port 5173) is usually the user's: leave it running. Start your own with `pnpm exec vite --port 5180 --strictPort` as a background task, and point tools at it with `BASE_URL=http://localhost:5180`.
- Vite does not watch `crates/`. After `pnpm run wasm` adds or renames an export, a running server still serves the old module: start a fresh one on another port.

## Checks

| Command | What it covers |
| --- | --- |
| `pnpm check` | `vue-tsc --noEmit`: the `.ts` layer and `.vue` template expressions |
| `pnpm test` | Every suite below in turn |
| `pnpm test:rust` | Rust unit tests of the core and scanner, the arena's short checks |
| `pnpm test:node` | Node suites in `tests/` |
| `pnpm test:unit` | Vitest unit and component tests in `tests/unit/` |
| `pnpm test:e2e` | Playwright, both browsers, 4 workers (more run out of memory); about 12 minutes, so run it in the background |
| `pnpm arena`, `pnpm arena stress` | The core's test harness; the evaluator against an exact convolution (`Calculator core/Arena.md`) |
| `pnpm scanner-check`, `pnpm scanner-suite` | The scanner against known answers; two runs compared (`Screen scanner/Developing and testing.md`) |

- TypeScript stays on 5.x: `vue-tsc` needs the `./lib/tsc` entry that 6 removed.
- Recheck a flaky e2e test alone with `--repeat-each=N`. The suite reuses whatever server is on 5173, with its `VITE_WORKER_URL`.

### What the type checker cannot see

`strict` and `noImplicitAny` are off, so **`obj[expr]` on a type with no index signature is allowed and yields `any`**: `some_input_column[tier]` and `record_keyed_by_label[0]` type-check and are `undefined` at runtime. A payload field that is `undefined` shows up as a Rust panic (`invalid type: unit value, expected i64`). When changing an indexing convention, grep for the old shape and load the page. Extra props passed to a component are not rejected either.

## tests/

- **Node suites:** `tests/run.mjs` bundles each `tests/*.test.ts` with esbuild and runs it with `tests/shim.mjs`. `node tests/run.mjs <substring>` runs one. The migration suites run real saves of each version (`tests/V7 config` and so on) through the chain and skip themselves if the file is absent. They fail if `to_saved(from_saved(migrated))` differs from the migrated save; the V7 one can't, as its chain leans on load fallbacks.
- **Vitest:** `tests/unit/<module>/`, jsdom, can mount `.vue` files (`tests/unit/mount.ts`). `npx vitest run tests/unit/<folder>` runs one folder. `it.fails` pins a suspected bug: it passes while the bug is there.

Two properties the node suites protect, both once real bugs:

- **Values land on the right label, not the right index.** Pre-V8 saves carry a `keys` array out of order with `data`, so the migration reads by position and ignores the keys.
- **Load, save, load again.** A save its own version can't read back shows only on the second load.

## Build output

`dist/` is committed and is what the hosted site serves. Wait for the build process to exit before committing it: Vite prints "built" about 30 s before the scanner's `.br` files are written. A local `vite build` rewrites it: restore it afterwards with `git checkout -- dist/` and delete the untracked assets.
