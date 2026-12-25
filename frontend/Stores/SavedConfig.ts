import { convert_where_out, enter_where_out } from "@/Utils/Part2";
import {
  ALL_MATERIAL_LABELS,
  BAND_VALUES,
  BandPlan,
  clamp_band_plan,
  default_selected_bundles,
  linked_labels,
  MATERIALS,
  NUM_ADV_PIECES,
  NUM_BANDS,
  NORMAL_FLOOR,
  PART2,
  PART2_LIVE,
} from "@/Utils/Constants";
import {
  column_labels,
  create_input_column,
  InputColumn,
  input_column_to_num,
  parse_input,
} from "@/Utils/InputColumn";
import { CharProfile, DEFAULT_CHAR_PROFILE } from "./CharacterProfile";
import {
  default_prices,
  default_roster_config,
  fill_default_names,
  RosterConfig,
} from "./RosterConfig";
import {
  FETCHABLE_REGIONS,
  MarketRegions,
  parse_sources,
} from "@/Utils/MarketDataFetcher";
import {
  grids_to_keyed,
  KeyedUpgrades,
  OneUpgradeInput,
  StatusGrid,
  UpgradeStatus,
} from "@/Utils/KeyedUpgrades";
import { get_valid_status_grid } from "@/Utils/StatusGrid";
import { clean_char_name } from "@/Utils/Helpers";
import type { ManifestChest } from "@/Utils/Chest";
import type { ScanCurrencies, ScanPage, Snapshot } from "@/Utils/Scans";
import type { CustomChoice } from "@/Utils/Choices";
import type { ShopSettings } from "@/Utils/ShopSettings";
import type { Equivalents } from "@/Utils/EquivalentSettings";
import { markRaw } from "vue";

// ============================================================================
// The persisted shape.
//
// Two rules, and the whole module follows from them:
//  1. Nothing derivable from Constants.ts is stored. Keys, bounds, column type and
//     row order all come from the constants at load time.
//  2. Material values are keyed by label, never by row index. Reordering, inserting
//     or removing a row in Constants.ts is therefore not a save-shape change, and a
//     material shared between tiers is stored once rather than once per tier.
// ============================================================================

export interface SavedColumn {
  values: Record<string, number>;
  disabled?: string[]; // complete list of disabled labels; absent means all enabled
}

// used_materials is left out: it is meaningless without budget_snapshots, which is
// session-only.
export type SavedUpgrade = Omit<OneUpgradeInput, "used_materials">;

export type SavedPart1 = Pick<
  SavedProfile,
  "tier" | "normal_grid" | "adv_grid" | "keyed_upgrades"
>;

export interface SavedProfile {
  id: string;
  char_name: string;
  default_name: string;
  roster_id: string;
  tier: number;
  express_event: boolean;
  auto_start_optimizer: boolean;
  min_resolution: number;
  lock_fetched_done: boolean;
  pretend_30_40_x2_grace: boolean;
  band_values: BandPlan;
  bands_manual: boolean;
  chance_band: number;
  normal_grid: StatusGrid;
  adv_grid: StatusGrid;
  keyed_upgrades: Record<string, SavedUpgrade>;
  part1: SavedPart1 | null;
  part2_wants: number[] | null;
  special_budget: SavedColumn;
  bound_budgets: SavedColumn;
  chests: ManifestChest[];
  forbidden_chests: string[];
  class_name: string;
  fetched_at: number;
  sidereal_level: number | null;
  sidereal_ilevel: number | null;
  part2_ilevels: number[] | null;
  income_manual: boolean;
  income_auto: boolean;
  income_sources: CharProfile["income_sources"];
  bound_income: Record<string, number>;
  income_now: CharProfile["income_now"];
  income_results: CharProfile["income_results"];
  choice_tab: string;
  choice_levels: Record<string, string>;
  optimizer_cache: CharProfile["optimizer_cache"];
  choice_results: CharProfile["choice_results"];
}

