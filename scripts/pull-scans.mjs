// The old route of the market scanner's passes, until 2026-12-14 (now pull-market.mjs): downloads them from D1 hf-market
// `passes` into ignored/market/scans/, then deletes them; ids are
// never reused, so dedupe by id across files. `node scripts/pull-scans.mjs [--keep] [--local] [--legacy]` (d1-pull.mjs).
// --legacy: hf-analytics `market_scans` instead, the table before 2026-12 (all rows, for the last pull before dropping it).
import { pull } from "./d1-pull.mjs";

const legacy = process.argv.includes("--legacy");
pull({
  db: legacy ? "hf-analytics" : "hf-market",
  table: legacy ? "market_scans" : "passes",
  dir: "ignored/market/scans",
  prefix: "scans",
  // later rows only note that a pass came: the pass itself is in the relay's store (pull-market.mjs)
  only: "body IS NOT NULL",
  parse: ({ body, ...row }) => ({ ...row, scan: JSON.parse(body) }),
});
