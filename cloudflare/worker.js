import { unflatten } from "devalue";
import { alert, collect, mergeRows } from "./collect.js";
import { kr, krCharacter, krPrices, krRoster } from "./kr.js";

const MARKET_URL =
  "https://marketdata-api.yrzhao1068589.workers.dev/v1/prices/latest";
const BIBLE_URL = "https://lostark.bible";
// seconds Workers Cache keeps a 200 unless the route says otherwise; a hit never runs the Worker
const CACHE_S = 60;
// upstream fetches per minute, across all of Cloudflare; the Korean API allows 100, the collector takes up to 40 a run
const LIMITS = { market: 10, bible: 200, kr: 40 };
const MAX_UPLOAD = 300_000;
// one market scanner pass (crates/market); a full one is about 100 KB
const MAX_SCAN = 1_000_000;
// one upload's share of the lostark.bible limit
const MAX_CHARS = 40;
const BIBLE_REGIONS = { nae: "NA", euc: "CE" };
const HOUR_MS = 3600 * 1000;
const WEEK_MS = 7 * 24 * HOUR_MS;
// an exported character is looked up again this long after its last export
const FOLLOWUP_MS = 24 * HOUR_MS;
// Royal Crystals the currency exchange takes for 100 Crystals' worth of gold
const ROYAL_PER_100_CRYSTALS = 238;
const MARI_PERIOD_MS = 12 * 3600 * 1000;
// a weekly reset, Thursday 10:00 UTC
const RESET = Date.UTC(2026, 0, 1, 10);

