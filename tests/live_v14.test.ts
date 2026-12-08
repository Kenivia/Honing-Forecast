// Runs the V14 -> current migration on the real V14 export in tests/V14 config.json (plain JSON,
// as the site's export writes it): it adds shop_settings and equivalents (V15), imports and loads with nothing from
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
  "adds only shop_settings and equivalents",
  added.every(
    (p) => p.startsWith(".shop_settings") || p.startsWith(".equivalents"),
  ),
  show(added),
);

const { version: _v, ...expected } = migrated;
const imported = to_saved(import_config(text));
const import_fell_back = differences(imported, expected).filter(
  (p) => !load_changes(p),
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
