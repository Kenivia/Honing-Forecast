# Cloud saves

Sync of the whole save for users signed in with lostark.bible. Client `frontend/Utils/CloudSync.ts`, Worker `cloudflare/users.js` (schema `users_schema.sql`, D1 `hf-users`, binding `USERS`). The Worker only stores; which save to load is the client's call.

**State (checked 2026-12-25):** on `main`. The Worker's `/user/` routes are deployed. The frontend is not released: the `Production` branch is from before it. To be released together with the Part 2 preview.

## The user's decisions

- lostark.bible sign-in only. Same Worker as everything else.
- The whole save, snapshots included; a conflict is a choice between whole saves.
- The Save files tab lists only "Saves overwritten by conflict" (empty: "No conflicts have occurred."). No device list, no status in the header.
- Delete confirmations say it is irreversible. Loading an overwritten save keeps the current one, and its tooltip says so.
- Sync only on `honing-forecast.com`, never pages.dev (even with `?stay`).
- A newer deploy is reloaded into, with a banner (`Frontend/Updates and changelogs.md`).
- Live tests run through `pnpm cloudflare-dev` with a real token, not one-off checks.

## Invariants

- **`cloud_allowed`**: dev and staging builds use the production API, so they must never sync, or an unreleased save format reaches production. Exceptions: a dev build against a local Worker, or with `window.hf_cloud_test` (e2e stubs).
- **Auth**: the lostark.bible bearer token. The Worker asks `/api/oauth/user` for the id and trusts the token's SHA-256 for a day, so a token revoked there still works here for up to a day. Sign-out calls `DELETE /user/session`.
- **Rows**: one save per device (`saves`), plus the newest 6 per user that a conflict or restore discarded (`overwritten`). Limits at the top of `users.js` (body under D1's 2 MB row, 20 devices).
- **Counters** (`{device: uploads}` on each save) decide: a save is loaded without asking when this device is fresh, or unedited and the other save includes all of its uploads; otherwise the conflict popup (`decide`). Loading "theirs" after a conflict uploads at once, so the other device sees it was taken.
- **Edited** means `fingerprint(config)` changed: it must leave out everything a device changes by itself (fetched prices and bundles, active character, last seen change log, snapshots' `sent`), or two idle devices conflict.
- At launch the cloud sync runs before the roster sync and auto-refresh (`after_launch`), so they edit the save that is kept. A load reloads the page, never during an optimizer run or scan.
- A save of a newer format reloads the page once a session, then errors.
- `hf_cloud` (device id, enabled, counters, synced fingerprint) is in localStorage outside the save, so it is never exported or loaded.

## Test site (branch `test`, not merged into `main`, checked 2026-12-25)

What branch `test` adds, so that `main` doesn't have it yet:

- **`test.honing-forecast.com`** serves the committed `dist/` of branch `test`, built with `pnpm staging-build` (`.env.staging`, mode `staging`: cloud saves on, since it has its own database; analytics uploads off).
- **Its Worker** is `[env.test]` in `wrangler.toml`, at `test-api.honing-forecast.com`, deployed with `pnpm cloudflare-deploy-test`. Databases `test-hf-users` and `test-hf-analytics`; `hf-market` is production's, only read (no cron). No KR key, so KR lookups fail.
- `pnpm cloudflare-dev` and `cloud_live.spec.ts` use `test-hf-users` there instead of `hf-users-preview`: the spec empties the token's account, test-site saves included.
- `pnpm deploy` refuses a staging `dist/`: rebuild with `pnpm no-test-build` after merging `test`.
- **When merging:** its note edits are to the old layout and are all covered here. Keep `main`'s notes, then make this section and "Invariants" (staging syncs) the normal state.

## Testing

- `tests/e2e/cloud.spec.ts` stubs the routes (part of `pnpm test:e2e`).
- `tests/e2e/cloud_live.spec.ts`: needs `pnpm cloudflare-dev` on localhost:8787 (`CLOUD_LIVE_URL` if another port) and `BIBLE_TOKEN` in `.env.local`, else skipped. It works on `hf-users-preview` only, which it empties. lostark.bible refuses a local `wrangler dev`, so it cannot run against one.