// per-IP limits: [method, path pattern, binding]; the numbers are the [[ratelimits]] in wrangler.toml
const ROUTE_LIMITS = [
  ["GET", /^\/(character|bible)\//, "LIMIT_BIBLE"],
  ["GET", /^\/(prices|shop|history)\/|^\/mari$/, "LIMIT_MARKET"],
  ["POST", /^\/snapshots$/, "LIMIT_SNAPSHOTS"],
  ["POST", /^\/moves$/, "LIMIT_MOVES"],
];

export const UWUOWO_HEADERS = {
  "User-Agent":
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
  Accept: "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
  "Accept-Language": "en-US,en;q=0.9",
  "Accept-Encoding": "gzip, deflate, br",
  Connection: "keep-alive",
  Referer: "https://honing-forecast.com/",
};

export default {
  async fetch(request, env, ctx) {
    try {
      const url = new URL(request.url);

      if (request.method === "OPTIONS") {
        return corsResponse(null, 204);
      }

      // the loopback calls (uploads, follow-ups) carry no client IP and are not limited
      const ip = request.headers.get("CF-Connecting-IP");
      const limit = ROUTE_LIMITS.find(
        ([method, path]) =>
          request.method === method && path.test(url.pathname),
      );
      if (ip && limit && !(await env[limit[2]].limit({ key: ip })).success) {
        return reply("Too many requests", 429);
      }

      if (request.method === "GET") {
        const character = url.pathname.match(
          /^\/character\/([^/]+)\/([^/]+)(?:\/([^/]*))?$/,
        );
        if (character) {
          const [, region, char_name, suffix = ""] = character;
          if (region === "KR") {
            return await handleKrCharacter(decodeURIComponent(char_name), suffix, env);
          }
          return await handleCharacterProxy(region, char_name, suffix, env);
        }
        const prices = url.pathname.match(/^\/prices\/([a-z]+)$/);
        if (prices) {
          return await handlePrices(
            prices[1],
            url.searchParams.get("items") ?? "",
            env,
          );
        }
        const scans = url.pathname.match(
          /^\/scans\/(?:latest\/([a-z]+)|(\d+)|history\/([a-z]+)\/(\d{4}-\d{2}))$/,
        );
        if (scans) {
          const [, latest, id, region, month] = scans;
          if (latest)
            return await handleScanGet(
              "region = ? ORDER BY started DESC",
              latest,
              env,
            );
          if (id) return await handleScanGet("id = ?", Number(id), env);
          return await handleHistory(region, month, env);
        }
        if (url.pathname === "/mari") return await handleMari(env);
        const shop = url.pathname.match(/^\/shop\/([a-z]+)$/);
        if (shop) return await handleShop(shop[1], env);
        const bible = url.pathname.match(/^\/bible\/([^/]+)\/([^/]+)$/);
        if (bible) {
          return await handleBible(bible[1], decodeURIComponent(bible[2]), env);
        }
        const collected = url.pathname.match(
          /^\/history\/(?:(hourly|daily)\/([^/]+)\/([^/]+)\/([^/]+)\/([\d-]+)|catalog\/([^/]+))$/,
        );
        if (collected) return await handleCollected(collected, env);
      }

      if (request.method === "POST" && url.pathname === "/snapshots") {
        // awaited so a failure gets the catch's CORS headers
        return await handleSnapshots(request, env, ctx);
      }

      if (request.method === "POST" && url.pathname === "/scans") {
        return await handleScan(request, env);
      }

      if (request.method === "POST" && url.pathname === "/history/import") {
        return await handleImport(request, env);
      }

      if (request.method === "POST" && url.pathname === "/moves") {
        return await handleMove(request, env);
      }

      return reply("Not Found", 404);
    } catch (e) {
      return reply(`Worker error: ${e.message}`, 500);
    }
  },

  // every 5 minutes: the hour's first run does the lostark.bible follow-ups (their loopback calls would
  // eat the collector's fetches), the others collect market data
  async scheduled(controller, env, ctx) {
    const now = controller.scheduledTime;
    if (new Date(now).getUTCMinutes() < 5) return await followUp(env, ctx);
    try {
      console.log(JSON.stringify(await collect(env, now)));
    } catch (e) {
      // at most one a run; D1 itself may be what failed, so nothing is kept
      await alert(env, [`run failed: ${e.message}`]);
    }
  },
};

// One fetch from the source, unless this minute's are used up. Only cache misses get here.
async function allow(env, source) {
  const row = await env.DB.prepare(
    `INSERT INTO limits (source, minute, n) VALUES (?1, ?2, 1)
     ON CONFLICT (source) DO UPDATE SET n = CASE WHEN minute = ?2 THEN n + 1 ELSE 1 END, minute = ?2
     WHERE minute != ?2 OR n < ?3
     RETURNING n`,
  )
    .bind(source, Math.floor(Date.now() / 60_000), LIMITS[source])
    .first();
  return row !== null;
}

async function handleCharacterProxy(region, charName, suffix, env) {
  if (!(await allow(env, "bible"))) return reply("Rate limited", 429);
  const upstream = await fetch(
    `${BIBLE_URL}/character/${region}/${charName}` +
      (suffix ? `/${suffix}` : ""),
    { headers: UWUOWO_HEADERS },
  );
  const data = await upstream.text();
  if (!upstream.ok) {
    return reply(`Upstream error: ${upstream.status}, response: ${data}`, 502);
  }
  if (data == "") return reply(`Empty response: ${upstream.status}`, 502);
  return reply(data, 200, "text/html");
}

// A KR character cut down to what an import needs (krCharacter), or with suffix "roster" its server's names; null when
// there is no such character.
async function handleKrCharacter(name, suffix, env) {
  if (!["", "roster"].includes(suffix)) return reply("Not Found", 404);
  if (!(await allow(env, "kr"))) return reply("Rate limited", 429);
  const found = suffix
    ? krRoster(await kr(env, `/characters/${encodeURIComponent(name)}/siblings`), name)
    : krCharacter(await kr(env, `/armories/characters/${encodeURIComponent(name)}?filters=profiles+equipment`));
  return reply(JSON.stringify(found), 200, "application/json");
}

const fetchMarket = (region, items) =>
  fetch(MARKET_URL, {
    method: "POST",
    headers: {
      Accept: "*/*",
      "Accept-Language": "en-US,en;q=0.9",
      "Content-Type": "application/json",
      Priority: "u=4",
    },
    body: JSON.stringify({ region_slug: region, item_slugs: items.split(",") }),
  });

// The newest price of each item, from loa-buddy or the scanner's lowest listings (market_latest):
// [{item_slug, price, timestamp (s), source: "loa-buddy" | "hf"}]. Either source alone is enough.
async function handlePrices(region, items, env) {
  const wanted = new Set(items.split(","));
  if (region === "kr") return await handleKrPrices(wanted, env);
  const [loa, ours] = await Promise.allSettled([
    (async () => {
      if (!(await allow(env, "market"))) throw new Error("Rate limited");
      const upstream = await fetchMarket(region, items);
      if (!upstream.ok) throw new Error(`Upstream error: ${upstream.status}`);
      return await upstream.json();
    })(),
    env.DB.prepare(`SELECT body FROM market_latest WHERE region = ?`)
      .bind(region)
      .first(),
  ]);
  if (loa.status === "rejected" && ours.status === "rejected") {
    return reply(`No prices: ${loa.reason.message}`, 502);
  }
  const best = {};
  for (const row of loa.value ?? []) {
    best[row.item_slug] = { ...row, source: "loa-buddy" };
  }
  const latest = JSON.parse(ours.value?.body ?? "{}");
  for (const [slug, [price, at]] of Object.entries(latest)) {
    const timestamp = Date.parse(at) / 1000;
    if (wanted.has(slug) && !(best[slug]?.timestamp >= timestamp)) {
      best[slug] = { item_slug: slug, price, timestamp, source: "hf" };
    }
  }
  return reply(JSON.stringify(Object.values(best)), 200, "application/json");
}

// KR has no live source: the collector's hourly lowest prices, today's (UTC) or else yesterday's.
async function handleKrPrices(wanted, env) {
  const day = (ms) => new Date(ms).toISOString().slice(0, 10);
  const now = Date.now();
  const { results } = await env.MARKET.prepare(
    `SELECT day, body FROM hourly WHERE source = 'kr' AND region = 'kr' AND grp = '50000' AND day IN (?, ?) ORDER BY day DESC`,
  )
    .bind(day(now), day(now - 24 * HOUR_MS))
    .all();
  return reply(JSON.stringify(krPrices(results, wanted)), 200, "application/json");
}

// loa-buddy's slug of an in-game name: "Artisan's Metallurgy: Level 1" -> "artisans-metallurgy-level-1"
const slug = (name) =>
  name
    .toLowerCase()
    .replace(/'/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");

// A character's raids and gear, for uploads through the cache. Passing failures are not cached.
async function handleBible(region, name, env) {
  const [raids, gear] = await Promise.all([
    fetchRaids(region, name, env),
    fetchGear(region, name, env),
  ]);
  const cache = [raids, gear].every(
    (v) => typeof v !== "string" || v === "private" || v === "not found",
  );
  return reply(JSON.stringify({ raids, gear }), 200, "application/json", cache ? CACHE_S : 0);
}

// Each character's raids and gear, or why there are none, through a loopback call each, so
// Workers Cache serves a character looked up within the minute and each has its own subrequests.
async function lookUp(ctx, region, names) {
  const raids = {};
  const gear = {};
  const bible_region = BIBLE_REGIONS[region];
  await Promise.all(
    Object.entries(names).map(async ([id, name]) => {
      if (!bible_region) return (raids[id] = gear[id] = "no region");
      if (!valid_name(name)) return (raids[id] = gear[id] = "no name");
      const res = await ctx.exports.default
        .fetch(
          `https://loopback/bible/${bible_region}/${encodeURIComponent(name)}`,
        )
        .then((res) => res.json())
        .catch((e) => ({
          raids: `error ${e.message}`,
          gear: `error ${e.message}`,
        }));
      raids[id] = res.raids;
      gear[id] = res.gear;
    }),
  );
  return { raids, gear };
}

const valid_name = (name) => !!name && !/^Newchar\d*$/.test(name);

// One roster's snapshots, stored with each character's recent raids from lostark.bible and
// without anything that names the character.
// one row per domain-move outcome a browser reports
async function handleMove(request, env) {
  const body = await request.text();
  if (body.length > 2000) return reply("Too large", 413);
  const { site, version, outcome, error, chunks, bytes } = JSON.parse(body);
  if (typeof outcome !== "string") return reply("Bad report", 400);
  const text = (v) => (typeof v === "string" ? v.slice(0, 300) : null);
  const int = (v) => (Number.isInteger(v) ? v : null);
  await env.DB.prepare(
    `INSERT INTO moves (received, site, version, outcome, error, chunks, bytes) VALUES (?, ?, ?, ?, ?, ?, ?)`,
  )
    .bind(
      Date.now(),
      text(site),
      text(version),
      text(outcome),
      text(error),
      int(chunks),
      int(bytes),
    )
    .run();
  return reply("ok", 200, "text/plain", 0);
}

// One market scanner pass, kept whole; its points [key, day, value] are merged into its region's
// history, one row per month (a later value for the same key and day wins), and its materials' lowest
// listings into market_latest (a newer read wins). Only the scanner's token may post.
async function handleScan(request, env) {
  if (!(await authorized(request, env))) return reply("Unauthorized", 401);
  const body = await request.text();
  if (body.length > MAX_SCAN) return reply("Too large", 413);
  const scan = JSON.parse(body);
  const region = scan.region;
  if (typeof region !== "string" || typeof scan.started !== "string") {
    return reply("Bad scan", 400);
  }
  // a retry of a pass already stored
  const old = await env.DB.prepare(
    `SELECT id FROM market_scans WHERE region = ? AND started = ?`,
  )
    .bind(region, scan.started)
    .first();
  if (old) return reply(`stored before as ${old.id}`, 200, "text/plain", 0);

  const months = {};
  for (const [key, day, value] of scan.points ?? []) {
    ((months[day.slice(0, 7)] ??= {})[key] ??= {})[day] = value;
  }
  const writes = [
    env.DB.prepare(
      `INSERT INTO market_scans (region, started, finished, received, body) VALUES (?, ?, ?, ?, ?)`,
    ).bind(region, scan.started, scan.finished ?? null, Date.now(), body),
  ];
  for (const [month, series] of Object.entries(months)) {
    const row = await env.DB.prepare(
      `SELECT body FROM market_history WHERE region = ? AND month = ?`,
    )
      .bind(region, month)
      .first();
    const history = row ? JSON.parse(row.body) : {};
    for (const [key, days] of Object.entries(series)) {
      Object.assign((history[key] ??= {}), days);
    }
    writes.push(
      env.DB.prepare(
        `INSERT INTO market_history (region, month, body) VALUES (?, ?, ?)
         ON CONFLICT (region, month) DO UPDATE SET body = excluded.body`,
      ).bind(region, month, JSON.stringify(history)),
    );
  }
  // each material's lowest listing, where newer than the one kept
  const kept = await env.DB.prepare(
    `SELECT body FROM market_latest WHERE region = ?`,
  )
    .bind(region)
    .first();
  const latest = JSON.parse(kept?.body ?? "{}");
  for (const m of scan.sections?.material ?? []) {
    const price = m.depth?.[0]?.[0];
    const key = slug(m.name);
    if (price === undefined || !m.at || latest[key]?.[1] >= m.at) continue;
    latest[key] = [price, m.at];
  }
  writes.push(
    env.DB.prepare(
      `INSERT INTO market_latest (region, body) VALUES (?, ?)
       ON CONFLICT (region) DO UPDATE SET body = excluded.body`,
    ).bind(region, JSON.stringify(latest)),
  );
  writes.push(...shopWrites(region, scan.sections, env));
  // one transaction: the pass, its history, the latest prices and the shop's reads together
  const [inserted] = await env.DB.batch(writes);
  return reply(
    `stored as ${inserted.meta.last_row_id}`,
    200,
    "text/plain",
    0,
  );
}

async function authorized(request, env) {
  if (!env.MARKET_TOKEN) return false;
  const enc = new TextEncoder();
  const got = enc.encode(request.headers.get("Authorization") ?? "");
  const want = enc.encode(`Bearer ${env.MARKET_TOKEN}`);
  return (
    got.byteLength === want.byteLength &&
    crypto.subtle.timingSafeEqual(got, want)
  );
}

// One stored pass: {id, received, scan}. The latest is not cached (one indexed row per request); a pass by id is.
async function handleScanGet(where, value, env) {
  const row = await env.DB.prepare(
    `SELECT id, received, body FROM market_scans WHERE ${where} LIMIT 1`,
  )
    .bind(value)
    .first();
  if (!row) return reply("No scan", 404);
  return reply(
    `{"id":${row.id},"received":${row.received},"scan":${row.body}}`,
    200,
    "application/json",
    typeof value === "number" ? CACHE_S : 0,
  );
}

// A region's month of history: {key: {day: value}}, {} when there is none.
async function handleHistory(region, month, env) {
  const row = await env.DB.prepare(
    `SELECT body FROM market_history WHERE region = ? AND month = ?`,
  )
    .bind(region, month)
    .first();
  return reply(row?.body ?? "{}", 200, "application/json", 0);
}

// What a pass read in the Lost Ark Shop: Mari's periods, the latest read of each, and the region's latest
// exchange and products, a newer read winning.
function shopWrites(region, sections, env) {
  const writes = (sections?.mari?.periods ?? []).map(({ start, deals }) =>
    env.DB.prepare(
      `INSERT INTO mari (start, body) VALUES (?, ?)
       ON CONFLICT (start) DO UPDATE SET body = excluded.body`,
    ).bind(start, JSON.stringify(deals)),
  );
  for (const kind of ["exchange", "shop"]) {
    const read = sections?.[kind];
    if (!read?.at) continue;
    writes.push(
      env.DB.prepare(
        `INSERT INTO shop_latest (region, kind, at, body) VALUES (?, ?, ?, ?)
         ON CONFLICT (region, kind) DO UPDATE SET at = excluded.at, body = excluded.body
         WHERE excluded.at > shop_latest.at`,
      ).bind(region, kind, read.at, JSON.stringify(read)),
    );
  }
  return writes;
}

// Every period of Mari's shop seen: {start: [{name, quantity, crystals}]}, oldest first.
async function handleMari(env) {
  const { results } = await env.DB.prepare(
    `SELECT start, body FROM mari ORDER BY start`,
  ).all();
  const periods = results.map((r) => `${JSON.stringify(r.start)}:${r.body}`);
  return reply(`{${periods.join(",")}}`, 200, "application/json");
}

// A collected row's body as stored ({key: [values]}, {} when none), or a source's catalog.
async function handleCollected([, table, source, region, grp, period, catalog], env) {
  const row = catalog
    ? await env.MARKET.prepare(`SELECT body FROM catalog WHERE source = ?`).bind(catalog).first()
    : await env.MARKET.prepare(
        `SELECT body FROM ${table} WHERE source = ? AND region = ? AND grp = ? AND ${table === "hourly" ? "day" : "month"} = ?`,
      )
        .bind(source, region, grp, period)
        .first();
  return reply(row?.body ?? "{}", 200, "application/json");
}

// Back-filled rows, one per request ({table, keys: [source, region, grp, period], set: {key: {index: value}}}), filling only
// what the collector has not. Only the market token may post.
async function handleImport(request, env) {
  if (!(await authorized(request, env))) return reply("Unauthorized", 401);
  const row = await request.json();
  if (!["hourly", "daily"].includes(row.table) || row.keys?.length !== 4) return reply("Bad row", 400);
  await env.MARKET.batch(await mergeRows(env.MARKET, [row], false));
  return reply("ok", 200, "text/plain", 0);
}

// What can be bought for crystals now, one row each: Mari's current deals and the shop's products, with
// the gold 100 Crystals sell for at once (the exchange's highest purchase offer).
// {gold_per_100_crystals, royal_per_100_crystals, at: {exchange, shop, mari}, offers: [{source, name,
// price, currency: "blue" | "royal", left, limit, contents: [{name, count, contents?, partial?}], tab?, until?}]}
// Names are as the scanner read them, without spaces.
async function handleShop(region, env) {
  // the region's exchange; the products are the same everywhere, so the newest read of any region
  const [latest, mari] = await env.DB.batch([
    env.DB.prepare(
      `SELECT kind, body FROM shop_latest WHERE region = ? OR kind = 'shop' ORDER BY at`,
    ).bind(region),
    env.DB.prepare(`SELECT start, body FROM mari ORDER BY start DESC LIMIT 1`),
  ]);
  const read = Object.fromEntries(
    latest.results.map((r) => [r.kind, JSON.parse(r.body)]),
  );
  const offers = [];
  const period = mari.results[0];
  const until = period && Date.parse(period.start) + MARI_PERIOD_MS;
  if (period && until > Date.now()) {
    for (const deal of JSON.parse(period.body)) {
      offers.push({
        source: "mari",
        name: deal.name,
        price: deal.crystals,
        currency: "blue",
        left: 1,
        limit: 1,
        until: new Date(until).toISOString(),
        contents: [{ name: deal.name, count: deal.quantity }],
      });
    }
  }
  // a product listed on two tabs is one offer
  const seen = new Set();
  for (const product of read.shop?.products ?? []) {
    const key = `${product.name}|${product.price}|${product.currency}`;
    if (seen.has(key)) continue;
    seen.add(key);
    offers.push({ source: "shop", ...product });
  }
  const bids =
    read.exchange?.crystal_purchase.map((offer) => offer.price) ?? [];
  return reply(
    JSON.stringify({
      gold_per_100_crystals: bids.length ? Math.max(...bids) : null,
      royal_per_100_crystals: ROYAL_PER_100_CRYSTALS,
      at: {
        exchange: read.exchange?.at ?? null,
        shop: read.shop?.at ?? null,
        mari: period?.start ?? null,
      },
      offers,
    }),
    200,
    "application/json",
  );
}

async function handleSnapshots(request, env, ctx) {
  const body = await request.text();
  if (body.length > MAX_UPLOAD) {
    return reply("Too large", 413);
  }
  const { roster, region, version, snapshots } = JSON.parse(body);
  if (typeof roster !== "string" || !Array.isArray(snapshots)) {
    return reply("Bad upload", 400);
  }

  // the latest name of each character
  const names = {};
  for (const snapshot of snapshots) {
    for (const [id, char] of Object.entries(snapshot.chars ?? {})) {
      names[id] = char.name;
      delete char.name;
    }
  }
  const { raids, gear } = await lookUp(
    ctx,
    region,
    Object.fromEntries(Object.entries(names).slice(0, MAX_CHARS)),
  );
  const writes = [
    insertUpload(env, roster, region, version, snapshots, raids, gear),
  ];

  // the exported characters' follow-ups, pushed back by every export
  for (const id of new Set(snapshots.map((snapshot) => snapshot.by))) {
    if (!BIBLE_REGIONS[region] || !valid_name(names[id])) continue;
    writes.push(
      env.DB.prepare(
        `INSERT INTO pending (char, roster, region, version, name, due) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (char) DO UPDATE SET roster = ?2, region = ?3, version = ?4, name = ?5, due = ?6`,
      ).bind(
        id,
        roster,
        region,
        String(version),
        names[id],
        Date.now() + FOLLOWUP_MS,
      ),
    );
  }
  await env.DB.batch(writes);
  return reply("ok", 200, "text/plain", 0);
}

const insertUpload = (env, roster, region, version, snapshots, raids, gear) =>
  env.DB.prepare(
    "INSERT INTO uploads (received, roster, region, version, snapshots, raids, gear) VALUES (?, ?, ?, ?, ?, ?, ?)",
  ).bind(
    Date.now(),
    roster,
    String(region),
    String(version),
    JSON.stringify(snapshots),
    JSON.stringify(raids),
    JSON.stringify(gear),
  );

// The characters whose follow-up is due, looked up again and stored as an upload without
// snapshots, one per roster. A rate-limited one stays for the next run.
async function followUp(env, ctx) {
  const { results } = await env.DB.prepare(
    "SELECT * FROM pending WHERE due <= ? ORDER BY due LIMIT ?",
  )
    .bind(Date.now(), MAX_CHARS)
    .all();
  const rosters = Object.groupBy(results, (row) => row.roster);
  for (const rows of Object.values(rosters)) {
    const { roster, region, version } = rows[0];
    const found = await lookUp(
      ctx,
      region,
      Object.fromEntries(rows.map((row) => [row.char, row.name])),
    );
    const done = rows.filter((row) => found.gear[row.char] !== "rate limited");
    if (done.length === 0) continue;
    const pick = (by) =>
      Object.fromEntries(done.map((row) => [row.char, by[row.char]]));
    await env.DB.batch([
      insertUpload(
        env,
        roster,
        region,
        `followup ${version}`,
        [],
        pick(found.raids),
        pick(found.gear),
      ),
      // unless an export pushed it back meanwhile
      ...done.map((row) =>
        env.DB.prepare("DELETE FROM pending WHERE char = ? AND due = ?").bind(
          row.char,
          row.due,
        ),
      ),
    ]);
  }
}

// The character's recent logs, reduced to what does not identify it, or why there are none.
async function fetchRaids(region, name, env) {
  try {
    if (!(await allow(env, "bible"))) return "rate limited";
    const upstream = await fetch(
      `${BIBLE_URL}/character/${region}/${encodeURIComponent(name)}/logs/__data.json`,
      { headers: UWUOWO_HEADERS },
    );
    if (!upstream.ok) return `error ${upstream.status}`;
    const page = (await upstream.json()).nodes
      .map((node) => (node?.type === "data" ? unflatten(node.data) : null))
      .find((data) => data && "logs" in data);
    if (!page) return "not found";
    if (!page.logsEnabled || !page.isPublic) return "private";
    return page.logs.map((log) => ({
      boss: log.boss,
      difficulty: log.difficulty,
      isBus: log.isBus,
      gearScore: Math.floor(log.gearScore),
      class: log.class,
      week: RESET + Math.floor((log.timestamp - RESET) / WEEK_MS) * WEEK_MS,
    }));
  } catch (e) {
    return `error ${e.message}`;
  }
}

// The character's gear levels in each loadout lostark.bible keeps (one per kind of content last
// entered: raid, chaos dungeon), times to the hour, or why there are none.
async function fetchGear(region, name, env) {
  try {
    if (!(await allow(env, "bible"))) return "rate limited";
    const upstream = await fetch(
      `${BIBLE_URL}/character/${region}/${encodeURIComponent(name)}/__data.json`,
      { headers: UWUOWO_HEADERS },
    );
    if (!upstream.ok) return `error ${upstream.status}`;
    const nodes = (await upstream.json()).nodes.map((node) =>
      node?.type === "data" ? unflatten(node.data) : null,
    );
    const header = nodes.find((data) => data?.header)?.header;
    const loadouts = nodes.find((data) => data && "loadouts" in data)?.loadouts;
    if (!header || !loadouts?.length) return "not found";
    return {
      ilvl: header.ilvl,
      refreshed: to_hour(header.lastRefreshTime),
      loadouts: loadouts.map((loadout) => ({
        kind: loadout.classification,
        updated: to_hour(loadout.lastUpdated),
        ilvl: loadout.itemLevel,
        items: loadout.items
          .filter((item) => item.data && "honing" in item.data)
          .map((item) => ({
            slot: item.slot,
            id: item.id,
            honing: item.data.honing,
            adv: item.data.advancedHoning,
          })),
      })),
    };
  } catch (e) {
    return `error ${e.message}`;
  }
}

const to_hour = (ms) => Math.floor(ms / HOUR_MS) * HOUR_MS;

// cache: seconds Workers Cache keeps the response, 0 for none; errors are never cached
function reply(body, status, type = "text/plain", cache = status === 200 ? CACHE_S : 0) {
  return corsResponse(
    new Response(body, {
      status,
      headers: {
        "Content-Type": type,
        "Cache-Control": cache ? `public, max-age=${cache}` : "no-store",
      },
    }),
  );
}

function corsResponse(response, status) {
  if (response === null) {
    return new Response(null, {
      status: status ?? 204,
      headers: corsHeaders(),
    });
  }
  const headers = new Headers(response.headers);
  for (const [k, v] of Object.entries(corsHeaders())) {
    headers.set(k, v);
  }
  return new Response(response.body, {
    status: response.status,
    statusText: response.statusText,
    headers,
  });
}

function corsHeaders() {
  return {
    "Access-Control-Allow-Origin": "*",
    "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
    "Access-Control-Allow-Headers": "Content-Type",
  };
}
