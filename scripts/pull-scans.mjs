// Downloads every market scanner pass from D1 (market_scans) into ignored/market/scans/, then deletes them, except
// each region's newest (GET /scans/latest/<region> serves it), which the next pull downloads again: dedupe by id.
// `node scripts/pull-scans.mjs [--keep] [--local]` (d1-pull.mjs).
import { pull } from "./d1-pull.mjs";

pull({
  table: "market_scans",
  dir: "ignored/market/scans",
  prefix: "scans",
  parse: ({ body, ...row }) => ({ ...row, scan: JSON.parse(body) }),
  spare: "id IN (SELECT MAX(id) FROM market_scans GROUP BY region)",
});