export interface SavedConfig {
  version: number;
  profiles: SavedProfile[];
  active_profile_index: number;
  market_roster: string;
  last_seen_version: string;
  mats_prices: Partial<Record<MarketRegions, SavedColumn>>;
  roster_mats_owned: Record<string, SavedColumn>;
  tradable_mats_owned: Record<string, SavedColumn>;
  roster_chests: Record<string, ManifestChest[]>;
  scan_pages: ScanPage[];
  scan_currencies: ScanCurrencies[];
  snapshots: Snapshot[];
  roster_income: Record<string, Record<string, number>[]>;
  custom_choices: Record<string, CustomChoice>;
  all_regions: Record<string, MarketRegions>;
  roster_names: Record<string, string>;
  roster_default_names: Record<string, string>;
  // material label -> chosen bundle size, only for materials sold in several sizes
  selected_bundles: Partial<Record<MarketRegions, Record<string, number>>>;
  latest_market_data: Partial<Record<MarketRegions, [number, any]>>;
  manual_prices: Partial<Record<MarketRegions, Record<string, number>>>;
  overwrite_manual_prices: boolean;
  cumulative_graph: boolean;
  show_all_rows: boolean;
  auto_deduct_costs: boolean;
  // before overwrite_manual_prices; only read
  auto_fetch?: boolean;
  analytics: boolean;
  show_suggestions: boolean;
  hide_free_tap_hint: boolean;
  shop_settings: ShopSettings;
  ignored_equivalents: Equivalents;
}

// ============================================================================
// Columns
// ============================================================================

export function column_to_saved(column: InputColumn): SavedColumn {
  const values: Record<string, number> = {};
  const disabled: string[] = [];
  for (const label of column_labels(column)) {
    values[label] = parse_input(column, label, column.values[label], true);
    if (!column.enabled[label]) {
      disabled.push(label);
    }
  }
  return disabled.length > 0 ? { values, disabled } : { values };
}

// `template` is the default column built from Constants, and supplies everything the
// save does not carry. A label missing from the save falls back to the template's
// value, so a newly added material gets its fallback price rather than zero.
export function column_from_saved(
  saved: SavedColumn | undefined,
  template: InputColumn,
): InputColumn {
  const disabled = new Set(saved?.disabled ?? []);
  return create_input_column(template.type, column_labels(template), {
    value: (label) => {
      const value = saved?.values?.[label];
      return value === undefined
        ? template.values[label]
        : parse_input(template, label, String(value), true).toLocaleString();
    },
    upper_bound: (label) => template.upper_bound[label],
    enabled: (label) =>
      saved
        ? !linked_labels(label).some((linked) => disabled.has(linked))
        : template.enabled[label],
  });
}

// ============================================================================
// Profiles
// ============================================================================

function keyed_to_saved(keyed: KeyedUpgrades): Record<string, SavedUpgrade> {
  return Object.fromEntries(
    Object.entries(keyed).map(([key, { used_materials: _drop, ...rest }]) => [
      key,
      rest,
    ]),
  );
}

function profile_to_saved(profile: CharProfile): SavedProfile {
  return {
    id: profile.id,
    char_name: profile.char_name,
    default_name: profile.default_name,
    roster_id: profile.roster_id,
    tier: profile.tier,
    express_event: profile.express_event,
    auto_start_optimizer: profile.auto_start_optimizer,
    min_resolution: profile.min_resolution,
    lock_fetched_done: profile.lock_fetched_done,
    pretend_30_40_x2_grace: profile.pretend_30_40_x2_grace,
    band_values: profile.band_values,
    bands_manual: profile.bands_manual,
    chance_band: profile.chance_band,
    normal_grid: profile.normal_grid,
    adv_grid: profile.adv_grid,
    keyed_upgrades: keyed_to_saved(profile.keyed_upgrades),
    part1: profile.part1 && {
      ...profile.part1,
      keyed_upgrades: keyed_to_saved(profile.part1.keyed_upgrades),
    },
    part2_wants: profile.part2_wants,
    special_budget: column_to_saved(profile.special_budget),
    bound_budgets: column_to_saved(profile.bound_budgets),
    chests: profile.chests,
    forbidden_chests: profile.forbidden_chests,
    class_name: profile.class_name,
    fetched_at: profile.fetched_at,
    sidereal_level: profile.sidereal_level,
    sidereal_ilevel: profile.sidereal_ilevel,
    part2_ilevels: profile.part2_ilevels,
    income_manual: profile.income_manual,
    income_auto: profile.income_auto,
    income_sources: profile.income_sources,
    bound_income: profile.bound_income,
    income_now: profile.income_now,
    income_results: profile.income_results,
    choice_tab: profile.choice_tab,
    choice_levels: profile.choice_levels,
    optimizer_cache: profile.optimizer_cache,
    choice_results: profile.choice_results,
  };
}

