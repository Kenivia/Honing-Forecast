// Minimal assertion helper. A suite exits non-zero if anything failed.
import { ALT_BANDS, MAIN_BANDS, PART2_SOURCES } from "@/Utils/Constants";
import { ilevel } from "@/Utils/HoningUtil";

let failures = 0;
let total = 0;

export function check(name: string, cond: boolean, extra = "") {
  total += 1;
  if (!cond) {
    failures += 1;
    console.log("  FAIL  " + name + (extra ? " :: " + extra : ""));
  } else {
    console.log("  ok    " + name);
  }
}

export function equal(name: string, got: unknown, want: unknown) {
  const a = JSON.stringify(got);
  const b = JSON.stringify(want);
  check(name, a === b, a === b ? "" : `${a} != ${b}`);
}

// Paths where `got` and `want` differ, at any depth, keys in any order.
export function differences(got: any, want: any, path = ""): string[] {
  if (
    typeof got !== "object" ||
    got === null ||
    typeof want !== "object" ||
    want === null
  ) {
    return JSON.stringify(got) === JSON.stringify(want) ? [] : [path];
  }
  // a Part 2 material is unticked with what turns into it
  if (path.endsWith(".disabled") && Array.isArray(got))
    got = got.filter((label) => !(label in PART2_SOURCES));
  const keys = new Set([...Object.keys(got), ...Object.keys(want)]);
  return [...keys].flatMap((k) => differences(got[k], want[k], `${path}.${k}`));
}

// What a load changes in an old save: what Part 2 added (its materials, the belt, the preview) and the
// Choices tab and market roster come from the defaults; its choice_seed is dropped; KR's and RU's prices and bundles (2026-12) come from the defaults.
export const load_changes = (p: string) =>
  p.endsWith(".choice_seed") ||
  /\.normal_grid\.7$|\.part1$|\.part2_ilevels$|\.sidereal_ilevel$|\.part2_wants$|\.choice_tab$/.test(
    p,
  ) ||
  /\.values\.(Life Red|Life Blue|Lumenter Fusion|Great Needle|Great Ember)( x1)?$/.test(
    p,
  ) ||
  // auto_fetch became overwrite_manual_prices, its off saves stamping their own prices
  p === ".market_roster" ||
  p === ".auto_fetch" ||
  p === ".overwrite_manual_prices" ||
  p.startsWith(".manual_prices") ||
  /^\.(mats_prices|selected_bundles)\.(kr|ru)$/.test(p);

// The V12 migration's main / alt split, checked against the profiles before and after it: per
// roster the highest achieved ilevel (first on a tie) keeps its values, every other profile
// still on the main's values (or none) is on the alt's, the rest are untouched and marked manual.
export function main_alt_ok(before: any[], after: any[]): boolean {
  const same = (a: unknown, b: unknown) =>
    JSON.stringify(a) === JSON.stringify(b);
  const level = (p: any) =>
    Number(ilevel(p, "achieved").replace(/,/g, "")) || -Infinity;
  return before.every((p, i) => {
    const roster = before.filter((q) => q.roster_id === p.roster_id);
    const top = Math.max(...roster.map(level));
    const main = roster.find((q) => level(q) === top);
    const was = p.band_values ?? MAIN_BANDS;
    if (after[i].bands_manual !== !same(was, MAIN_BANDS)) return false;
    if (main === p || !same(was, MAIN_BANDS))
      return same(after[i].band_values ?? MAIN_BANDS, was);
    return same(after[i].band_values, ALT_BANDS);
  });
}

export function section(name: string) {
  console.log(`\n=== ${name} ===`);
}

export function done(note = "") {
  console.log(
    failures === 0
      ? `\n${total} checks passed${note ? " — " + note : ""}`
      : `\n${failures} of ${total} checks FAILED`,
  );
  process.exit(failures === 0 ? 0 : 1);
}
