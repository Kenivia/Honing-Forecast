// One-off: RU prices from lostark.pro's /tools/honing table (hand-entered by its developer, read 2026-12-08), written to
// hf-market as latest "ru" "prices" and one series record per item (source LOSTARK_PRO, at the entry time). Not re-run:
// lostark.pro is only being watched (ignored/loa-pro-pulls). Prices rounded; their great-destiny-stone (12.1) taken
// as 5x too cheap. `node scripts/market/seed-ru.mjs [--local]`
import fs from "node:fs";
import { d1 } from "../d1-pull.mjs";
import { LOSTARK_PRO, MATERIAL, monthOf, record } from "../../cloudflare/series.js";

const target = process.argv.includes("--local") ? "--local" : "--remote";
const AT = "2026-11-30T17:32:44.717Z";
// loa-buddy slug: [price per bundle, entry time]
const PRICES = {
  "destiny-destruction-stone": [278, AT], // fateful-destruction-crystal, per 100
  "destiny-guardian-stone": [61, AT], // fateful-guardian-crystal, per 100
  "destiny-crystallized-destruction-stone": [1443, AT], // destiny-destruction-crystal, per 100
  "destiny-crystallized-guardian-stone": [313, AT], // destiny-guardian-crystal, per 100
  "destiny-leapstone": [13, AT], // destiny-stone
  "great-destiny-leapstone": [61, AT], // great-destiny-stone, 12.1 x 5
  "abidos-fusion-material": [121, AT], // avidorian-destiny-crystal
  "superior-abidos-fusion-material": [146, AT], // huge-avidorian-crystal
  "destiny-shard-pouch-l": [138, "2026-11-30T20:26:38.113Z"], // destiny-shard, per 3000
  "glaciers-breath": [266, AT], // t4-glacier-breath
  "lavas-breath": [438, AT], // t4-lava-breath
};

const q = (v) => `'${String(v).replace(/'/g, "''")}'`;
const hex = (b) => `X'${Buffer.from(b.buffer, b.byteOffset, b.byteLength).toString("hex")}'`;
const now = Date.now();
const sql = [];
sql.push(`INSERT INTO items (key) VALUES ${Object.keys(PRICES).map((s) => `(${q(`material/${s}`)})`).join(", ")} ON CONFLICT (key) DO NOTHING;`);
for (const [slug, [price, at]] of Object.entries(PRICES)) {
  const { key, rec } = record(`material/${slug}`, Date.parse(at) / 1000, LOSTARK_PRO, { [MATERIAL.depth]: price });
  sql.push(
    `INSERT INTO series (region, item, month, packed, updated, body) VALUES ('ru', (SELECT id FROM items WHERE key = ${q(key)}), ${q(monthOf(rec[0]))}, 0, ${now}, ${hex(new Int32Array(rec))}) ` +
      `ON CONFLICT (region, item, month) DO UPDATE SET body = CAST(series.body || excluded.body AS BLOB), updated = excluded.updated WHERE series.packed = 0;`,
  );
}
const newest = Object.values(PRICES).map(([, at]) => at).sort().at(-1);
sql.push(
  `INSERT INTO latest (region, kind, at, body) VALUES ('ru', 'prices', ${q(newest)}, ${q(JSON.stringify(PRICES))}) ` +
    `ON CONFLICT (region, kind) DO UPDATE SET at = excluded.at, body = excluded.body;`,
);

fs.mkdirSync("ignored/market", { recursive: true });
const file = "ignored/market/seed-ru.sql";
fs.writeFileSync(file, sql.join("\n"));
d1({ file }, "hf-market", target);
console.log(`seeded ${Object.keys(PRICES).length} RU prices (${target})`);
