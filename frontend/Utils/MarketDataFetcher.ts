import {
  bundle_key,
  cheapest_bundles,
  MATERIALS,
  WORKER_URL,
} from "./Constants";
import { storeToRefs } from "pinia";
import { default_prices, useRosterStore } from "@/Stores/RosterConfig";
import { input_column_to_num, parse_input } from "./InputColumn";
import { useRuntimeStore } from "@/Stores/RuntimeState";
import { ref } from "vue";

// the Worker caches /prices for a minute too
const FETCH_MARKET_COOLDOWN_MS = 60 * 1000;
export type MarketRegions = "nae" | "euc" | "kr" | "ru" | "Custom";
// Custom is user-entered and is never fetched.
export const FETCHABLE_REGIONS: MarketRegions[] = ["nae", "euc", "kr", "ru"];
// The newest price of each item from loa-buddy or our own scanner (KR: the Worker's hourly copy of the Korean API;
// RU: lostark.pro's hand-entered table, seeded once),
// one row per item: {item_slug, price, timestamp (s), source}. A GET, so the Worker's cache can serve it.
export async function fetch_market_data(region: MarketRegions): Promise<any> {
  const items = Object.keys(ITEM_SLUG_TO_LABEL).join(",");
  const response = await fetch(
    `${WORKER_URL}/prices/${region.toLowerCase()}?items=${items}`,
  );
  return await response.json();
}

// A material with several bundle sizes has one market slug per bundle, so the entry
// carries the size. Single-bundle materials just name the material.
function slug_bundle_key(entry: string | [string, number]): string {
  if (Array.isArray(entry)) {
    return bundle_key(entry[0], entry[1]);
  }
  const mat = MATERIALS[entry];
  return mat === undefined ? "" : bundle_key(entry, mat.bundle_sizes[0]);
}

// The price of every bundle the response lists. Throws on a body that is not a list.
export function parse_response(response: any): Record<string, number> {
  return Object.fromEntries(
    Object.entries(parse_sources(response)).map(([key, s]) => [key, s.price]),
  );
}

export type PriceSource = "loa-buddy" | "hf" | "kr" | "lostark.pro";
export type SourcedPrice = { price: number; at: number; source: PriceSource };

// Where each listed bundle's price came from and when (ms). Responses saved before /prices
// are loa-buddy's own rows, without `source`.
export function parse_sources(response: any): Record<string, SourcedPrice> {
  const out: Record<string, SourcedPrice> = {};
  for (const { item_slug, price, timestamp, source } of response) {
    const entry = ITEM_SLUG_TO_LABEL[item_slug];
    const value = parseInt(price);
    if (entry !== undefined && Number.isFinite(value)) {
      out[slug_bundle_key(entry)] = {
        price: value,
        at: timestamp * 1000,
        source: source ?? "loa-buddy",
      };
    }
  }
  return out;
}

const ITEM_SLUG_TO_LABEL: Record<string, string | [string, number]> = {
  "superior-abidos-fusion-material": "Serca Fusion",
  "destiny-crystallized-destruction-stone": "Serca Red",
  "destiny-crystallized-guardian-stone": "Serca Blue",
  "great-destiny-leapstone": "Serca Leaps",

  "destiny-guardian-stone": "Blue",
  "destiny-destruction-stone": "Red",
  "destiny-shard-pouch-s": ["Shards", 1000],
  "destiny-shard-pouch-m": ["Shards", 2000],
  "destiny-shard-pouch-l": ["Shards", 3000],
  "destiny-leapstone": "Leaps",
  "abidos-fusion-material": "Fusion",
  "glaciers-breath": "Glacier's Breath",
  "lavas-breath": "Lava's Breath",
  "artisans-metallurgy-level-1": "Scroll 1 Weapon",
  "artisans-tailoring-level-1": "Scroll 1 Armor",
  "artisans-metallurgy-level-2": "Scroll 2 Weapon",
  "artisans-tailoring-level-2": "Scroll 2 Armor",

  "artisans-metallurgy-level-3": "Scroll 3 Weapon",
  "artisans-tailoring-level-3": "Scroll 3 Armor",
  "artisans-metallurgy-level-4": "Scroll 4 Weapon",
  "artisans-tailoring-level-4": "Scroll 4 Armor",

  "metallurgy-hellfire-11-14": "11-14 Weapon",
  "tailoring-hellfire-11-14": "11-14 Armor",
  "metallurgy-hellfire-15-18": "15-18 Weapon",
  "tailoring-hellfire-15-18": "15-18 Armor",
  "metallurgy-hellfire-19-20": "19-20 Weapon",
  "tailoring-hellfire-19-20": "19-20 Armor",
  "enhanced-metallurgy-hellfire-19-20": "Enhanced 19-20 Weapon",
  "enhanced-tailoring-hellfire-19-20": "Enhanced 19-20 Armor",
  // only our scanner lists these (November 2026)
  "metallurgy-tremor-12-15": "12-15 Weapon",
  "tailoring-tremor-12-15": "12-15 Armor",
  "metallurgy-tremor-16-19": "16-19 Weapon",
  "tailoring-tremor-16-19": "16-19 Armor",
  // Part 2, by KR market id (cloudflare/kr.js)
  "kr-66420011": "Life Red",
  "kr-66420012": "Life Blue",
  "kr-66420013": "Great Ember",
  "kr-66420014": "Great Needle",
  "kr-66420015": "Lumenter Fusion",
};

