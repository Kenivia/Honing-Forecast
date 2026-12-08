import { allow, reply } from "./http.js";
import {
  itemIds,
  monthOf,
  passRecords,
  slug,
  todayWrites,
  unhex,
} from "./series.js";

// Market data for the site, from D1 hf-market (format: series.js; written by collect.js and the scanner's passes here).

const MARKET_URL =
  "https://marketdata-api.yrzhao1068589.workers.dev/v1/prices/latest";
// one market scanner pass (crates/market); a full one is about 100 KB
const MAX_SCAN = 1_000_000;
// Royal Crystals the currency exchange takes for 100 Crystals' worth of gold
const ROYAL_PER_100_CRYSTALS = 238;
// seconds Workers Cache keeps a packed series month (it never changes) and the current one
const PACKED_S = 30 * 86400;
const OPEN_S = 300;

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

// where latest "prices" comes from in regions loa-buddy does not cover; elsewhere our scanner ("hf")
const OWN_SOURCE = { kr: "kr", ru: "lostark.pro" };

// The newest price of each item, from loa-buddy or the scanner's lowest listings (latest "prices"):
// [{item_slug, price, timestamp (s), source: "loa-buddy" | "hf" | "kr" | "lostark.pro"}]. Either source alone is enough.
// KR has no live source: the collector's hourly lowest listings (kr-market). RU: lostark.pro's table, seeded once.
export async function handlePrices(region, items, env) {
  const wanted = new Set(items.split(","));
  const [loa, ours] = await Promise.allSettled([
    (async () => {
      if (OWN_SOURCE[region]) return [];
      if (!(await allow(env, "market"))) throw new Error("Rate limited");
      const upstream = await fetchMarket(region, items);
      if (!upstream.ok) throw new Error(`Upstream error: ${upstream.status}`);
      return await upstream.json();
    })(),
    env.MARKET.prepare(
      `SELECT body FROM latest WHERE region = ? AND kind = 'prices'`,
    )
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
      best[slug] = {
        item_slug: slug,
        price,
        timestamp,
        source: OWN_SOURCE[region] ?? "hf",
      };
    }
  }
  return reply(JSON.stringify(Object.values(best)), 200, "application/json");
}

