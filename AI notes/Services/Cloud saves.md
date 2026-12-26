# Cloud saves

Sync of the whole save for users signed in with lostark.bible. Client `frontend/Utils/CloudSync.ts`, Worker `cloudflare/users.js` (schema `users_schema.sql`, D1 `hf-users`, binding `USERS`). The Worker only stores; which save to load is the client's call.

**State (checked 2026-12-26):** live on honing-forecast.com and the test site; the `Production` branch and the served bundle both have it.

## The user's decisions

- lostark.bible sign-in only. Same Worker as everything else.
- The whole save, snapshots included; a conflict is a choice between whole saves.
- The Cloud Sync tab lists only "Saves overwritten by conflict" (empty: "No conflicts have occurred."). No device list, no status in the header.
- Syncing can be turned off for the account or for one device. "Delete all cloud saves" turns the account off, so the cloud stays empty, and leaves each device's own setting.
- Delete confirmations say it is irreversible. Loading an overwritten save keeps the current one, and its tooltip says so.
- Sync only on `honing-forecast.com` and the test site, never pages.dev (even with `?stay`).
- A newer deploy is reloaded into, with a banner (`Frontend/Updates and changelogs.md`).
- Live tests run through `pnpm cloudflare-dev` with a real token, not one-off checks.

## Invariants

- **The account's switch** (`accounts_off`, `PUT /user/account` with `on` or `off`): the Worker refuses uploads while it is off, and `GET /user/saves` returns it (`{on, saves}`), so other devices learn it on their next sync. Loading and exporting overwritten saves still works.
- **`cloud_allowed`**: dev builds use the production API, so they must never sync, or an unreleased save format reaches production. Exceptions: a local Worker, or `window.hf_cloud_test` (e2e stubs). Staging builds do sync: their Worker has its own database.
- **Auth**: the lostark.bible bearer token, accepted only if the Worker exchanged its code itself (`POST /user/session`, client id `BIBLE_CLIENT_ID` in `wrangler.toml`), which is what puts its SHA-256 in `tokens`. An unknown token is a 401, which signs the user out, so the header offers the sign-in (`api`, `CloudSync.ts`). A known one is checked with lostark.bible once a day, so a token revoked there still works here for up to a day. Sign-out calls `DELETE /user/session`.
- **Where cloud saves don't work** (dev builds, pages.dev) the browser exchanges the code, so dev tokens are never accepted by the production Worker.
- **Rows**: one save per device (`saves`), plus the newest 6 per user that a conflict or restore discarded (`overwritten`). Limits at the top of `users.js` (body under D1's 2 MB row, 20 devices).
- **Counters** (`{device: uploads}` on each save) decide: a save is loaded without asking when this device is fresh, or unedited and the other save includes all of its uploads; otherwise the conflict popup (`decide`). Loading "theirs" after a conflict uploads at once, so the other device sees it was taken.
- **Edited** means `fingerprint(config)` changed: it must leave out everything a device changes by itself (fetched prices and bundles, active character, last Choices tab, market roster, last seen change log, snapshots' `sent`), or two idle devices conflict.
- At launch the cloud sync runs before the roster sync and auto-refresh (`after_launch`), so they edit the save that is kept. A load reloads the page, never during an optimizer run or scan.
- A save of a newer format reloads the page once a session, then errors.
- `hf_cloud` (device id, enabled, counters, synced fingerprint) is in localStorage outside the save, so it is never exported or loaded.

## Test site

- **`test.honing-forecast.com`** serves the committed `dist/` of branch `test` (Pages deploys a push only when `dist/` changed), built with `pnpm staging-build` (`.env.staging`, mode `staging`: cloud saves on, analytics uploads off).
- **Its Worker** is `[env.test]` in `wrangler.toml`, at `test-api.honing-forecast.com`, deployed with `pnpm cloudflare-deploy-test`. Databases `test-hf-users` and `test-hf-analytics`; `hf-market` is production's, only read (no cron). No KR key, so KR lookups fail.
- **After merging `test` into `main`, rebuild `dist/` with `pnpm no-test-build`**: the merge brings the staging build along, which `pnpm deploy` refuses.

## Testing

- `tests/e2e/cloud.spec.ts` stubs the routes (part of `pnpm test:e2e`).
- `tests/unit/cloud-saves/worker_auth.test.ts`: who the Worker lets in, on SQLite with the real schema.
- `tests/e2e/cloud_live.spec.ts`: needs `pnpm cloudflare-dev` on localhost:8787 (`CLOUD_LIVE_URL` if another port) and `BIBLE_TOKEN` in `.env.local`, else skipped. It works on `test-hf-users` only, shared with the test site: it empties the token's account there, test-site saves included. It enters the token in `tokens` itself through wrangler, since `BIBLE_TOKEN` was not issued through the Worker. lostark.bible refuses a local `wrangler dev`. More than one run a minute hits the 60 a minute limit.

## Don't try

- Don't accept a token because `/api/oauth/user` answers for it: that response does not say which app the token was issued to, so any other site's lostark.bible sign-in could read and delete the user's saves (shown with the dev client's token, 2026-12-26). An `Origin` check is no substitute, a server can fake it.
