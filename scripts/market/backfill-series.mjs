// Fills hf-market's series (and latest, mari, shop, stats) from the data kept before them: the scanner passes (pull files in
// ignored/market/scans plus hf-analytics market_scans), the collector's hourly / daily rows and hf-analytics mari /
// market_latest. Reads are always remote; writes go to remote hf-market, or the local one with --local.
//
// Incremental: ignored/market/series-backfill[-local].json keeps how far it got (the last pass id, the first hour not
// taken). Run it once before the deploy, and again with --final right after it: the old tables get nothing new after the
// deploy, so --final takes every hour left and nothing is lost or taken twice. Daily rows are taken again from 15 days
// back each run (the sources fill days in late); repeats are dropped when read and when a month is packed.
// Months over (as the close job decides) are written packed when new, records for an already packed month are dropped.
// `node scripts/market/backfill-series.mjs [--local] [--final] [--dry]` (--dry: writes the SQL files only).
import fs from "node:fs";
import { d1 } from "../d1-pull.mjs";
import { KR_SLUGS } from "../../cloudflare/kr.js";
import { DAY, GEM, gzip, KR, LOA, MATERIAL, monthOf, passRecords, record, tidy, width } from "../../cloudflare/series.js";

const local = process.argv.includes("--local");
const final = process.argv.includes("--final");
const dry = process.argv.includes("--dry");
const target = local ? "--local" : "--remote";
const STATE = `ignored/market/series-backfill${local ? "-local" : ""}.json`;
const SQL_DIR = "ignored/market/backfill-sql";
const DAY_MS = 86400_000;
// a statement must stay under D1's 100 KB: blobs go in hex, this many bytes a statement
const CHUNK = 40_000;
const PAGE = 40;
// SQL per file run by wrangler
const FILE_BYTES = 4_000_000;

const old = (sql, db) => d1(sql, db, "--remote");
const now = Date.now();
const iso = (ms) => new Date(ms).toISOString();
const state = fs.existsSync(STATE) ? JSON.parse(fs.readFileSync(STATE, "utf8")) : { pass: 0, hour: "", day: "", passDay: {} };
const hourEnd = final ? "9999" : iso(now).slice(0, 13);
const dayFrom = state.day ? iso(Date.parse(state.day) - 15 * DAY_MS).slice(0, 10) : "";
const closed = monthOf((now - 15 * DAY_MS) / 1000);
console.log(`from pass ${state.pass}, hour ${state.hour || "start"}, day ${dayFrom || "start"}; to hour ${hourEnd}`);

// ---- records, as flat arrays per region, key and month
const groups = {};
let count = 0;
const add = (region, { key, rec }) => {
  count++;
  const g = (groups[`${region}|${key}|${monthOf(rec[0])}`] ??= []);
  for (const v of rec) g.push(v);
};

// scanner passes: pull files, then the rows still in D1
const passes = new Map();
for (const f of fs.readdirSync("ignored/market/scans")) {
  for (const row of JSON.parse(fs.readFileSync(`ignored/market/scans/${f}`, "utf8"))) passes.set(row.id, row.scan);
}
const fileMax = Math.max(0, ...passes.keys());
for (let last = Math.max(fileMax, state.pass); ; ) {
  const page = old(`SELECT id, body FROM market_scans WHERE id > ${last} ORDER BY id LIMIT 20`, "hf-analytics");
  if (!page.length) break;
  for (const r of page) passes.set(r.id, JSON.parse(r.body));
  last = page.at(-1).id;
}
const newPasses = [...passes].filter(([id]) => id > state.pass).sort((a, b) => a[0] - b[0]);
const newest = {};
const shops = [];
for (const [id, scan] of newPasses) {
  const day = scan.started.slice(0, 10);
  for (const r of passRecords(scan, state.passDay[scan.region] !== day)) add(scan.region, r);
  state.passDay[scan.region] = day;
  state.pass = id;
  newest[scan.region] = scan;
  if (scan.sections?.shop?.products) shops.push(scan);
}
console.log(`${newPasses.length} passes`);

