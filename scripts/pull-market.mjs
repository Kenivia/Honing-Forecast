// Downloads what the market agents uploaded (relay files/<machine>/, kept 7 days there) and is not here yet:
//   raw/    server answers as received, market_* and lobbies_* -> ignored/market/raw/<machine>/ (lobby_merge decodes the
//           lobbies)
//   passes/ market passes as the site got them -> ignored/market/passes/<machine>/ (older ones: ignored/market/scans)
// Not the screenshots. `node scripts/pull-market.mjs`
import fs from "node:fs";
import path from "node:path";

const admin = JSON.parse(fs.readFileSync("ignored/market/relay_admin.json", "utf8"));
// the zone's WAF refuses requests without a browser-like or named user agent
const headers = { authorization: `Bearer ${admin.token}`, "user-agent": "hf-pull-market" };

async function get(p) {
  const r = await fetch(`${admin.url}${p}`, { headers });
  if (!r.ok) throw new Error(`${p}: ${r.status} ${await r.text()}`);
  return r;
}

const count = { raw: 0, passes: 0 };
for (let cursor = null; ;) {
  const q = cursor ? `&cursor=${encodeURIComponent(cursor)}` : "";
  const page = await (await get(`/files?prefix=files/${q}`)).json();
  for (const { key } of page.files) {
    // market/ and lobbies/: raw/ before 2026-12-14
    const m = key.match(/^files\/([^/]+)\/(raw|market|lobbies|passes)\/([\w-]+(\.\w+)+)$/);
    if (!m) continue;
    const kind = m[2] === "passes" ? "passes" : "raw";
    const file = path.join("ignored/market", kind, m[1], m[3]);
    if (fs.existsSync(file)) continue;
    fs.mkdirSync(path.dirname(file), { recursive: true });
    const r = await get(`/files/${key.split("/").map(encodeURIComponent).join("/")}`);
    // whole or not at all: a file here is never downloaded again
    fs.writeFileSync(`${file}.part`, Buffer.from(await r.arrayBuffer()));
    fs.renameSync(`${file}.part`, file);
    count[kind]++;
  }
  if (!page.cursor) break;
  cursor = page.cursor;
}
console.log(`new: ${count.raw} raw files, ${count.passes} passes`);