// The grids and upgrades of a tier, repaired where a save has them wrong.
function gear_from_saved(saved: Partial<SavedPart1>, tier: number) {
  const defaults = DEFAULT_CHAR_PROFILE;
  // Levels below the tier's floor are always already done, except on the vambrace and belt.
  const floor = NORMAL_FLOOR[tier];
  let rows = saved.normal_grid;
  // from before the belt
  if (rows?.length === defaults.normal_grid.length - 1)
    rows = [...rows, structuredClone(defaults.normal_grid.at(-1))];
  const normal_grid = get_valid_status_grid(rows, defaults.normal_grid).map(
    (row, piece) =>
      piece >= NUM_ADV_PIECES
        ? row
        : row.map((cell, col) =>
            col < floor ? UpgradeStatus.FetchedDone : cell,
          ),
  );
  const adv_grid = get_valid_status_grid(saved.adv_grid, defaults.adv_grid);

  const keyed_upgrades: KeyedUpgrades = {};
  for (const [key, upgrade] of Object.entries(saved.keyed_upgrades ?? {})) {
    keyed_upgrades[key] = { ...upgrade, used_materials: null };
  }
  return {
    tier,
    normal_grid,
    adv_grid,
    // rebuilt from the grids so the two can never disagree
    keyed_upgrades: grids_to_keyed(normal_grid, adv_grid, keyed_upgrades, tier),
  };
}

function profile_from_saved(
  saved: Partial<SavedProfile>,
  earlier: CharProfile[],
  roster_ids: string[],
): CharProfile {
  const defaults = structuredClone(DEFAULT_CHAR_PROFILE);
  const part1 =
    saved.tier === PART2 && saved.part1 && !PART2_LIVE
      ? gear_from_saved(saved.part1, saved.part1.tier === 1 ? 1 : 0)
      : null;
  const tiers = PART2_LIVE || part1 ? [PART2] : [0, 1];
  const tier = tiers.includes(saved.tier) ? saved.tier : defaults.tier;

  const roster_id = roster_ids.includes(saved.roster_id)
    ? saved.roster_id
    : roster_ids[0];

  return {
    ...defaults,
    // a save without ids, or a duplicated one, gets a fresh id
    id:
      saved.id && !earlier.some((p) => p.id === saved.id)
        ? saved.id
        : crypto.randomUUID(),
    char_name: clean_char_name(saved.char_name ?? defaults.char_name),
    default_name: saved.default_name ?? defaults.default_name,
    roster_id,
    ...gear_from_saved(saved, tier),
    part1,
    part2_wants: saved.part2_wants ?? null,
    express_event: saved.express_event ?? defaults.express_event,
    auto_start_optimizer:
      saved.auto_start_optimizer ?? defaults.auto_start_optimizer,
    min_resolution: saved.min_resolution ?? defaults.min_resolution,
    lock_fetched_done: saved.lock_fetched_done ?? defaults.lock_fetched_done,
    pretend_30_40_x2_grace:
      saved.pretend_30_40_x2_grace ?? defaults.pretend_30_40_x2_grace,
    band_values: valid_band_values(saved.band_values, defaults.band_values),
    bands_manual: saved.bands_manual ?? defaults.bands_manual,
    chance_band: Math.min(
      Math.max(saved.chance_band ?? defaults.chance_band, 0),
      NUM_BANDS - 1,
    ),
    special_budget: column_from_saved(
      saved.special_budget,
      defaults.special_budget,
    ),
    bound_budgets: column_from_saved(
      saved.bound_budgets,
      defaults.bound_budgets,
    ),
    chests: Array.isArray(saved.chests) ? saved.chests : [],
    forbidden_chests: saved.forbidden_chests ?? [],
    class_name: saved.class_name ?? "",
    fetched_at: saved.fetched_at ?? 0,
    sidereal_level: saved.sidereal_level ?? defaults.sidereal_level,
    sidereal_ilevel: saved.sidereal_ilevel ?? null,
    part2_ilevels: saved.part2_ilevels ?? null,
    income_manual: saved.income_manual ?? defaults.income_manual,
    income_auto: saved.income_auto ?? defaults.income_auto,
    income_sources: saved.income_sources ?? defaults.income_sources,
    bound_income: saved.bound_income ?? defaults.bound_income,
    income_now: saved.income_now ?? defaults.income_now,
    income_results: saved.income_results ?? defaults.income_results,
    choice_tab: saved.choice_tab ?? defaults.choice_tab,
    choice_levels: saved.choice_levels ?? defaults.choice_levels,
    // raw, so the store's deep watch does not walk them
    optimizer_cache: saved.optimizer_cache
      ? markRaw(saved.optimizer_cache)
      : null,
    choice_results: saved.choice_results ?? defaults.choice_results,
  };
}

