// Shared by the D1 pulls (pull-analytics, pull-scans): pages a table of hf-analytics up to its highest id into one
// JSON file, then deletes what was pulled. Flags: --keep skips the delete, --local reads `wrangler dev`'s database.
import { execFileSync } from "node:child_process";
import fs from "node:fs";

const PAGE = 100;
const keep = process.argv.includes("--keep");
const where = process.argv.includes("--local") ? "--local" : "--remote";

// a freshly refreshed OAuth token is sometimes refused (403) on its first call
export function d1(command) {
  for (let attempt = 1; ; attempt++) {
    try {
      return d1_once(command);
    } catch (e) {
      if (attempt === 3) throw e;
      console.log(`wrangler failed, retrying (${attempt})`);
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 3000);
    }
  }
}

function d1_once(command) {
  const out = execFileSync(
    process.execPath,
    [
      "node_modules/wrangler/bin/wrangler.js",
      "d1",
      "execute",
      "hf-analytics",
      where,
      "--json",
      "--config",
      "cloudflare/wrangler.toml",
      "--command",
      command,
    ],
    { encoding: "utf8", maxBuffer: 1 << 30 },
  );
  return JSON.parse(out)[0].results;
}

// `parse` turns a row as stored into what is written; `spare` is an SQL condition on rows left in D1 after the pull
export function pull({ table, dir, prefix, parse, spare }) {
  // rows arriving during the pull are left for the next one
  const cutoff = d1(`SELECT MAX(id) AS max FROM ${table}`)[0].max;
  if (cutoff === null) {
    console.log(`${table}: nothing to pull`);
    return;
  }
  const rows = [];
  for (let last = 0; ;) {
    const page = d1(
      `SELECT * FROM ${table} WHERE id > ${last} AND id <= ${cutoff} ORDER BY id LIMIT ${PAGE}`,
    );
    if (page.length === 0) break;
    rows.push(...page.map(parse));
    last = page.at(-1).id;
    console.log(`${rows.length} ${table}`);
  }
  fs.mkdirSync(dir, { recursive: true });
  const file = `${dir}/${prefix}-${new Date().toISOString().replace(/[:.]/g, "-")}.json`;
  fs.writeFileSync(file, JSON.stringify(rows));
  console.log(`written to ${file}`);
  if (!keep) {
    d1(`DELETE FROM ${table} WHERE id <= ${cutoff}${spare ? ` AND NOT (${spare})` : ""}`);
    console.log(`${table}: deleted up to id ${cutoff}`);
  }
}