// the collector's rows
const krKey = (id) => `material/${KR_SLUGS[id] ?? `kr-${id}`}`;
const krDay = (date) => Date.parse(`${date}T00:00:00+09:00`) / 1000;
function rows(table, col, since) {
  const out = [];
  for (let n = 0; ; n += PAGE) {
    const page = old(
      `SELECT source, region, grp, ${col} AS period, body FROM ${table} WHERE ${col} >= '${since}' AND source IN ('loa', 'kr', 'bible') ORDER BY source, region, grp, ${col} LIMIT ${PAGE} OFFSET ${n}`,
      "hf-market",
    );
    out.push(...page);
    if (page.length < PAGE) break;
  }
  console.log(`${out.length} ${table} rows`);
  return out;
}
const krPrices = {};
for (const row of rows("hourly", "day", state.hour.slice(0, 10))) {
  const start = Date.parse(`${row.period}T00:00:00Z`) / 1000;
  // per key and hour: {field: value}
  const sets = {};
  for (const [k, values] of Object.entries(JSON.parse(row.body))) {
    values.forEach((v, h) => {
      const hour = `${row.period}T${String(h).padStart(2, "0")}`;
      if (v === null || hour < state.hour || hour >= hourEnd) return;
      let key, field;
      if (row.source === "loa") [key, field] = [`material/${k}`, MATERIAL.depth];
      else if (k.startsWith("gem/")) {
        const [, name, m] = k.split("/");
        [key, field] = [`gem/${name}`, m === "lowest" ? GEM.rows : GEM.listings];
      } else {
        const [id, m] = k.split("/");
        [key, field] = [krKey(id), m === "min" ? MATERIAL.depth : MATERIAL.recent];
        if (m === "min" && KR_SLUGS[id] && !(krPrices[KR_SLUGS[id]]?.[1] > hour)) krPrices[KR_SLUGS[id]] = [v, `${hour}:00:00.000Z`];
      }
      ((sets[key] ??= {})[h] ??= {})[field] = v;
    });
  }
  const tag = row.source === "loa" ? LOA : KR;
  for (const [key, hours] of Object.entries(sets))
    for (const [h, set] of Object.entries(hours)) add(row.region, record(key, start + h * 3600, tag, set));
}
const stats = {};
for (const row of rows("daily", "month", dayFrom.slice(0, 7))) {
  const sets = {};
  for (const [k, values] of Object.entries(JSON.parse(row.body))) {
    values.forEach((v, d) => {
      const day = `${row.period}-${String(d + 1).padStart(2, "0")}`;
      if (v === null || day < dayFrom) return;
      if (row.source === "bible") return ((stats[day] ??= {})[k] = v);
      const i = k.lastIndexOf("/");
      const [item, m] = [k.slice(0, i), k.slice(i + 1)];
      const key = row.source === "loa" ? `material/${item}` : krKey(item);
      ((sets[key] ??= {})[day] ??= {})[MATERIAL[m === "count" ? "trades" : m]] = v;
    });
  }
  for (const [key, days] of Object.entries(sets))
    for (const [day, set] of Object.entries(days))
      add(row.region, record(key, row.source === "loa" ? Date.parse(day) / 1000 : krDay(day), row.source === "loa" ? LOA | DAY : KR | DAY, set));
}
console.log(`${count} records`);

// ---- SQL
const files = [];
let sql = [];
let size = 0;
// a file ends only between rows, so a failed file never leaves a row half written
const emit = (s, more = false) => {
  sql.push(s);
  size += s.length;
  if (!more && size > FILE_BYTES) flush();
};
function flush() {
  if (!sql.length) return;
  fs.mkdirSync(SQL_DIR, { recursive: true });
  const f = `${SQL_DIR}/${String(files.length).padStart(4, "0")}.sql`;
  fs.writeFileSync(f, sql.join("\n") + "\n");
  files.push(f);
  sql = [];
  size = 0;
}
const q = (v) => (v === null || v === undefined ? "NULL" : `'${String(v).replace(/'/g, "''")}'`);
const hex = (b) => `X'${Buffer.from(b.buffer, b.byteOffset, b.byteLength).toString("hex")}'`;
fs.rmSync(SQL_DIR, { recursive: true, force: true });

// items first, then the series rows naming theirs by key: the files need no ids, so --dry writes what a run would
const keys = [...new Set(Object.keys(groups).map((g) => g.split("|")[1]))];
for (let i = 0; i < keys.length; i += 500)
  emit(`INSERT INTO items (key) VALUES ${keys.slice(i, i + 500).map((k) => `(${q(k)})`).join(", ")} ON CONFLICT (key) DO NOTHING;`);
