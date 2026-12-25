import type { CharProfile } from "@/Stores/CharacterProfile";
import type { SavedColumn, SavedConfig } from "@/Stores/SavedConfig";
import {
  ADV_COLS,
  bundle_key,
  MATERIALS,
  NORMAL_COLS,
  NORMAL_FLOOR,
  NUM_ADV_PIECES,
  NUM_PIECES,
  PART2,
  PART2_SOURCES,
  sidereal_stage,
  WEAPON_ROW,
} from "./Constants";
import { clamp } from "./Helpers";
import { grids_to_keyed, to_upgrade_key, UpgradeStatus } from "./KeyedUpgrades";
import { apply_done_want, create_status_grid, row_level } from "./StatusGrid";

// The Part 2 update turns honed gear into levels of the equipment slots. The preview shows a
// character as if it had happened and can be left again; the update's deploy (PART2_LIVE) does it
// for good, in a save migration.

// what the preview puts aside
export type Part1 = Pick<
  CharProfile,
  "tier" | "normal_grid" | "adv_grid" | "keyed_upgrades"
>;
type Transferred = Part1 &
  Pick<
    CharProfile,
    "sidereal_level" | "sidereal_ilevel" | "part2_ilevels" | "fetched_at"
  >;

const BASE_ILEVEL = 1675;
// new item levels from this many steps of 5 past the base on; below, they are kept
const TOP_ILEVELS: Record<number, number> = {
  20: 1785,
  21: 1790,
  22: 1795,
  23: 1800,
  24: 1810,
  25: 1815,
};

// What a piece becomes: the level of its slot, one per 5 item levels past 1675, and the item level
// of the new gear, for which a started 5 counts in full.
export function transfer_piece(
  tier: number,
  plus_n: number,
  adv: number,
  sidereal?: { level: number; ilevel: number | null } | null,
): { slot: number; ilevel: number } {
  if (sidereal) {
    const [, slot, ilevel] = sidereal_stage(sidereal.level, sidereal.ilevel);
    return { slot, ilevel };
  }
  const old = tier === 0 ? 1590 + plus_n * 5 + adv : BASE_ILEVEL + plus_n * 5;
  const steps = clamp(0, (old - BASE_ILEVEL) / 5, NORMAL_COLS);
  const up = Math.ceil(steps);
  return {
    slot: Math.floor(steps),
    ilevel: TOP_ILEVELS[up] ?? BASE_ILEVEL + up * 5,
  };
}

// The new gear of the slots that copy the weapon. One from a sidereal weapon of 1800 and up is that
// of a +25 weapon.
export const copied_ilevel = (weapon: number) =>
  clamp(BASE_ILEVEL, weapon, TOP_ILEVELS[25]);

// The average of the 16 slots: every armour piece also gives an accessory, the weapon 5 slots.
export function part2_ilevel(ilevels: number[]): number {
  const armour = ilevels.slice(0, WEAPON_ROW).reduce((sum, x) => sum + x, 0);
  return (armour * 2 + ilevels[WEAPON_ROW] + ilevels[NUM_ADV_PIECES] * 5) / 16;
}

const RARITIES = ["uncommon", "rare", "epic", "legendary", "relic", "ancient"];
export type Grade = { rarity: string; polish: number; ilevel: number };
// Rarity and polishing level of the new gear in a slot, null when not known.
export function piece_grade(profile: CharProfile, piece: number): Grade | null {
  const ilevel =
    profile.part2_ilevels?.[Math.min(piece, NUM_ADV_PIECES)] ?? null;
  if (profile.tier !== PART2 || ilevel === null) return null;
  if (piece === WEAPON_ROW && profile.sidereal_level !== null)
    return {
      rarity: "sidereal",
      polish: Math.max(0, (ilevel - 1840) / 5),
      ilevel,
    };
  const at = clamp(0, Math.floor((ilevel - BASE_ILEVEL) / 25), 5);
  return {
    rarity: RARITIES[at],
    polish: (ilevel - BASE_ILEVEL) / 5 - at * 5,
    ilevel,
  };
}

// advanced honing levels of a piece, a started step's included
function adv_level(old: Part1, piece: number, want: boolean): number {
  const steps = row_level(old.adv_grid[piece], want);
  const started =
    old.keyed_upgrades[to_upgrade_key(piece, steps, false, old.tier)];
  return steps * 10 + Math.floor((started?.adv_progress?.[0] ?? 0) / 10);
}

// the level of a slot that comes from fetched gear alone; what was ticked by hand past it is not
function fetched_slot(
  old: Part1,
  piece: number,
  done: number,
  imported: boolean,
): number {
  const last = (row: UpgradeStatus[] | undefined) =>
    (row?.findLastIndex((x) => x === UpgradeStatus.FetchedDone) ?? -1) + 1;
  const row = old.normal_grid[piece];
  const n = last(row);
  if (piece === NUM_ADV_PIECES) return n;
  // the always-done floor is stored as fetched on every character
  if (n <= NORMAL_FLOOR[old.tier] && !imported) return 0;
  const adv = last(old.adv_grid[piece]);
  if (
    n >= row_level(row, false) &&
    adv >= row_level(old.adv_grid[piece], false)
  )
    return done;
  return transfer_piece(old.tier, n, old.tier === 0 ? adv * 10 : 0).slot;
}

