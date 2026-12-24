// Market price series, shared by the Worker, the collector and the Node scripts (backfill, pulls).
// A record is int32 little-endian: [time (s), tag, ...fields], fields x10 (one decimal), -1 where missing.
// One D1 row per region, item and month (series); records of the current day wait in today rows as [item id, length, ...record].

export const SCANNER = 0;
export const LOA = 1;
export const KR = 2;
// RU prices typed in by lostark.pro's developer, seeded once (scripts/market/seed-ru.mjs)
export const LOSTARK_PRO = 3;
// KR daily candles of the lowest price with the official trade counts, seeded once (scripts/market/seed-loachart.mjs)
export const LOACHART = 4;
// tag flag: the record is a whole day, its time the day's start in the source's own timezone (KR: KST)
export const DAY = 256;
// fields per kind, after the 2 header values
export const FIELDS = { material: 16, gem: 31, exchange: 36 };
// material: 5 x (price, quantity) from the cheapest, then single values
export const MATERIAL = { depth: 0, available: 10, recent: 11, avg: 12, min: 13, max: 14, trades: 15 };
// gem: 10 x (buy_now, min_bid, seconds left) from the cheapest, then the listing count
export const GEM = { rows: 0, listings: 30 };
// exchange: 5 x crystal purchase (price, quantity), 5 x royal sale (price, quantity), 8 x recent (price, crystals)
export const EXCHANGE = { purchase: 0, royal: 10, recent: 20 };

const DAY_S = 86400;
const MAX = 2 ** 31 - 1;

export const kindOf = (key) => key.slice(0, key.indexOf("/"));
export const width = (key) => 2 + FIELDS[kindOf(key)];
export const monthOf = (time) => new Date(time * 1000).toISOString().slice(0, 7);

// loa-buddy's slug of an in-game name: "Artisan's Metallurgy: Level 1" -> "artisans-metallurgy-level-1"
export const slug = (name) =>
  name
    .toLowerCase()
    .replace(/'/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");

const int = (v) => (typeof v === "number" && Number.isFinite(v) && v >= 0 ? Math.min(MAX, Math.round(v * 10)) : -1);

// {key, rec}: rec a plain array, set {field index: value} (unscaled)
export function record(key, time, tag, set) {
  const rec = new Array(width(key)).fill(-1);
  rec[0] = Math.round(time);
  rec[1] = tag;
  for (const [i, v] of Object.entries(set)) rec[2 + +i] = int(v);
  return { key, rec };
}

const seconds = (left) => {
  if (!left) return null;
  let t = 0;
  for (const [, n, u] of left.matchAll(/(\d+)([dhm])/g)) t += +n * { d: 86400, h: 3600, m: 60 }[u];
  return t;
};

// A scanner pass's records. Its materials' five daily averages (complete UTC days before the pass) only when
// withDays: the first pass of a UTC day sends them, the others would repeat them.
export function passRecords(scan, withDays) {
  const out = [];
  const t = (at) => Date.parse(at) / 1000;
  const sec = scan.sections ?? {};
  const today = Math.floor(t(scan.started) / DAY_S) * DAY_S;
  for (const m of sec.material ?? []) {
    if (!m.at) continue;
    const key = `material/${slug(m.name)}`;
    const set = { [MATERIAL.available]: m.available, [MATERIAL.recent]: m.recent };
    (m.depth ?? []).slice(0, 5).forEach(([p, q], i) => Object.assign(set, { [2 * i]: p, [2 * i + 1]: q }));
    out.push(record(key, t(m.at), SCANNER, set));
    if (withDays)
      (m.history ?? []).forEach((avg, k) => avg != null && out.push(record(key, today - (k + 1) * DAY_S, SCANNER | DAY, { [MATERIAL.avg]: avg })));
  }
  for (const g of sec.gem ?? []) {
    if (g.gem_level == null || !g.at) continue;
    const set = {};
    g.rows.slice(0, 10).forEach((r, i) => Object.assign(set, { [3 * i]: r.buy_now, [3 * i + 1]: r.min_bid, [3 * i + 2]: seconds(r.time_left) }));
    out.push(record(`gem/lv-${g.gem_level}-${slug(g.item)}`, t(g.at), SCANNER, set));
  }
  const ex = sec.exchange;
  if (ex?.at) {
    const set = {};
    for (const [base, list, a, b] of [
      [EXCHANGE.purchase, ex.crystal_purchase?.slice(0, 5), "price", "quantity"],
      [EXCHANGE.royal, ex.royal_sale?.slice(0, 5), "price", "quantity"],
      [EXCHANGE.recent, ex.recent?.slice(0, 8), "price", "crystals"],
    ])
      (list ?? []).forEach((o, i) => Object.assign(set, { [base + 2 * i]: o[a], [base + 2 * i + 1]: o[b] }));
    out.push(record("exchange/crystal", t(ex.at), SCANNER, set));
  }
  return out;
}

// records [item id, rec] as one today blob
export function packToday(records) {
  const n = records.reduce((s, [, rec]) => s + 2 + rec.length, 0);
  const out = new Int32Array(n);
  let o = 0;
  for (const [id, rec] of records) {
    out[o] = id;
    out[o + 1] = rec.length;
    out.set(rec, o + 2);
    o += 2 + rec.length;
  }
  return new Uint8Array(out.buffer);
}

// a today blob as {item id: [Int32Array records]}
export function unpackToday(bytes) {
  const v = new Int32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength >> 2);
  const by = {};
  for (let o = 0; o < v.length; ) {
    const len = v[o + 1];
    (by[v[o]] ??= []).push(v.subarray(o + 2, o + 2 + len));
    o += 2 + len;
  }
  return by;
}

