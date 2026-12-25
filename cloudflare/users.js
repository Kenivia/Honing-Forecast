import { reply } from "./http.js";
import { unhex } from "./series.js";

// Cloud saves in D1 hf-users (frontend/Utils/CloudSync.ts): one gzipped save per device, and the saves conflicts
// overwrote, keyed by the lostark.bible user id of the bearer token. The Worker only stores; which save to load is the
// client's call.

const BIBLE_USER = "https://lostark.bible/api/oauth/user";
// a checked token is trusted this long before lostark.bible is asked again
const RECHECK_MS = 24 * 3600 * 1000;
// under D1's 2 MB row
const MAX_SAVE = 1_900_000;
const MAX_DEVICES = 20;
const DEVICE = /^[0-9a-f-]{36}$/;
// overwritten saves kept per user: five conflicts and the save a restore replaced
const MAX_OVERWRITTEN = 6;

const json = (body) => reply(JSON.stringify(body), 200, "application/json", 0);
const done = () => reply("ok", 200, "text/plain", 0);

async function tokenHash(token) {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(token));
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

// the user id, or a Response to send instead
async function userOf(request, env) {
  const token = request.headers.get("Authorization")?.match(/^Bearer (\S+)$/)?.[1];
  if (!token) return reply("Sign in with lostark.bible", 401);
  const hash = await tokenHash(token);
  const now = Date.now();
  const known = await env.USERS.prepare(`SELECT user_id FROM tokens WHERE hash = ? AND checked_at > ?`)
    .bind(hash, now - RECHECK_MS)
    .first();
  if (known) return known.user_id;
  // lostark.bible answers only Workers it allows (ours; not a local `wrangler dev`)
  const response = await fetch(BIBLE_USER, {
    headers: { "User-Agent": "honing-forecast.com", Authorization: `Bearer ${token}` },
  });
  if (response.status === 401) return reply("Sign in with lostark.bible again", 401);
  if (!response.ok) return reply(`lostark.bible ${response.status}`, 502);
  const { id } = await response.json();
  await env.USERS.batch([
    env.USERS.prepare(`DELETE FROM tokens WHERE checked_at <= ?`).bind(now - RECHECK_MS),
    env.USERS.prepare(
      `INSERT INTO tokens (hash, user_id, checked_at) VALUES (?, ?, ?)
       ON CONFLICT (hash) DO UPDATE SET user_id = excluded.user_id, checked_at = excluded.checked_at`,
    ).bind(hash, id, now),
  ]);
  return id;
}

// /user/... routes; null when none matches
export async function handleUser(request, env, path) {
  const route = path.match(/^\/user\/(saves|session|overwritten|account)(?:\/([^/]+))?$/);
  if (!route) return null;
  const [, kind, key] = route;
  const method = request.method;

  if (kind === "session") {
    // sign-out: forget the token here too, so it is checked again on its next use
    if (method !== "DELETE" || key) return null;
    const token = request.headers.get("Authorization")?.match(/^Bearer (\S+)$/)?.[1];
    if (token) await env.USERS.prepare(`DELETE FROM tokens WHERE hash = ?`).bind(await tokenHash(token)).run();
    return done();
  }
  if (key !== undefined && !(kind === "saves" ? DEVICE : /^\d+$/).test(key)) return reply("Bad path", 400);

  const user = await userOf(request, env);
  if (user instanceof Response) return user;
  const db = env.USERS;
  if (kind === "overwritten") return await overwritten(request, db, user, key);
  if (kind === "account") {
    // PUT "on" or "off": syncing for every device of the user
    if (method !== "PUT" || key) return null;
    await ((await request.text()) === "on" ? db.prepare(`DELETE FROM accounts_off WHERE user_id = ?`) : turnOff(db)).bind(user).run();
    return done();
  }

  if (method === "GET" && !key) {
    const { results } = await db
      .prepare(`SELECT device, n, version, counters, summary, saved_at FROM saves WHERE user_id = ? ORDER BY n`)
      .bind(user)
      .all();
    const saves = results.map((r) => ({ ...r, counters: JSON.parse(r.counters), summary: JSON.parse(r.summary) }));
    return json({ on: !(await isOff(db, user)), saves });
  }
  if (method === "GET") {
    const row = await db.prepare(`SELECT hex(body) AS h FROM saves WHERE user_id = ? AND device = ?`).bind(user, key).first();
    if (!row) return reply("Not Found", 404);
    return reply(unhex(row.h), 200, "application/gzip", 0);
  }
  if (method === "PUT" && key) return await putSave(request, db, user, key);
  if (method === "DELETE" && !key) {
    // and off for the account, or another device would upload its save again
    await db.batch([
      turnOff(db).bind(user),
      db.prepare(`DELETE FROM saves WHERE user_id = ?`).bind(user),
      db.prepare(`DELETE FROM users WHERE user_id = ?`).bind(user),
      db.prepare(`DELETE FROM overwritten WHERE user_id = ?`).bind(user),
    ]);
    return done();
  }
  return null;
}

const turnOff = (db) => db.prepare(`INSERT OR IGNORE INTO accounts_off (user_id) VALUES (?)`);
const isOff = (db, user) => db.prepare(`SELECT 1 FROM accounts_off WHERE user_id = ?`).bind(user).first();

