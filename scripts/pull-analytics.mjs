// Downloads every analytics upload from D1 into research/income/scanner analytics/, then deletes what was
// downloaded. `node scripts/pull-analytics.mjs [--keep] [--local]` (d1-pull.mjs).
import { pull } from "./d1-pull.mjs";

pull({
  table: "uploads",
  dir: "research/income/scanner analytics",
  prefix: "uploads",
  parse: (row) => ({
    ...row,
    snapshots: JSON.parse(row.snapshots),
    gear: JSON.parse(row.gear ?? "null"),
    raids: JSON.parse(row.raids),
  }),
});