// Fetches one region, or reuses its saved response within the cooldown. On failure the
// saved response, however old, is applied instead.
export async function start_fetch(region: MarketRegions, force?: boolean) {
  const runtime = useRuntimeStore();
  const { roster_config } = storeToRefs(useRosterStore());
  if (region === "Custom" || runtime.is_fetching[region]) return;
  const cached = roster_config.value.latest_market_data[region];
  const cooldown = force ? 1000 : FETCH_MARKET_COOLDOWN_MS;
  runtime.is_fetching[region] = true;
  if (cached !== undefined && Date.now() - cached[0] < cooldown) {
    await new Promise((r) => setTimeout(r, 200));
    apply_prices(parse_sources(cached[1]), region);
  } else {
    try {
      const response = await fetch_market_data(region);
      apply_prices(parse_sources(response), region);
      roster_config.value.latest_market_data[region] = [Date.now(), response];
      runtime.market_fetch_failed[region] = false;
    } catch {
      runtime.market_fetch_failed[region] = true;
      if (cached !== undefined) apply_prices(parse_sources(cached[1]), region);
    }
  }
  runtime.is_fetching[region] = false;
}

// Writes only the listed bundles, then picks the best-value bundle of each material. A typed
// price is replaced only by a newer one, and only with overwrite_manual_prices on.
function apply_prices(
  prices: Record<string, SourcedPrice>,
  region: MarketRegions,
) {
  const { roster_config } = storeToRefs(useRosterStore());
  const column = roster_config.value.mats_prices[region];
  const manual = (roster_config.value.manual_prices[region] ??= {});
  for (const [key, { price, at }] of Object.entries(prices)) {
    if (!(key in column.values)) continue;
    if (key in manual) {
      if (!roster_config.value.overwrite_manual_prices || manual[key] >= at)
        continue;
      delete manual[key];
    }
    column.values[key] = price.toLocaleString();
  }
  roster_config.value.selected_bundles[region] = cheapest_bundles(
    input_column_to_num(column, true),
  );
}

// The latest fetched price of a bundle, else the region's default.
export function market_price(region: MarketRegions, key: string): number {
  const { roster_config } = storeToRefs(useRosterStore());
  const fetched = parse_sources(
    roster_config.value.latest_market_data[region]?.[1] ?? [],
  )[key];
  return (
    fetched?.price ??
    input_column_to_num(default_prices(region), true)[key] ??
    0
  );
}

// A typed price, stamped with its time unless it equals the market's. Empty restores the market's.
export function set_price(region: MarketRegions, key: string, typed: string) {
  const { roster_config } = storeToRefs(useRosterStore());
  const column = roster_config.value.mats_prices[region];
  const manual = (roster_config.value.manual_prices[region] ??= {});
  const market = market_price(region, key);
  const value =
    typed.trim() === "" ? market : parse_input(column, key, typed, true);
  column.values[key] = value.toLocaleString();
  if (value === market || region === "Custom") delete manual[key];
  else manual[key] = Date.now();
}

// CopyCustomPopup.vue is open
export const offer_custom_copy = ref(false);

// Prices typed under Custom (0 until typed) that RU could take: not those already typed for RU, nor equal ones.
export function custom_for_ru(): { key: string; custom: number; ru: number }[] {
  const { mats_prices, manual_prices } = useRosterStore().roster_config;
  const custom = input_column_to_num(mats_prices.Custom, true);
  const ru = input_column_to_num(mats_prices.ru, true);
  return Object.keys(custom)
    .filter(
      (key) =>
        key !== bundle_key("Gold", 1) &&
        custom[key] > 0 &&
        custom[key] !== ru[key] &&
        manual_prices.ru?.[key] === undefined,
    )
    .map((key) => ({ key, custom: custom[key], ru: ru[key] }));
}

// Copied as if typed now, so only a newer RU price replaces them.
export function copy_custom_to_ru() {
  const { roster_config } = useRosterStore();
  for (const { key, custom } of custom_for_ru())
    set_price("ru", key, String(custom));
  roster_config.selected_bundles.ru = cheapest_bundles(
    input_column_to_num(roster_config.mats_prices.ru, true),
  );
}