const summaryOf = (meta) => {
  const summary = JSON.stringify(meta?.summary);
  return Number.isInteger(meta?.version) && typeof meta.summary === "object" && summary.length < 1000 ? summary : null;
};

// body: the gzipped save; X-Save-Meta: {version, counters, summary}
async function putSave(request, db, user, device) {
  if (await isOff(db, user)) return reply("Syncing is off for this account", 409);
  const body = new Uint8Array(await request.arrayBuffer());
  if (body.byteLength > MAX_SAVE) return reply("Save too large", 413);
  const meta = JSON.parse(request.headers.get("X-Save-Meta") ?? "null");
  const summary = summaryOf(meta);
  const counters = JSON.stringify(meta?.counters);
  if (!summary || typeof meta.counters !== "object" || counters.length > 3000) return reply("Bad save", 400);
  const now = Date.now();

  const updated = await db
    .prepare(
      `UPDATE saves SET version = ?, counters = ?, summary = ?, saved_at = ?, body = ?
       WHERE user_id = ? AND device = ? RETURNING n`,
    )
    .bind(meta.version, counters, summary, now, body, user, device)
    .first();
  if (updated) return json({ n: updated.n, saved_at: now });

  const { count } = await db.prepare(`SELECT COUNT(*) AS count FROM saves WHERE user_id = ?`).bind(user).first();
  if (count >= MAX_DEVICES) return reply("Too many devices, delete all cloud saves to start over", 409);
  const { next_n: n } = await db
    .prepare(
      `INSERT INTO users (user_id, next_n) VALUES (?, 1)
       ON CONFLICT (user_id) DO UPDATE SET next_n = next_n + 1 RETURNING next_n`,
    )
    .bind(user)
    .first();
  // two tabs of a new device may both get here: the second keeps the first's number
  const row = await db
    .prepare(
      `INSERT INTO saves (user_id, device, n, version, counters, summary, saved_at, body)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?)
       ON CONFLICT (user_id, device) DO UPDATE SET version = excluded.version, counters = excluded.counters,
         summary = excluded.summary, saved_at = excluded.saved_at, body = excluded.body
       RETURNING n`,
    )
    .bind(user, device, n, meta.version, counters, summary, now, body)
    .first();
  return json({ n: row.n, saved_at: now });
}

// The saves conflicts (and restores) overwrote. POST X-Save-Meta: {from, by, restore, version, summary}, devices by id;
// the body is the save, or with `copy` the Worker takes `from`'s cloud save (a conflict won by this device).
async function overwritten(request, db, user, id) {
  const method = request.method;
  if (method === "GET" && !id) {
    const { results } = await db
      .prepare(
        `SELECT id, at, from_device, from_n, by_device, by_n, restore, version, summary
         FROM overwritten WHERE user_id = ? ORDER BY id DESC`,
      )
      .bind(user)
      .all();
    return json(results.map((r) => ({ ...r, restore: !!r.restore, summary: JSON.parse(r.summary) })));
  }
  if (method === "GET") {
    const row = await db.prepare(`SELECT hex(body) AS h FROM overwritten WHERE user_id = ? AND id = ?`).bind(user, id).first();
    if (!row) return reply("Not Found", 404);
    return reply(unhex(row.h), 200, "application/gzip", 0);
  }
  if (method === "DELETE" && id) {
    await db.prepare(`DELETE FROM overwritten WHERE user_id = ? AND id = ?`).bind(user, id).run();
    return done();
  }
  if (method !== "POST" || id) return null;

  const meta = JSON.parse(request.headers.get("X-Save-Meta") ?? "null");
  if (!DEVICE.test(meta?.from) || !DEVICE.test(meta?.by)) return reply("Bad save", 400);
  const number = async (device) =>
    (await db.prepare(`SELECT n FROM saves WHERE user_id = ? AND device = ?`).bind(user, device).first())?.n ?? null;
  const [from_n, by_n] = [await number(meta.from), await number(meta.by)];
  let insert;
  if (meta.copy) {
    insert = db
      .prepare(
        `INSERT INTO overwritten (user_id, at, from_device, from_n, by_device, by_n, restore, version, summary, body)
         SELECT user_id, ?, device, n, ?, ?, 0, version, summary, body FROM saves WHERE user_id = ? AND device = ?`,
      )
      .bind(Date.now(), meta.by, by_n, user, meta.from);
  } else {
    const body = new Uint8Array(await request.arrayBuffer());
    if (body.byteLength > MAX_SAVE) return reply("Save too large", 413);
    const summary = summaryOf(meta);
    if (!summary) return reply("Bad save", 400);
    insert = db
      .prepare(
        `INSERT INTO overwritten (user_id, at, from_device, from_n, by_device, by_n, restore, version, summary, body)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
      )
      .bind(user, Date.now(), meta.from, from_n, meta.by, by_n, meta.restore ? 1 : 0, meta.version, summary, body);
  }
  await db.batch([
    insert,
    db
      .prepare(
        `DELETE FROM overwritten WHERE user_id = ?1 AND id NOT IN
           (SELECT id FROM overwritten WHERE user_id = ?1 ORDER BY id DESC LIMIT ?2)`,
      )
      .bind(user, MAX_OVERWRITTEN),
  ]);
  return done();
}
