# Domain move

The site lives at `honing-forecast.com`. The old `honing-forecast.pages.dev` still serves the same build and hands each browser's data over. localStorage is per origin, so only a page on the old origin can send it: a server-side redirect would strand it. Same scheme as loa-sim's move off `loa-sim.vercel.app`. The move's staging pair is retired (branch `migration2` still exists but nothing uses it); `test.honing-forecast.com` is now the test site (`Services/Cloud saves.md`).

Setup: one Pages project on both domains, serving the committed `dist/`. `www` is a 301 to the apex by a Redirect Rule (never a second Pages domain: its own origin, its own empty storage). The Worker is at `api.honing-forecast.com`.

## Still to come

Once the user is content that most players have moved, a full update that only does a simple redirect replaces the hand-off. **Not to be done without the user's word.** It strands the saves of whoever has not visited by then, which is why it waits; "Monitoring" below shows who still arrives. Until then: no server-side 301 or Search Console Change of Address, so search ranking for the old domain can only lean on the JS redirect and a canonical link (`index.html` has none yet).

## Switch

`VITE_MIGRATE_FROM` / `VITE_MIGRATE_TO` (origins, no trailing slash), filled into `index.html` and `migrate/index.html` by Vite; both set in `.env.production`, empty turns it all off. `.env.development` makes `[::1]:5173` the old site and `localhost:5173` the new (Vite listens on `::1` only). Cloudflare's env vars do nothing, since it does not build. The sender checks `location.origin === FROM` exactly, so branch previews never send.

## Protocol

- **Sender** (inline script at the top of `index.html`, before any bundle): on the old origin sets `hf_leaving` (the app does not mount). With nothing stored or already moved (`hf_moved`) it redirects straight. Otherwise it sends every localStorage key, compressed, in chunks in the URL hash to `TO/migrate/` (the hash never reaches a server). After 3 failed tries it gives up and redirects. `?stay` skips it all, so the old site stays usable for a manual backup.
- **Receiver** (`migrate/index.html`, second Vite entry, no bundle): accepts data only with `document.referrer` on `FROM` (a hand-made link must not write storage). Writes non-save keys only where missing and parks the save keys in `hf_moved_in`.
- **App** (`RosterConfig` `init`): the parked save replaces this site's only if that is still fresh (`fresh_profile_id`, no snapshots; visiting at all writes a default save, so "no key" would not do). Otherwise a banner offers Download, Use it instead, Discard.

## Monitoring

Every outcome is POSTed by the loaded app to `/moves` (`Utils/MoveReport.ts`), whatever the analytics opt-out, once per outcome per browser; no names or save data. D1 `hf-analytics` `moves`:

`wrangler d1 execute hf-analytics --remote --command "select site, outcome, count(*) from moves group by 1, 2"` (from `cloudflare/`).

A browser with nothing stored reports nothing, nor does one that never reaches the new app: compare with pages.dev visits in Cloudflare Web Analytics.

## Testing

`tests/e2e/domain_move.spec.ts`, part of `pnpm test:e2e` (restart a dev server started without `.env.development`'s vars). It puts each real save (`tests/V7 config` to `v13 config.json`) on the old site and expects it migrated: **add the next real save there on each version bump.** Storage is seeded on a blank routed page so the app's `pagehide` write does not interfere.

lostark.bible redirect URIs registered for sign-in include both domains: `Services/lostark.bible OAuth API.md`, "How we use it".
