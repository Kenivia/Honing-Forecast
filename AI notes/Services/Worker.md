# The Worker

The site is static; everything external goes through one Cloudflare Worker at `https://api.honing-forecast.com` (`VITE_WORKER_URL`). Custom domain only (`workers_dev = false`: workers.dev bypassed the zone's WAF). The user deploys it.

`cloudflare/`: `worker.js` (routes, per-IP limits, cron), `character.js` (lostark.bible, KR and RU lookups), `market.js` (`Market data.md`, `Market prices.md`), `analytics.js` (`Analytics.md`; `POST /moves` is `Frontend/Domain move.md`, "Monitoring"), `users.js` (`Cloud saves.md`), `http.js` (`reply`, CORS, `allow`), `collect.js` (cron collector), `series.js`, `kr.js`, `ru.js` (RU armory).

Proxies hold no parsing logic: the frontend parses what comes back. Upstream requests to lostark.bible carry `Referer: https://honing-forecast.com/` (`UWUOWO_HEADERS`); lostark.bible confirmed it is covered, and it blocks Workers it has not allowed (ours is allowed, a local `wrangler dev` gets 403).

## Caching and limits

- **Workers Cache** (`[cache] enabled`), not KV: GET responses by path and query, for their `Cache-Control`. `reply(body, status, type, cache)`: 200s default to 60 s, everything else `no-store`; pass 0 for writes and passing failures. A hit never runs the Worker but still counts toward the free plan's 100k requests a day. A deploy empties it. `wrangler dev` does not emulate it.
- **Upstream limits**, per source per minute, global (`LIMITS` in `http.js`: `market`, `bible`, `kr`, `ru`): `allow()` is one upsert on D1 `hf-analytics` `limits`. Only cache misses reach it. An allowed fetch costs a D1 row write, so a source held at its cap all day would pass the free daily write limit: accepted, it fails closed.
- **Per-IP limits**: `ROUTE_LIMITS` in `worker.js` maps routes to the `[[ratelimits]]` bindings of `wrangler.toml`. A new route needs a row there. Loopback calls carry no IP and are not limited. **Deployed, these bindings do not reliably refuse anything** (see Don't try). Only the zone's WAF rule (the user's, dashboard; free plan: one rule, so it covers the Pages site too) blocks before the Worker.

## Deploying and testing

- `pnpm cloudflare-deploy`; the test site's Worker: `pnpm cloudflare-deploy-test` (`Cloud saves.md`, "Test site"). Schema files are applied by hand from `cloudflare/` (`wrangler d1 execute <db> --remote --file <schema>`): `schema.sql` → `hf-analytics`, `market_schema.sql` → `hf-market`, `users_schema.sql` → `hf-users`.
- Secrets `LOSTARK_KR_KEY`, `DISCORD_BOT_TOKEN`; var `DISCORD_CHANNEL_ID`.
- `pnpm cloudflare-dev` runs the Worker remotely. Cloud saves use `test-hf-users` there; the other two databases have no preview id, so assume they are the real ones (unverified).
- Local testing of the cron: `Market data.md`, "Collector".

## Don't try

- Don't count on the Rate Limiting binding alone for per-IP limits: deployed, 80 of 80 requests passed a 30/min limit (checked 2026-11-24; it works locally; workers-sdk issue 16097). Check with a burst after any change.
- Don't use the classic Cache API (`caches.default`): it does nothing on workers.dev. Use GET-only routes and `Cache-Control`.
- Don't cache in KV: the free plan allows 1k KV writes a day.
- Don't make a cached read a POST keyed by a hash of its body: Workers Cache keys GETs by path and query.
- Don't leave upstream fetches unlimited, or the upload's lookups uncached (they go through the cached loopback route `/bible`).
