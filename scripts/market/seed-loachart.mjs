// Fills KR history from before the collector with loachart.com's daily candles (volume = the official API's TradeCount), once:
// a file {item key: {name, last, rows: [{t, o, h, l, c, v}]}}, rows saved from the site's chart API in a browser, last the item's
// last whole day. `node scripts/market/seed-loachart.mjs <file> [--dry]` (--dry: writes the SQL file only). Safe to run again.
import fs from "node:fs";
import { d1 } from "../d1-pull.mjs";
import { DAY, GEM, gunzip, gzip, join, LOACHART, MATERIAL, monthOf, record, tidy, unhex, width } from "../../cloudflare/series.js";

// stones were sold per 10 before this day and per 100 after: older rows are scaled to per 100, the day itself is mixed
const PER_100 = "2025-06-11";
const STONES = ["material/destiny-destruction-stone", "material/destiny-guardian-stone"];
// zero volume while the item traded: loachart has none for these days
const NO_VOLUME = [["2023-08-03", "2023-08-31"], ["2024-09-25", "2024-10-15"], ["2024-12-19", "2024-12-25"]];

// its volumes start here
const VOLUME_FROM = "2023-02-20";

const groups = {};
for (const [item, { last, rows }] of Object.entries(JSON.parse(fs.readFileSync(process.argv[2], "utf8")))) {
  for (const { t, h, l, c, v } of rows) {
    // t: the KST date's midnight, as if UTC, in 100 s
    const date = new Date(t * 1e5).toISOString().slice(0, 10);
    if (date > last) continue;
    const stone = STONES.includes(item);
    const k = stone && date < PER_100 ? 10 : 1;
    const mixed = stone && date === PER_100;
    const missing = v === 0 && NO_VOLUME.some(([a, b]) => date >= a && date <= b);
    const set = item.startsWith("gem/")
      ? { [GEM.rows]: c }
      : {
          [MATERIAL.depth]: c * k,
          [MATERIAL.min]: mixed ? null : l * k,
          [MATERIAL.max]: mixed ? null : h * k,
          [MATERIAL.trades]: mixed || missing || date < VOLUME_FROM ? null : v / k,
        };
    const { key, rec } = record(item, Date.parse(`${date}T00:00:00+09:00`) / 1000, LOACHART | DAY, set);
    ((groups[key] ??= {})[monthOf(rec[0])] ??= []).push(new Int32Array(rec));
  }
}

const q = (v) => `'${String(v).replace(/'/g, "''")}'`;
const hex = (b) => `X'${Buffer.from(b.buffer, b.byteOffset, b.byteLength).toString("hex")}'`;
const keys = Object.keys(groups);
const have = {};
for (const r of d1(
  `SELECT i.key, s.month, s.packed, s.updated, CASE s.packed WHEN 1 THEN hex(s.body) END AS h FROM series s JOIN items i ON i.id = s.item WHERE s.region = 'kr' AND i.key IN (${keys.map(q).join(", ")})`,
  "hf-market",
  "--remote",
))
  have[`${r.key}|${r.month}`] = r;

const now = Date.now();
const open = new Date(now).toISOString().slice(0, 7);
const sql = [`INSERT INTO items (key) VALUES ${keys.map((k) => `(${q(k)})`).join(", ")} ON CONFLICT (key) DO NOTHING;`];
const n = { new: 0, merged: 0, appended: 0 };
for (const [key, months] of Object.entries(groups))
  for (const [month, recs] of Object.entries(months)) {
    const old = have[`${key}|${month}`];
    const item = `(SELECT id FROM items WHERE key = ${q(key)})`;
    if (!old && month !== open) {
      const body = await gzip(tidy(join(recs), width(key)));
      sql.push(`INSERT INTO series (region, item, month, packed, updated, body) VALUES ('kr', ${item}, ${q(month)}, 1, ${now}, ${hex(body)}) ON CONFLICT (region, item, month) DO NOTHING;`);
      n.new++;
    } else if (old?.packed) {
      const v = new Int32Array((await gunzip(unhex(old.h))).buffer);
      const body = await gzip(tidy(join([v, ...recs]), width(key)));
      sql.push(`UPDATE series SET body = ${hex(body)}, updated = ${now} WHERE region = 'kr' AND item = ${item} AND month = ${q(month)} AND packed = 1 AND updated = ${old.updated};`);
      n.merged++;
    } else {
      sql.push(
        `INSERT INTO series (region, item, month, packed, updated, body) VALUES ('kr', ${item}, ${q(month)}, 0, ${now}, ${hex(join(recs))}) ` +
          `ON CONFLICT (region, item, month) DO UPDATE SET body = CAST(series.body || excluded.body AS BLOB), updated = excluded.updated WHERE series.packed = 0;`,
      );
      n.appended++;
    }
  }
const file = "ignored/market/seed-loachart.sql";
fs.writeFileSync(file, sql.join("\n"));
console.log(`${keys.length} items, months: ${JSON.stringify(n)}, ${(fs.statSync(file).size / 1e6).toFixed(1)} MB in ${file}`);
if (!process.argv.includes("--dry")) {
  d1({ file }, "hf-market", "--remote");
  console.log("written");
}