// One market scanner pass, kept whole in passes (pulled daily); its records appended to the region's today row; its
// materials' lowest listings, gem searches and exchange into latest; Mari and the shop's products. One batch. Only the
// scanner's token may post. Passes are sent oldest first, so a later pass's prices win.
export async function handleScan(request, env) {
  if (!(await authorized(request, env))) return reply("Unauthorized", 401);
  const body = await request.text();
  if (body.length > MAX_SCAN) return reply("Too large", 413);
  const scan = JSON.parse(body);
  const region = scan.region;
  if (typeof region !== "string" || typeof scan.started !== "string") {
    return reply("Bad scan", 400);
  }
  const db = env.MARKET;
  const [old, prev] = await db.batch([
    db
      .prepare(`SELECT id FROM passes WHERE region = ? AND started = ?`)
      .bind(region, scan.started),
    db
      .prepare(`SELECT at FROM latest WHERE region = ? AND kind = 'prices'`)
      .bind(region),
  ]);
  // a retry of a pass already stored
  if (old.results[0])
    return reply(`stored before as ${old.results[0].id}`, 200, "text/plain", 0);

  // the first pass of a UTC day also brings its materials' daily averages
  const withDays =
    prev.results[0]?.at?.slice(0, 10) !== scan.started.slice(0, 10);
  const records = passRecords(scan, withDays);
  const now = Date.now();
  const ids = records.length
    ? await itemIds(
        db,
        records.map((r) => r.key),
      )
    : {};
  const writes = [
    db
      .prepare(
        `INSERT INTO passes (region, started, finished, received, body) VALUES (?, ?, ?, ?, ?)`,
      )
      .bind(region, scan.started, scan.finished ?? null, now, body),
    ...todayWrites(db, "scan", { [region]: records }, ids, now),
  ];
  const sections = scan.sections ?? {};
  const prices = {};
  for (const m of sections.material ?? []) {
    const price = m.depth?.[0]?.[0];
    if (price !== undefined && m.at) prices[slug(m.name)] = [price, m.at];
  }
  writes.push(
    db
      .prepare(
        `INSERT INTO latest (region, kind, at, body) VALUES (?, 'prices', ?, ?)
         ON CONFLICT (region, kind) DO UPDATE SET at = excluded.at, body = json_patch(latest.body, excluded.body)`,
      )
      .bind(region, scan.started, JSON.stringify(prices)),
  );
  const replace = (kind, at, value) =>
    db
      .prepare(
        `INSERT INTO latest (region, kind, at, body) VALUES (?, ?, ?, ?)
         ON CONFLICT (region, kind) DO UPDATE SET at = excluded.at, body = excluded.body WHERE excluded.at > latest.at`,
      )
      .bind(region, kind, at, JSON.stringify(value));
  if (sections.gem?.length)
    writes.push(replace("gems", scan.started, sections.gem));
  if (sections.exchange?.at)
    writes.push(replace("exchange", sections.exchange.at, sections.exchange));
  writes.push(...shopWrites(region, sections, db));
  const [inserted] = await db.batch(writes);
  return reply(`stored as ${inserted.meta.last_row_id}`, 200, "text/plain", 0);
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

// Mari's periods (upserted), and the shop's products when they differ from the newest kept.
function shopWrites(region, sections, db) {
  const writes = (sections.mari?.periods ?? []).map(({ start, deals }) =>
    db
      .prepare(
        `INSERT INTO mari (start, body) VALUES (?, ?) ON CONFLICT (start) DO UPDATE SET body = excluded.body`,
      )
      .bind(start, JSON.stringify(deals)),
  );
  const shop = sections.shop;
  if (shop?.at && shop.products) {
    writes.push(
      db
        .prepare(
          `INSERT INTO shop (at, region, body) SELECT ?1, ?2, ?3
           WHERE ?3 IS NOT (SELECT body FROM shop ORDER BY at DESC LIMIT 1) ON CONFLICT (at) DO NOTHING`,
        )
        .bind(shop.at, region, JSON.stringify(shop.products)),
    );
  }
  return writes;
}

// The newest pass's gem searches: {at (the pass started), searches: [...]}, 404 when none. KR has no passes: the
// collector's hourly lowest buy-now of each T4 gem (kr-gems, in latest prices as gem/lv-<level>-<kind>), as searches.
export async function handleGems(region, env) {
  if (region === "kr") {
    const row = await env.MARKET.prepare(`SELECT at, body FROM latest WHERE region = 'kr' AND kind = 'prices'`).first();
    const searches = Object.entries(JSON.parse(row?.body ?? "{}")).flatMap(([key, [price, at]]) => {
      const m = key.match(/^gem\/lv-(\d+)-(doomfire|blazing)$/);
      return m ? [{ at, item: m[2], gem_level: +m[1], rows: [{ buy_now: price }] }] : [];
    });
    if (!searches.length) return reply("No gems", 404);
    return reply(JSON.stringify({ at: row.at, searches }), 200, "application/json");
  }
  const row = await env.MARKET.prepare(
    `SELECT at, body FROM latest WHERE region = ? AND kind = 'gems'`,
  )
    .bind(region)
    .first();
  if (!row) return reply("No gems", 404);
  return reply(
    `{"at":${JSON.stringify(row.at)},"searches":${row.body}}`,
    200,
    "application/json",
  );
}

// Every series kept: {region: {key: first month}}. Items seen only today are not listed yet.
export async function handleSeriesIndex(env) {
  const { results } = await env.MARKET.prepare(
    `SELECT s.region, i.key, MIN(s.month) AS first FROM series s JOIN items i ON i.id = s.item GROUP BY s.region, s.item`,
  ).all();
  const out = {};
  for (const r of results) (out[r.region] ??= {})[r.key] = r.first;
  return reply(JSON.stringify(out), 200, "application/json", 3600);
}

// One item's month in one region: a byte 1 then the gzipped records once the month is packed, else a byte 0 then the raw
// records, its row's and those still waiting in today rows (unsorted, maybe repeated: series.js, tidy).
export async function handleSeries(region, month, key, env) {
  const db = env.MARKET;
  const item = await db
    .prepare(`SELECT id FROM items WHERE key = ?`)
    .bind(key)
    .first();
  if (!item) return reply("No such item", 404);
  const [row, today] = await db.batch([
    db
      .prepare(
        `SELECT packed, hex(body) AS h FROM series WHERE region = ? AND item = ? AND month = ?`,
      )
      .bind(region, item.id, month),
    db
      .prepare(`SELECT hex(body) AS h FROM today WHERE region = ?`)
      .bind(region),
  ]);
  const kept = row.results[0];
  const parts = kept ? [unhex(kept.h)] : [];
  if (!kept?.packed) {
    for (const t of today.results)
      parts.push(...pickToday(unhex(t.h), item.id, month));
  }
  const out = new Uint8Array(1 + parts.reduce((n, p) => n + p.byteLength, 0));
  out[0] = kept?.packed ? 1 : 0;
  let o = 1;
  for (const p of parts) {
    out.set(p, o);
    o += p.byteLength;
  }
  return reply(
    out,
    200,
    "application/octet-stream",
    kept?.packed ? PACKED_S : OPEN_S,
  );
}

// one item's records of one month in a today blob, as byte views
function pickToday(bytes, id, month) {
  const v = new Int32Array(
    bytes.buffer,
    bytes.byteOffset,
    bytes.byteLength >> 2,
  );
  const out = [];
  for (let o = 0; o < v.length; o += 2 + v[o + 1]) {
    if (v[o] === id && monthOf(v[o + 2]) === month)
      out.push(bytes.subarray((o + 2) * 4, (o + 2 + v[o + 1]) * 4));
  }
  return out;
}

// Every period of Mari's shop seen: {start: [{name, crystals, contents}]}, oldest first. Only periods read by packets
// (with contents, 2026-12-08 on); the GUI's older {name, quantity, crystals} are left out.
export async function handleMari(env) {
  const { results } = await env.MARKET.prepare(
    `SELECT start, body FROM mari WHERE body LIKE '%"contents"%' ORDER BY start`,
  ).all();
  const periods = results.map((r) => `${JSON.stringify(r.start)}:${r.body}`);
  return reply(`{${periods.join(",")}}`, 200, "application/json");
}

// The shop's products, with the gold 100 Crystals sell for at once (the exchange's highest purchase offer); Mari's
// deals are GET /mari. {gold_per_100_crystals, royal_per_100_crystals, at: {exchange, shop}, offers: [{source: "shop",
// name, price, currency: "blue" | "royal", left, limit, tab, contents: [{name, id, count, kind?, contents?,
// partial?}]}]}, names the game's titles, ids its Item ids (Money ids for currencies), kind "select" or "random".
export async function handleShop(region, env) {
  // the region's exchange; the products are the same everywhere, so the newest read of any region
  const db = env.MARKET;
  const [exchange, shop] = await db.batch([
    db
      .prepare(`SELECT body FROM latest WHERE region = ? AND kind = 'exchange'`)
      .bind(region),
    db.prepare(`SELECT at, body FROM shop ORDER BY at DESC LIMIT 1`),
  ]);
  const products = shop.results[0];
  const read = {
    exchange: exchange.results[0] && JSON.parse(exchange.results[0].body),
    shop: products && { at: products.at, products: JSON.parse(products.body) },
  };
  const offers = [];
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
      },
      offers,
    }),
    200,
    "application/json",
  );
}