// Turns the gear into slot levels in place: what was done (fetched levels stay fetched) and wanted,
// the artisan of the upgrade in progress and the item levels of the new gear. `wants` replaces the
// wanted levels.
export function to_slots(profile: Transferred, wants?: number[] | null) {
  const old: Part1 = {
    tier: profile.tier,
    normal_grid: profile.normal_grid,
    adv_grid: profile.adv_grid,
    keyed_upgrades: profile.keyed_upgrades,
  };
  const grid = create_status_grid(NUM_PIECES, NORMAL_COLS, PART2, false);
  const artisans: [number, number, number][] = [];
  const ilevels: number[] = [];
  for (let piece = 0; piece <= NUM_ADV_PIECES; piece++) {
    const row = old.normal_grid[piece];
    const become = (want: boolean) =>
      transfer_piece(
        old.tier,
        row_level(row, want),
        old.tier === 0 ? adv_level(old, piece, want) : 0,
        piece === WEAPON_ROW && profile.sidereal_level != null
          ? { level: profile.sidereal_level, ilevel: profile.sidereal_ilevel }
          : null,
      );
    // the vambrace has its own levels, honed in Serca
    const level = (want: boolean) =>
      piece === NUM_ADV_PIECES
        ? row_level(row, want && old.tier === 1)
        : become(want).slot;
    const done = level(false);
    ilevels.push(
      piece === NUM_ADV_PIECES
        ? copied_ilevel(ilevels[WEAPON_ROW])
        : become(false).ilevel,
    );
    apply_done_want(
      done,
      wants?.[piece] ?? level(true),
      grid[piece],
      false,
      fetched_slot(old, piece, done, profile.fetched_at > 0),
    );
    const started =
      old.keyed_upgrades[
        to_upgrade_key(piece, row_level(row, false), true, old.tier)
      ];
    artisans.push([piece, done, started?.starting_artisan ?? 0]);
  }
  // the belt starts from nothing
  apply_done_want(0, wants?.[NUM_PIECES - 1] ?? 0, grid[NUM_PIECES - 1]);

  profile.tier = PART2;
  profile.part2_ilevels = ilevels;
  profile.normal_grid = grid;
  profile.adv_grid = create_status_grid(NUM_ADV_PIECES, ADV_COLS, PART2, true);
  profile.keyed_upgrades = grids_to_keyed(grid, profile.adv_grid, {}, PART2);
  for (const [piece, level, artisan] of artisans) {
    const keyed =
      profile.keyed_upgrades[to_upgrade_key(piece, level, true, PART2)];
    if (keyed) keyed.starting_artisan = artisan;
  }
}

export function enter_preview(profile: CharProfile) {
  const { tier, normal_grid, adv_grid, keyed_upgrades } = profile;
  profile.part1 = { tier, normal_grid, adv_grid, keyed_upgrades };
  to_slots(profile, profile.part2_wants);
}

// back to the gear as it was; the levels wanted in Part 2 are kept for the next time
export function leave_preview(profile: CharProfile) {
  profile.part2_wants = profile.normal_grid.map((row) =>
    row.includes(UpgradeStatus.Want) ? row_level(row, true) : 0,
  );
  Object.assign(profile, profile.part1);
  profile.part1 = null;
  profile.part2_ilevels = null;
}

// ============================================================================
// The transfer of a save
// ============================================================================

function convert_stock(column: SavedColumn | undefined) {
  if (!column?.values) return;
  const values = column.values;
  // typed in the preview, so not real
  for (const [label, sources] of Object.entries(PART2_SOURCES))
    values[label] = sources.reduce(
      (sum, [source, ratio]) => sum + Math.floor((values[source] ?? 0) / ratio),
      0,
    );
  for (const label of Object.keys(values))
    if (!MATERIALS[label]?.tiers.includes(PART2)) values[label] = 0;
}

// Every character's slots and every material converted, as the update does.
export function transfer_save(data: Partial<SavedConfig>) {
  for (const profile of data.profiles ?? []) {
    if (profile.part1) {
      profile.part2_wants = profile.normal_grid.map((row) =>
        row_level(row, true),
      );
      Object.assign(profile, profile.part1);
    }
    to_slots(profile as unknown as Transferred, profile.part2_wants);
    profile.part1 = null;
    profile.part2_wants = null;
    convert_stock(profile.bound_budgets);
    profile.special_budget = { values: {} };
  }
  for (const columns of [data.roster_mats_owned, data.tradable_mats_owned])
    Object.values(columns ?? {}).forEach(convert_stock);
  // the user's own prices have no market to come from
  const custom = data.mats_prices?.Custom?.values;
  if (custom)
    for (const [label, sources] of Object.entries(PART2_SOURCES))
      custom[bundle_key(label, 1)] = Math.round(
        Math.min(
          ...sources.map(([source, ratio]) => {
            const size = MATERIALS[source].bundle_sizes[0];
            return ((custom[bundle_key(source, size)] ?? 0) * ratio) / size;
          }),
        ),
      );
}
