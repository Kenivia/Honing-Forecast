// Downloads the lobby monitor's uploads (relay files/<machine>/lobbies/, kept 7 days there) into
// ignored/market/lobbies/files/<machine>/, and the raw market answers (files/<machine>/market/) into its market/.
// Compressed ones (.sqlite.zst: seen, profile, raw bodies; market: raw answers) are only kept;
// older .sqlite ones are merged into ignored/market/lobbies/lobbies_<region>.sqlite (its tables with a machine
// column; `imported` lists the merged files). `node scripts/pull-lobby.mjs`
import fs from "node:fs";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";

const admin = JSON.parse(fs.readFileSync("ignored/market/relay_admin.json", "utf8"));
// the zone's WAF refuses requests without a browser-like or named user agent
const headers = { authorization: `Bearer ${admin.token}`, "user-agent": "hf-pull-lobby" };
const out = "ignored/market/lobbies";
fs.mkdirSync(out, { recursive: true });
const TABLES = ["seen", "profile", "piece", "gem", "stone", "undecoded"];

async function get(p) {
  const r = await fetch(`${admin.url}${p}`, { headers });
  if (!r.ok) throw new Error(`${p}: ${r.status} ${await r.text()}`);
  return r;
}

const keys = [];
for (let cursor = null; ;) {
  const q = `/files?prefix=files/${cursor ? `&cursor=${encodeURIComponent(cursor)}` : ""}`;
  const page = await (await get(q)).json();
  keys.push(...page.files.map((f) => f.key));
  if (!page.cursor) break;
  cursor = page.cursor;
}

const dbs = {};
const db = (region) => {
  if (!dbs[region]) {
    dbs[region] = new DatabaseSync(path.join(out, `lobbies_${region}.sqlite`));
    dbs[region].exec("create table if not exists imported (file text primary key, at integer)");
  }
  return dbs[region];
};

let merged = 0, downloaded = 0;
for (const key of keys) {
  const z =
    key.match(/^files\/([^/]+)\/lobbies\/(lobbies_[A-Z]+_[\d-]+\.sqlite\.zst)$/) ??
    key.match(/^files\/([^/]+)\/(market\/market_[A-Z]+_[\d-]+\.sqlite\.zst)$/);
  if (z) {
    const file = path.join(out, "files", z[1], z[2]);
    if (fs.existsSync(file)) continue;
    fs.mkdirSync(path.dirname(file), { recursive: true });
    const r = await get(`/files/${key.split("/").map(encodeURIComponent).join("/")}`);
    fs.writeFileSync(file, Buffer.from(await r.arrayBuffer()));
    downloaded++;
    continue;
  }
  const m = key.match(/^files\/([^/]+)\/lobbies\/(lobbies_([A-Z]+)_[\d-]+\.sqlite)$/);
  if (!m) continue;
  const [, machine, name, region] = m;
  const file = path.join(out, "files", machine, name);
  const d = db(region);
  if (d.prepare("select 1 from imported where file = ?").get(`${machine}/${name}`)) continue;
  if (!fs.existsSync(file)) {
    fs.mkdirSync(path.dirname(file), { recursive: true });
    const r = await get(`/files/${key.split("/").map(encodeURIComponent).join("/")}`);
    fs.writeFileSync(file, Buffer.from(await r.arrayBuffer()));
  }
  d.exec(`attach '${file.replaceAll("'", "''")}' as x`);
  d.exec("begin");
  for (const t of TABLES) {
    d.exec(`create table if not exists ${t} as select '' as machine, * from x.${t} where 0`);
    // by name: newer uploads may have columns older ones lack (profile.roster)
    const cols = d.prepare(`select name from pragma_table_info('${t}', 'x')`).all().map((c) => c.name);
    const have = new Set(d.prepare(`select name from pragma_table_info('${t}', 'main')`).all().map((c) => c.name));
    for (const c of cols) if (!have.has(c)) d.exec(`alter table ${t} add column ${c}`);
    d.prepare(`insert into ${t} (machine, ${cols.join(", ")}) select ?, ${cols.join(", ")} from x.${t}`).run(machine);
  }
  d.prepare("insert into imported values (?, ?)").run(`${machine}/${name}`, Date.now());
  d.exec("commit");
  d.exec("detach x");
  merged++;
  console.log(`merged ${machine}/${name}`);
}
console.log(`${downloaded} compressed file(s) downloaded`);
console.log(`${merged} new file(s); ${Object.keys(dbs).length ? Object.keys(dbs).map((r) => `${out}/lobbies_${r}.sqlite`).join(", ") : "nothing new"}`);
