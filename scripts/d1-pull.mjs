// Shared by the D1 pulls (pull-analytics, pull-scans) and the series backfill: pages a table up to its highest id into one
// JSON file, then deletes what was pulled. Flags: --keep skips the delete, --local reads `wrangler dev`'s database.
import { execFileSync } from "node:child_process";
import fs from "node:fs";

const PAGE = 100;
const keep = process.argv.includes("--keep");
const where = process.argv.includes("--local") ? "--local" : "--remote";

// a freshly refreshed OAuth token is sometimes refused (403) on its first call. command: SQL, or {file} to run a file
// (never retried, a file may have run; its output is progress text, nothing returned)
export function d1(command, db = "hf-analytics", target = where) {
  if (command.file) return d1_once(command, db, target);
  for (let attempt = 1; ; attempt++) {
    try {
      return d1_once(command, db, target);
    } catch (e) {
      if (attempt === 3) throw e;
      console.log(`wrangler failed, retrying (${attempt})`);
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 3000);
    }
  }
}

function d1_once(command, db, target) {
  const out = execFileSync(
    process.execPath,
    [
      "node_modules/wrangler/bin/wrangler.js",
      "d1",
      "execute",
      db,
      target,
      "--json",
      "--config",
      "cloudflare/wrangler.toml",
      ...(command.file ? ["--file", command.file, "--yes"] : ["--command", command]),
    ],
    { encoding: "utf8", maxBuffer: 1 << 30 },
  );
  if (!command.file) return JSON.parse(out)[0].results;
}

// `parse` turns a row as stored into what is written; `only`: an SQL condition on the rows pulled (and deleted); `spare` is an SQL condition on rows left in D1 after the pull
export function pull({ db = "hf-analytics", table, dir, prefix, parse, only = "1", spare }) {
  const run = (command) => d1(command, db);
  // rows arriving during the pull are left for the next one
  const cutoff = run(`SELECT MAX(id) AS max FROM ${table} WHERE ${only}`)[0].max;
  if (cutoff === null) {
    console.log(`${table}: nothing to pull`);
    return;
  }
  const rows = [];
  for (let last = 0; ;) {
    const page = run(
      `SELECT * FROM ${table} WHERE id > ${last} AND id <= ${cutoff} AND (${only}) ORDER BY id LIMIT ${PAGE}`,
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
    run(`DELETE FROM ${table} WHERE id <= ${cutoff} AND (${only})${spare ? ` AND NOT (${spare})` : ""}`);
    console.log(`${table}: deleted up to id ${cutoff}`);
  }
}
