import COMMUNITY from "@/Data/income_community.json";
import HELL_KEYS from "@/Data/hell_keys.json";
import { computed, ref, watch } from "vue";
import { useRosterStore } from "@/Stores/RosterConfig";
import type { Bag } from "./Chest";
import { WORKER_URL } from "./Constants";
import { fetch_gems, gem_data, type GemSearch } from "./GemDataFetcher";
import type { Equivalents } from "./EquivalentSettings";
export * from "./EquivalentSettings";

// What items that are not honing materials are worth, unless ignored (saved, global): gems and battle
// items as tradable gold at the market's price, hell keys and brews as the materials they give on average.

// what one of an item is worth: materials, and gold counted as tradable
export interface Equivalent {
  bag: Bag;
  gold: number;
}
export interface EquivalentContext {
  ignored: Equivalents;
  item_level: number;
  // a Lv. 10 gem's price, null when unknown
  lv10: number | null;
  // battle items' prices by market slug
  battle: Record<string, number>;
}

// three gems of a level fuse into one of the next (for silver), so a Lv. N gem is a Lv. 10's / 3^(10 - N); Lv. 10 at
// the cheaper kind, else the highest level either kind is listed at
export function gem_lv10(searches: GemSearch[] | undefined): number | null {
  const lowest = (item: string, level: number) => {
    const prices = (searches ?? [])
      .filter((s) => s.item === item && s.gem_level === level)
      .flatMap((s) => s.rows.map((row) => row.buy_now))
      .filter((p): p is number => p !== null && p > 0);
    return prices.length ? Math.min(...prices) : null;
  };
  for (let level = 10; level >= 1; level--) {
    const prices = ["doomfire", "blazing", "brilliant"]
      .map((item) => lowest(item, level))
      .filter((p): p is number => p !== null);
    if (prices.length) return Math.min(...prices) * 3 ** (10 - level);
  }
  return null;
}
export const gem_gold = (lv10: number, level: number) =>
  lv10 / 3 ** (10 - level);