// Rust asserts the plan does not decrease, so a hand edited save cannot panic it.
function valid_band_values(
  saved: BandPlan | undefined,
  fallback: BandPlan,
): BandPlan {
  if (
    saved?.length !== NUM_BANDS ||
    saved.some((v) => !BAND_VALUES.includes(v))
  ) {
    return fallback;
  }
  return clamp_band_plan(saved);
}

// ============================================================================
// Bundle selection
// ============================================================================

// Only sizes the material actually has are kept, so changing MATERIAL_TABLE's bundle
// sizes silently falls back to the default rather than storing a size that no longer
// exists. Single-bundle materials are left out: there is nothing to choose.
function selected_bundles_to_saved(
  selected: Record<string, number>,
): Record<string, number> {
  const out: Record<string, number> = {};
  for (const label of ALL_MATERIAL_LABELS) {
    if (MATERIALS[label].bundle_sizes.length > 1) {
      out[label] = selected[label];
    }
  }
  return out;
}

function selected_bundles_from_saved(
  saved: Record<string, number> | undefined,
): Record<string, number> {
  const out = default_selected_bundles();
  for (const label of Object.keys(out)) {
    const size = Number(saved?.[label]);
    if (MATERIALS[label].bundle_sizes.includes(size)) {
      out[label] = size;
    }
  }
  return out;
}

// ============================================================================
// Whole config
// ============================================================================

export function to_saved(config: RosterConfig): Omit<SavedConfig, "version"> {
  const mats_prices: SavedConfig["mats_prices"] = {};
  for (const [region, column] of Object.entries(config.mats_prices)) {
    mats_prices[region as MarketRegions] = column_to_saved(column);
  }

  const selected_bundles: SavedConfig["selected_bundles"] = {};
  for (const [region, selected] of Object.entries(config.selected_bundles)) {
    selected_bundles[region as MarketRegions] =
      selected_bundles_to_saved(selected);
  }

  const roster_mats_owned: SavedConfig["roster_mats_owned"] = {};
  const tradable_mats_owned: SavedConfig["tradable_mats_owned"] = {};
  for (const roster_id of Object.keys(config.roster_mats_owned)) {
    roster_mats_owned[roster_id] = column_to_saved(
      config.roster_mats_owned[roster_id],
    );
    tradable_mats_owned[roster_id] = column_to_saved(
      config.tradable_mats_owned[roster_id],
    );
  }

  return {
    profiles: config.profiles.map(profile_to_saved),
    active_profile_index: config.active_profile_index,
    market_roster: config.market_roster,
    last_seen_version: config.last_seen_version,
    mats_prices,
    roster_mats_owned,
    tradable_mats_owned,
    roster_chests: config.roster_chests,
    scan_pages: config.scan_pages,
    scan_currencies: config.scan_currencies,
    snapshots: config.snapshots,
    roster_income: config.roster_income,
    custom_choices: config.custom_choices,
    all_regions: { ...config.all_regions },
    roster_names: { ...config.roster_names },
    roster_default_names: { ...config.roster_default_names },
    selected_bundles,
    latest_market_data: config.latest_market_data,
    manual_prices: config.manual_prices,
    overwrite_manual_prices: config.overwrite_manual_prices,
    cumulative_graph: config.cumulative_graph,
    show_all_rows: config.show_all_rows,
    auto_deduct_costs: config.auto_deduct_costs,
    analytics: config.analytics,
    show_suggestions: config.show_suggestions,
    hide_free_tap_hint: config.hide_free_tap_hint,
    shop_settings: config.shop_settings,
    ignored_equivalents: config.ignored_equivalents,
  };
}

// A save from before stamps with auto fetch off kept its own prices: stamp each that differs from the
// saved response's (else the default) at that response's time, so fetches leave it alone.
function stamp_kept_prices(config: RosterConfig) {
  for (const region of FETCHABLE_REGIONS) {
    const [at, response] = config.latest_market_data[region] ?? [0, []];
    const fetched = parse_sources(Array.isArray(response) ? response : []);
    const defaults = input_column_to_num(default_prices(region), true);
    const prices = input_column_to_num(config.mats_prices[region], true);
    const manual = (config.manual_prices[region] ??= {});
    for (const [key, price] of Object.entries(prices))
      if (price !== (fetched[key]?.price ?? defaults[key])) manual[key] = at;
  }
}