// records (Int32Arrays) as one blob
export function join(recs) {
  const out = new Int32Array(recs.reduce((s, r) => s + r.length, 0));
  let o = 0;
  for (const r of recs) {
    out.set(r, o);
    o += r.length;
  }
  return new Uint8Array(out.buffer);
}

// a series blob sorted by time, a later record of the same time and tag replacing an earlier one
export function tidy(bytes, w) {
  const v = new Int32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength >> 2);
  const last = new Map();
  for (let o = 0; o < v.length; o += w) last.set(`${v[o]}|${v[o + 1]}`, v.subarray(o, o + w));
  return join([...last.values()].sort((a, b) => a[0] - b[0] || a[1] - b[1]));
}

const stream = async (bytes, s) => new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(s)).arrayBuffer());
export const gzip = (bytes) => stream(bytes, new CompressionStream("gzip"));
export const gunzip = (bytes) => stream(bytes, new DecompressionStream("gzip"));

// D1 hands a BLOB to JS as an array of numbers, slow for large rows: blobs are read as hex(body)
export const unhex = (h) => (Uint8Array.fromHex ? Uint8Array.fromHex(h) : new Uint8Array(Buffer.from(h, "hex")));

export const utcDay = (ms) => new Date(ms).toISOString().slice(0, 10);

// {key: id} of item keys, new keys added
export async function itemIds(db, keys) {
  const list = JSON.stringify([...new Set(keys)]);
  const [, found] = await db.batch([
    db.prepare("INSERT INTO items (key) SELECT value FROM json_each(?) WHERE true ON CONFLICT (key) DO NOTHING").bind(list),
    db.prepare("SELECT id, key FROM items WHERE key IN (SELECT value FROM json_each(?))").bind(list),
  ]);
  return Object.fromEntries(found.results.map((r) => [r.key, r.id]));
}

// Blobs are appended with CAST: SQLite's || makes text, which D1 cuts at the first zero byte.
export const appendToday = (db, job, region, ms, bytes) =>
  db
    .prepare(
      `INSERT INTO today (job, region, day, body) VALUES (?, ?, ?, ?)
       ON CONFLICT (job, region, day) DO UPDATE SET body = CAST(today.body || excluded.body AS BLOB)`,
    )
    .bind(job, region, utcDay(ms), bytes);

export const appendSeries = (db, region, item, month, bytes, ms) =>
  db
    .prepare(
      `INSERT INTO series (region, item, month, packed, updated, body) VALUES (?, ?, ?, 0, ?, ?)
       ON CONFLICT (region, item, month) DO UPDATE SET body = CAST(series.body || excluded.body AS BLOB), updated = excluded.updated
       WHERE series.packed = 0`,
    )
    .bind(region, item, month, ms, bytes);

// records {key, rec} per region as today appends for one job; ids from itemIds
export function todayWrites(db, job, byRegion, ids, ms) {
  return Object.entries(byRegion)
    .filter(([, recs]) => recs.length)
    .map(([region, recs]) => appendToday(db, job, region, ms, packToday(recs.map((r) => [ids[r.key], r.rec]))));
}