// the Worker's slug of a market name
export const slug = (name: string) =>
  name
    .toLowerCase()
    .replace(/'/g, "")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");

// battle items' market slugs (the collector's list)
export const BATTLE_ITEMS = [
  "hp-potion",
  "major-hp-potion",
  "elemental-hp-potion",
  "splendid-elemental-hp-potion",
  "corrosive-bomb",
  "splendid-corrosive-bomb",
  "dark-grenade",
  "splendid-dark-grenade",
  "destruction-bomb",
  "splendid-destruction-bomb",
  "electric-grenade",
  "splendid-electric-grenade",
  "flame-grenade",
  "splendid-flame-grenade",
  "flash-grenade",
  "splendid-flash-grenade",
  "frost-grenade",
  "splendid-frost-grenade",
  "sacred-bomb",
  "splendid-sacred-bomb",
  "sleep-bomb",
  "splendid-sleep-bomb",
  "clay-grenade",
  "splendid-clay-grenade",
  "thunder-potion",
  "splendid-thunder-potion",
  "whirlwind-grenade",
  "splendid-whirlwind-grenade",
  "camouflage-robe",
  "splendid-camouflage-robe",
  "campfire",
  "splendid-campfire",
  "flare",
  "splendid-flare",
  "panacea",
  "splendid-panacea",
  "sacred-charm",
  "splendid-sacred-charm",
  "stealth-robe",
  "splendid-stealth-robe",
  "taunting-scarecrow",
  "splendid-taunting-scarecrow",
  "time-stop-potion",
  "marching-flag",
  "splendid-marching-flag",
  "protective-potion",
  "splendid-protective-potion",
  "sprinters-robe",
  "splendid-sprinters-robe",
  "stimulant",
  "atropine-potion",
];

// battle item prices per region (GET /prices, freshest of ours and loa-buddy), once a session
export const battle_prices = ref<Record<string, Record<string, number>>>({});
const asked = new Set<string>();
export async function fetch_battle_prices(region: string) {
  if (asked.has(region)) return;
  asked.add(region);
  try {
    const res = await fetch(
      `${WORKER_URL}/prices/${region}?items=${BATTLE_ITEMS.join(",")}`,
    );
    if (!res.ok) throw new Error(String(res.status));
    const rows: { item_slug: string; price: number }[] = await res.json();
    battle_prices.value = {
      ...battle_prices.value,
      [region]: Object.fromEntries(rows.map((r) => [r.item_slug, r.price])),
    };
  } catch {
    asked.delete(region);
  }
}

type Tiered = { item_level: number };
const highest = <T extends Tiered>(list: T[], item_level: number) =>
  list.findLast((entry) => entry.item_level <= item_level);

const HELL = HELL_KEYS as Record<string, Record<string, Bag>>;
// one hell key's average bag at the key tier the item level reaches (the chest picked in a fixed order)
export function hell_key(grade: string, item_level: number): Bag | undefined {
  const tier = Object.keys(HELL)
    .map(Number)
    .filter((t) => t <= item_level)
    .at(-1);
  return tier === undefined ? undefined : HELL[tier][grade];
}

// one unrested Kurzan Front / Chaos Rift run at the item level (no Fate Embers)
export const chaos_run = (item_level: number) =>
  highest(COMMUNITY.chaos, item_level)?.bag as Bag | undefined;

// what one of the item named is worth, if it is one of these and not ignored
export function equivalent(
  name: string,
  ctx: EquivalentContext,
): Equivalent | undefined {
  const plain = name.replace(/ \(Bound\)$/, "");
  const gem =
    plain.match(/^Lv\. (\d+) (?:Doomfire|Blazing) Gem$/) ??
    plain.match(/^T4 Gem Chest \(Lv\. (\d+)\)$/);
  if (gem)
    return !ctx.ignored.gems && ctx.lv10 !== null
      ? { bag: {}, gold: gem_gold(ctx.lv10, Number(gem[1])) }
      : undefined;
  const brilliant = plain.match(/^Lv\. (\d+) Brilliant Gem$/);
  if (brilliant)
    return !ctx.ignored.brilliant && ctx.lv10 !== null
      ? { bag: {}, gold: gem_gold(ctx.lv10, Number(brilliant[1])) }
      : undefined;
  if (BATTLE_ITEMS.includes(slug(plain))) {
    const price = ctx.battle[slug(plain)];
    return !ctx.ignored.battle_items && price !== undefined
      ? { bag: {}, gold: price }
      : undefined;
  }
  const key = plain.match(/^(Rare|Epic|Legendary) Hell Key of Destiny/);
  if (key) {
    const bag = !ctx.ignored.hell_keys
      ? hell_key(key[1].toLowerCase(), ctx.item_level)
      : undefined;
    return bag && { bag, gold: 0 };
  }
  if (
    /^(Aura of Resonance Recov(ery|\.)|Rest Bonus Recovery) Brew/.test(plain)
  ) {
    const bag = !ctx.ignored.brews ? chaos_run(ctx.item_level) : undefined;
    return bag && { bag, gold: 0 };
  }
  return undefined;
}

// an item named with its count ("Lv. 8 Brilliant Gem x5"): its gold, all of it
export function named_gold(text: string, ctx: EquivalentContext) {
  const m = text.match(/^(.*) x(\d+)$/);
  const one = m && equivalent(m[1], ctx);
  return one ? one.gold * Number(m[2]) : 0;
}

// a community gem drop ("15-18 lvl-1", "7 lvl-3 gem chests"): its gold, the range's middle
export function drop_gold(text: string | undefined, lv10: number | null) {
  const m = text?.match(/^(\d+)(?:-(\d+))? lvl-(\d+)/);
  if (!m || lv10 === null) return 0;
  const count = (Number(m[1]) + Number(m[2] ?? m[1])) / 2;
  return count * gem_gold(lv10, Number(m[3]));
}

// the context for the active region and the item level given, fetching the prices it needs
export function use_equivalents(item_level: () => number) {
  const store = useRosterStore();
  const ignored = computed(() => store.roster_config.ignored_equivalents);
  const region = computed(() => store.active_region);
  watch(
    () =>
      [
        region.value,
        !ignored.value.gems || !ignored.value.brilliant,
        !ignored.value.battle_items,
      ] as const,
    ([name, gems, battle]) => {
      if (gems) fetch_gems(name);
      if (battle) fetch_battle_prices(name);
    },
    { immediate: true },
  );
  return computed<EquivalentContext>(() => ({
    ignored: ignored.value,
    item_level: item_level(),
    lv10: gem_lv10(gem_data.value[region.value]?.searches),
    battle: battle_prices.value[region.value] ?? {},
  }));
}
