// Runs the V14 -> current migration on the real V14 export in tests/V14 config.json (plain JSON,
// as the site's export writes it): it adds shop_settings and ignored_equivalents (V15), imports and loads with nothing from
// a fallback, turns auto_fetch into overwrite_manual_prices, and survives load, save, load again.
import fs from "node:fs";
import { check, differences, done, load_changes, section } from "./helpers";
import LZString from "lz-string";
import {
  export_config,
  import_config,
  load_roster_config,
  migrate_to_current,
  STORAGE_KEY,
  write_state,
} from "@/Stores/ConfigStorage";
import { to_saved } from "@/Stores/SavedConfig";
import { MATERIALS, PART2 } from "@/Utils/Constants";

const V14_KEY = "HF_CONFIG_V14_COMPRESSED";
const fixture = "tests/V14 config.json";
if (!fs.existsSync(fixture)) {
  console.log("  skipped: no tests/V14 config.json present");
  process.exit(0);
}
const show = (d: string[]) => d.slice(0, 10).join("; ");

section(fixture);
const text = fs.readFileSync(fixture, "utf8");
const v14 = JSON.parse(text);
check("is a V14 save", v14.version === 14);

const migrated = migrate_to_current(structuredClone(v14), 14);
const added = differences(migrated, v14).filter((p) => p !== ".version");
check(
  "adds only shop_settings and ignored_equivalents",
  added.every(
    (p) =>
      p.startsWith(".shop_settings") || p.startsWith(".ignored_equivalents"),
  ),
  show(added),
);

const { version: _v, ...expected } = migrated;
const imported = to_saved(import_config(text));
// KR characters load into Part 2, with the gear of before in part1
const before = structuredClone(imported);
for (const p of before.profiles)
  if (p.part1) Object.assign(p, p.part1, { part1: null, part2_ilevels: null });
check(
  "exactly the KR characters are in Part 2",
  imported.profiles.every(
    (p) => (p.tier === 2) === (imported.all_regions[p.roster_id] === "kr"),
  ),
);
// and their old stock converted
const kr = (roster_id: string) => imported.all_regions[roster_id] === "kr";
const kr_stock = [
  ...imported.profiles
    .filter((p) => kr(p.roster_id))
    .flatMap((p) => [p.bound_budgets, p.special_budget]),
  ...[imported.roster_mats_owned, imported.tradable_mats_owned].flatMap((x) =>
    Object.keys(x)
      .filter(kr)
      .map((id) => x[id]),
  ),
];
check(
  "no old materials on KR",
  kr_stock.every((column) =>
    Object.entries(column.values).every(
      ([label, n]) => n === 0 || MATERIALS[label].tiers.includes(PART2),
    ),
  ),
);
const converted = (p: string) => {
  const [, table, at, column] = p.split(".");
  return table === "profiles"
    ? kr(imported.profiles[+at].roster_id) &&
        ["bound_budgets", "special_budget"].includes(column)
    : /^(roster|tradable)_mats_owned$/.test(table) && kr(at);
};
const import_fell_back = differences(before, expected).filter(
  (p) => !load_changes(p) && !converted(p),
);
check(
  "imports as migrated, nothing from a fallback",
  import_fell_back.length === 0,
  show(import_fell_back),
);
check(
  "overwrite_manual_prices takes auto_fetch's value",
  imported.overwrite_manual_prices === v14.auto_fetch &&
    !("auto_fetch" in imported),
);
// a save with auto fetch on never kept typed prices of listed items, so nothing is stamped
if (v14.auto_fetch !== false)
  check(
    "no stamps with auto fetch on",
    Object.values(imported.manual_prices).every(
      (m) => Object.keys(m ?? {}).length === 0,
    ),
  );

localStorage.clear();
localStorage.setItem(V14_KEY, LZString.compressToUTF16(text));
const loaded = load_roster_config();
const once = to_saved(loaded);

check("V14 key consumed", localStorage.getItem(V14_KEY) === null);
check("profiles kept", loaded.profiles.length === v14.profiles.length);
check("snapshots kept", loaded.snapshots.length === v14.snapshots.length);
check(
  "loads the same as the import",
  JSON.stringify(once) === JSON.stringify(imported),
);
check(
  "export -> import is lossless",
  JSON.stringify(to_saved(import_config(export_config(loaded)))) ===
    JSON.stringify(once),
);

write_state({ roster_config: loaded });
const second = load_roster_config();
check(
  "second load is identical",
  JSON.stringify(to_saved(second)) === JSON.stringify(once),
);
write_state({ roster_config: second });
check(
  "third load is identical",
  JSON.stringify(to_saved(load_roster_config())) === JSON.stringify(once),
);
localStorage.removeItem(STORAGE_KEY);

done();