export function from_saved(saved: Partial<SavedConfig>): RosterConfig {
  const out = default_roster_config();

  for (const region of Object.keys(out.mats_prices) as MarketRegions[]) {
    out.mats_prices[region] = column_from_saved(
      saved.mats_prices?.[region],
      out.mats_prices[region],
    );
    out.selected_bundles[region] = selected_bundles_from_saved(
      saved.selected_bundles?.[region],
    );
  }

  const roster_ids = Object.keys(saved.roster_mats_owned ?? {});
  if (roster_ids.length > 0) {
    const template = Object.values(out.roster_mats_owned)[0];
    out.roster_mats_owned = {};
    out.tradable_mats_owned = {};
    out.all_regions = {};
    for (const roster_id of roster_ids) {
      out.roster_mats_owned[roster_id] = column_from_saved(
        saved.roster_mats_owned?.[roster_id],
        template,
      );
      out.tradable_mats_owned[roster_id] = column_from_saved(
        saved.tradable_mats_owned?.[roster_id],
        template,
      );
      out.all_regions[roster_id] = saved.all_regions?.[roster_id] ?? "nae";
    }
  }

  const profiles: CharProfile[] = [];
  const saved_profiles =
    saved.profiles && saved.profiles.length > 0 ? saved.profiles : [{}];
  saved_profiles.forEach((profile) =>
    profiles.push(
      profile_from_saved(profile, profiles, Object.keys(out.roster_mats_owned)),
    ),
  );
  // a roster's characters together, as add_profile keeps them
  const active =
    profiles[
      Math.max(
        0,
        Math.min(profiles.length - 1, saved.active_profile_index ?? 0),
      )
    ];
  out.profiles = [...new Set(profiles.map((p) => p.roster_id))].flatMap((id) =>
    profiles.filter((p) => p.roster_id === id),
  );
  enter_where_out(out.profiles, out.all_regions);
  for (const id of Object.keys(out.all_regions)) convert_where_out(out, id);
  out.active_profile_index = out.profiles.indexOf(active);
  out.market_roster = saved.market_roster ?? out.market_roster;
  out.last_seen_version = saved.last_seen_version ?? out.last_seen_version;
  out.latest_market_data = saved.latest_market_data ?? {};
  out.manual_prices = saved.manual_prices ?? {};
  out.overwrite_manual_prices =
    saved.overwrite_manual_prices ??
    saved.auto_fetch ??
    out.overwrite_manual_prices;
  if (saved.auto_fetch === false && saved.overwrite_manual_prices === undefined)
    stamp_kept_prices(out);
  out.cumulative_graph = saved.cumulative_graph ?? out.cumulative_graph;
  out.show_all_rows = saved.show_all_rows ?? out.show_all_rows;
  out.auto_deduct_costs = saved.auto_deduct_costs ?? out.auto_deduct_costs;
  // arrived during V8: a save without them has none
  out.roster_chests = saved.roster_chests ?? {};
  out.scan_pages = Array.isArray(saved.scan_pages) ? saved.scan_pages : [];
  out.scan_currencies = Array.isArray(saved.scan_currencies)
    ? saved.scan_currencies
    : [];
  out.snapshots = Array.isArray(saved.snapshots) ? saved.snapshots : [];
  out.roster_income = saved.roster_income ?? {};
  out.custom_choices = saved.custom_choices ?? {};
  // names of rosters that no longer exist are dropped
  const known_rosters = (names: Record<string, string> = {}) =>
    Object.fromEntries(
      Object.entries(names).filter(
        ([id, name]) => id in out.all_regions && typeof name === "string",
      ),
    );
  out.roster_names = known_rosters(saved.roster_names);
  out.roster_default_names = known_rosters(saved.roster_default_names);
  out.analytics = saved.analytics ?? out.analytics;
  out.show_suggestions = saved.show_suggestions ?? out.show_suggestions;
  out.hide_free_tap_hint = saved.hide_free_tap_hint ?? out.hide_free_tap_hint;
  out.shop_settings = { ...out.shop_settings, ...saved.shop_settings };
  out.ignored_equivalents = {
    ...out.ignored_equivalents,
    ...saved.ignored_equivalents,
  };
  fill_default_names(out);

  return out;
}
