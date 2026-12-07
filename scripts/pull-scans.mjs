// Downloads every market scanner pass from D1 hf-market `passes` into ignored/market/scans/, then deletes them; ids are
// never reused, so dedupe by id across files. `node scripts/pull-scans.mjs [--keep] [--local] [--legacy]` (d1-pull.mjs).
// --legacy: hf-analytics `market_scans` instead, the table before 2026-12 (all rows, for the last pull before dropping it).
import { pull } from "./d1-pull.mjs";

const legacy = process.argv.includes("--legacy");
pull({
  db: legacy ? "hf-analytics" : "hf-market",
  table: legacy ? "market_scans" : "passes",
  dir: "ignored/market/scans",
  prefix: "scans",
  parse: ({ body, ...row }) => ({ ...row, scan: JSON.parse(body) }),
});