const have = {};
for (const r of d1("SELECT region, key, month, packed FROM series JOIN items ON items.id = series.item", "hf-market", target))
  have[`${r.region}|${r.key}|${r.month}`] = r.packed;

let packedNew = 0;
let appended = 0;
let dropped = 0;
for (const [g, vals] of Object.entries(groups)) {
  const [region, key, month] = g.split("|");
  const item = `(SELECT id FROM items WHERE key = ${q(key)})`;
  const where = `region = ${q(region)} AND item = ${item} AND month = ${q(month)}`;
  let bytes = tidy(new Uint8Array(new Int32Array(vals).buffer), width(key));
  if (have[g] === 1) {
    dropped++;
    continue;
  }
  const pack = month < closed && have[g] === undefined;
  if (pack) bytes = await gzip(bytes);
  for (let o = 0; o < bytes.length; o += CHUNK) {
    const chunk = bytes.subarray(o, o + CHUNK);
    const more = o + CHUNK < bytes.length;
    if (o === 0)
      emit(
        `INSERT INTO series (region, item, month, packed, updated, body) VALUES (${q(region)}, ${item}, ${q(month)}, ${pack ? 1 : 0}, ${now}, ${hex(chunk)}) ` +
          `ON CONFLICT (region, item, month) DO UPDATE SET body = CAST(series.body || excluded.body AS BLOB), updated = excluded.updated WHERE series.packed = 0;`,
        more,
      );
    else emit(`UPDATE series SET body = CAST(body || ${hex(chunk)} AS BLOB), updated = ${now} WHERE ${where};`, more);
  }
  pack ? packedNew++ : appended++;
}
console.log(`${packedNew} months written packed, ${appended} appended to, ${dropped} dropped (already packed)`);

// latest, mari, shop, stats: what the old tables hold, without overwriting anything the new Worker wrote
const latest = (region, kind, at, body, patch) =>
  emit(
    `INSERT INTO latest (region, kind, at, body) VALUES (${q(region)}, ${q(kind)}, ${q(at)}, ${q(JSON.stringify(body))}) ON CONFLICT (region, kind) DO ` +
      (patch ? `UPDATE SET at = MAX(latest.at, excluded.at), body = json_patch(excluded.body, latest.body);` : `UPDATE SET at = excluded.at, body = excluded.body WHERE excluded.at > latest.at;`),
  );
for (const r of old("SELECT region, body FROM market_latest", "hf-analytics")) latest(r.region, "prices", newest[r.region]?.started ?? "", JSON.parse(r.body), true);
if (Object.keys(krPrices).length) latest("kr", "prices", iso(now), krPrices, true);
for (const [region, scan] of Object.entries(newest)) {
  if (scan.sections?.gem?.length) latest(region, "gems", scan.started, scan.sections.gem, false);
  if (scan.sections?.exchange?.at) latest(region, "exchange", scan.sections.exchange.at, scan.sections.exchange, false);
}
for (const r of old("SELECT start, body FROM mari", "hf-analytics")) emit(`INSERT INTO mari (start, body) VALUES (${q(r.start)}, ${q(r.body)}) ON CONFLICT (start) DO NOTHING;`);
for (const scan of shops) {
  const body = q(JSON.stringify(scan.sections.shop.products));
  emit(
    `INSERT INTO shop (at, region, body) SELECT ${q(scan.sections.shop.at)}, ${q(scan.region)}, ${body} WHERE ${body} IS NOT (SELECT body FROM shop ORDER BY at DESC LIMIT 1) ON CONFLICT (at) DO NOTHING;`,
  );
}
for (const [day, body] of Object.entries(stats))
  emit(`INSERT INTO stats (day, body) VALUES (${q(day)}, ${q(JSON.stringify(body))}) ON CONFLICT (day) DO UPDATE SET body = excluded.body;`);
flush();

console.log(`${files.length} SQL files in ${SQL_DIR}`);
if (dry) process.exit(0);
for (const f of files) {
  d1({ file: f }, "hf-market", target);
  console.log(`ran ${f}`);
}
state.hour = hourEnd;
state.day = iso(now).slice(0, 10);
fs.writeFileSync(STATE, JSON.stringify(state, null, 2));
console.log(`done; state in ${STATE}`);
