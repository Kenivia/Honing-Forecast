// normal honing rates are integers out of this, as in Rust
export const RATE_SCALE = 100000;
export const FLOAT_TOL = 1e-9;

export const WORKER_URL = import.meta.env.VITE_WORKER_URL;

// Off: Part 2 honing is a preview per character. On (the deploy of the West's update): saves are
// transferred for good and only Part 2 is left.
export const PART2_LIVE = import.meta.env.VITE_PART2_LIVE === "true";
// Regions already in Part 2, whose market sells its materials and no longer the old ones.
export const PART2_REGIONS = ["kr"];
export const sells_part2 = (region: string) =>
  PART2_LIVE || PART2_REGIONS.includes(region);

// export const BUCKET_COUNT = 50 // number of x values to evaluate when drawing the graphs
export const ANNOTATION_COLORS = [
  "--average",
  "--bound",
  "--roster",
  "--tradable",
];
export const ANNOTATION_POSITIONS: ("top" | "middle" | "bottom" | "graph")[] = [
  "graph",
  "bottom",
  "bottom",
  "bottom",
];
export const ANNOTATION_LABELS = [
  "Average",
  "Char-Bound",
  "Roster-Bound",
  "Tradable",
];

// ============================================================================
// Ownership bands
//
// A material is owned in three bands: character-bound, roster-bound and tradable. What a
// leftover unit of each band is worth is the user's choice, out of three levels, and must
// not decrease across the bands. Rust takes this as `plans` and reports one metric per
// plan; see `ValuationPlan` in crates/core/src/honing_utils/materials.rs.
// ============================================================================

// Indexed by band, like everything else here. The control panel shows them in reverse;
// the "+" prefixes ANNOTATION_LABELS carries are not used, because each dropdown is about
// one band on its own rather than a cumulative threshold.
export const BAND_LABELS = ["Bound", "Roster", "Tradable"];
export const BAND_COLORS = ["--bound", "--roster", "--tradable"];
// the bands in full, for the chest panels
export const BAND_NAMES = ["Char bound", "Roster bound", "Tradable"];
export const NUM_BANDS = 3;

// String valued so a payload and a save are both readable, ordered so the index is rank.
export type BandValue = "Worthless" | "TaxedSell" | "Market";
export const BAND_VALUES: BandValue[] = ["Worthless", "TaxedSell", "Market"];
// short enough to fit the control panel's dropdowns without truncating
export const BAND_VALUE_LABELS: Record<BandValue, string> = {
  Worthless: "nothing",
  TaxedSell: "taxed sell",
  Market: "market",
};
export type BandPlan = [BandValue, BandValue, BandValue];

// Nothing is credited: what the user actually spends buying from market.
export const ALL_WORTHLESS: BandPlan = ["Worthless", "Worthless", "Worthless"];
// What leftovers are worth on a roster's main and on an alt; the main's is the default.
export const MAIN_BANDS: BandPlan = ["Worthless", "Worthless", "TaxedSell"];
export const ALT_BANDS: BandPlan = ["Worthless", "TaxedSell", "TaxedSell"];

export const band_rank = (value: BandValue): number =>
  BAND_VALUES.indexOf(value);

// A band may not be worth less than the one before it or more than the one after, so the
// values that would break that are offered disabled rather than hidden.
export function band_value_allowed(
  plan: BandPlan,
  band: number,
  value: BandValue,
): boolean {
  const rank = band_rank(value);
  return (
    (band === 0 || rank >= band_rank(plan[band - 1])) &&
    (band === NUM_BANDS - 1 || rank <= band_rank(plan[band + 1]))
  );
}

// For a loaded plan, which the UI did not build.
export function clamp_band_plan(plan: BandPlan): BandPlan {
  const out = [...plan] as BandPlan;
  for (let i = 1; i < NUM_BANDS; i++) {
    if (band_rank(out[i]) < band_rank(out[i - 1])) out[i] = out[i - 1];
  }
  return out;
}

// These must be the same as the rust side (advanced_honing/utils), will need to manually update if these change
export const GRACE_FIRST_N = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 15, 255];
export const NON_GRACE_FIRST_N = [5, 10, 20, 30, 255];
export const JOINED_ADV_JUICE = GRACE_FIRST_N.map((x) => [x, 0]).concat(
  NON_GRACE_FIRST_N.map((x) => [255, x]),
);

// +n of one tier as the other's, index is the old tier. Only works for 2 tiers. The +n number
// is not the upgrade index (= upgrade_index + 1).
const T4_TO_SERCA: Record<string, number> = {
  "20": 11,
  "21": 12,
  "22": 13,
  "23": 14,
  "24": 16,
  "25": 18,
};
export const PLUS_TIER_CONVERSION: Record<string, number>[] = [
  T4_TO_SERCA,
  Object.fromEntries(
    Object.entries(T4_TO_SERCA).map(([t4, serca]) => [
      String(serca),
      Number(t4),
    ]),
  ),
];
// normal honing levels below this +n are always done
export const NORMAL_FLOOR = [10, 11, 0];
export const TIER_LABELS = ["Tier 4", "T4.5 Serca", "Part 2"];
// Part 2 hones equipment slots; Rust's tier 2
export const PART2 = 2;

// ============================================================================
// Materials
//
// MATERIAL_TABLE is the single source of truth for every material. Keyed by label, so
// an attribute can never be paired with the wrong material.
//
// THE ORDER OF THIS TABLE IS A CONTRACT. Filtering it by tier produces that tier's
// material row order, which Rust indexes its cost arrays by, so entries are interleaved
// such that each tier's projection matches its constants JSON on the Rust side.
//
// Two cross-tier relations, and nothing else:
//  - `tiers` is which tiers the material exists in. A label listed under several tiers is
//    ONE material with ONE stored value, so nothing is ever synced between tiers.
//  - CONVERTS_FROM says a material can be made from a lower tier's material at a rate.
//
// A material is bought in bundles. Most have one bundle size; shards come in three bag
// sizes, so `bundle_sizes` is a list and the market price is stored per bundle size.
// ============================================================================

// [tiers, graph colour, bundle sizes, fallback price per bundle, icon file]
const MATERIAL_TABLE: Record<
  string,
  [number[], string, number[], number[], string]
> = {
  Red: [[0], "red", [100], [647], "Red.webp"],
  "Serca Red": [[1], "red", [100], [3494], "Serca unique/Serca Red.png"],
  Blue: [[0], "blue", [100], [10], "Blue.webp"],
  "Serca Blue": [[1], "blue", [100], [196], "Serca unique/Serca Blue.png"],
  Leaps: [[0], "leaps", [1], [20], "Leapstone.webp"],
  "Serca Leaps": [[1], "leaps", [1], [156], "Serca unique/Serca Leapstone.png"],
  // the only multi-bundle material so far: shard pouches S / M / L
  Shards: [[0, 1], "shards", [1000, 2000, 3000], [0, 0, 0], "Shard.webp"],
  Fusion: [[0], "fusion", [1], [180], "Fusion.webp"],
  "Serca Fusion": [[1], "fusion", [1], [226], "Serca unique/Serca Fusion.png"],
  // Part 2: the first Korean prices
  "Life Red": [[2], "red", [1], [72], "Part 2/Life Destruction Stone.webp"],
  "Life Blue": [[2], "blue", [1], [11], "Part 2/Life Guardian Stone.webp"],
  "Lumenter Fusion": [[2], "fusion", [1], [220], "Part 2/Lumenter Fusion.webp"],
  Gold: [[0, 1, 2], "gold", [1], [1], "Gold.webp"],
  Silver: [[0, 1, 2], "silver", [1000000], [0], "Silver.webp"],
  "Great Needle": [[2], "blue", [1], [600], "Part 2/Great Needle.webp"],
  "Great Ember": [[2], "red", [1], [398], "Part 2/Great Ember.webp"],
  "Glacier's Breath": [[0, 1], "blue", [1], [260], "Glacier's Breath.webp"],
  "Lava's Breath": [[0, 1], "red", [1], [430], "Lava's Breath.webp"],
  "11-14 Armor": [[0], "books", [1], [298], "Armor Book.webp"],
  "11-14 Weapon": [[0], "books", [1], [737], "Weapon Book.webp"],
  "15-18 Armor": [[0], "books", [1], [19], "Armor Book.webp"],
  "15-18 Weapon": [[0], "books", [1], [119], "Weapon Book.webp"],
  "19-20 Armor": [[0], "books", [1], [2748], "Armor Book.webp"],
  "19-20 Weapon": [[0], "books", [1], [3890], "Weapon Book.webp"],
  "Scroll 1 Armor": [[0], "blue", [1], [150], "Scroll 1 Armor.png"],
  "Scroll 1 Weapon": [[0], "red", [1], [496], "Scroll 1 Weapon.png"],
  "Scroll 2 Armor": [[0], "blue", [1], [70], "Scroll 2 Armor.png"],
  "Scroll 2 Weapon": [[0], "red", [1], [50], "Scroll 2 Weapon.png"],
  "Scroll 3 Armor": [[0], "blue", [1], [1800], "Scroll 3 Armor.png"],
  "Scroll 3 Weapon": [[0], "red", [1], [1933], "Scroll 3 Weapon.png"],
  "Scroll 4 Armor": [[0], "blue", [1], [3187], "Scroll 4 Armor.png"],
  "Scroll 4 Weapon": [[0], "red", [1], [2369], "Scroll 4 Weapon.png"],
  "Enhanced 19-20 Armor": [
    [0],
    "books",
    [1],
    [15000],
    "Enhanced Armor Book.png",
  ],
  "Enhanced 19-20 Weapon": [
    [0],
    "books",
    [1],
    [15000],
    "Enhanced Weapon Book.png",
  ],
  // Serca books; not on the market yet, so priced like the enhanced ones
  "12-15 Armor": [
    [1],
    "books",
    [1],
    [15000],
    "Serca unique/Serca Armor Book.png",
  ],
  "12-15 Weapon": [
    [1],
    "books",
    [1],
    [15000],
    "Serca unique/Serca Weapon Book.png",
  ],
  "16-19 Armor": [
    [1],
    "books",
    [1],
    [15000],
    "Serca unique/Serca Armor Book.png",
  ],
  "16-19 Weapon": [
    [1],
    "books",
    [1],
    [15000],
    "Serca unique/Serca Weapon Book.png",
  ],
};

// Special leaps are budgeted through their own input rather than as a row in the cost
// array, so they are kept out of MATERIAL_TABLE. Indexed by tier; Part 2 has none.
export const SPECIAL_LEAP_LABELS = ["Special Leap", "Serca Special Leap"];

// [source label, source units per unit of this].
const CONVERTS_FROM: Record<string, [string, number]> = {
  "Serca Red": ["Red", 5],
  "Serca Blue": ["Blue", 5],
  "Serca Leaps": ["Leaps", 5],
  "Serca Fusion": ["Fusion", 5],
  "Serca Special Leap": ["Special Leap", 5],
};

// What the Part 2 update turns into each of its materials, [source label, units per unit of this].
// Unlike a Serca conversion it keeps the binding. Leapstones, shards and books are not turned into any.
export const PART2_SOURCES: Record<string, [string, number][]> = {
  "Life Red": [
    ["Red", 25],
    ["Serca Red", 5],
  ],
  "Life Blue": [
    ["Blue", 25],
    ["Serca Blue", 5],
  ],
  "Lumenter Fusion": [
    ["Fusion", 5],
    ["Serca Fusion", 1],
  ],
  "Great Needle": [["Glacier's Breath", 1]],
  "Great Ember": [["Lava's Breath", 1]],
};

// Growth Coins (I): what the update makes of the old materials with no new one, spent in a shop. Not a
// material with a stock of its own, only what a chest holds.
export const COIN = "Growth Coin";
// The shop's offers for this many coins, all character bound whichever coins pay
export const COIN_LOT = 10;
export const COIN_SHOP: Record<string, number>[] = [
  { "Life Red": 3 },
  { "Life Blue": 30 },
  { "Lumenter Fusion": 0.5 },
];
// Coins for one, [character bound, tradable]. Roster bound ones give the character bound rate, but shard
// pouches the tradable one. No rate was published for loose shards: a bound pouch's fits what one player got.
export const COIN_RATES: Record<string, [number, number]> = {
  Leaps: [0.2, 0.4],
  "Serca Leaps": [1, 2],
  Shards: [0.003, 0.006],
  "11-14 Armor": [50, 100],
  "11-14 Weapon": [50, 100],
  "15-18 Armor": [1, 2],
  "15-18 Weapon": [2, 4],
  "19-20 Armor": [10, 20],
  "19-20 Weapon": [25, 50],
  ...Object.fromEntries(
    [1, 2, 3, 4].flatMap((n) =>
      ["Armor", "Weapon"].map((piece) => [`Scroll ${n} ${piece}`, [1, 2]]),
    ),
  ),
  "Enhanced 19-20 Armor": [375, 750],
  "Enhanced 19-20 Weapon": [500, 1000],
  "12-15 Armor": [100, 200],
  "12-15 Weapon": [100, 200],
  "16-19 Armor": [250, 500],
  "16-19 Weapon": [500, 1000],
  "Special Leap": [10, 10],
  "Serca Special Leap": [50, 50],
};

export interface Material {
  label: string;
  tiers: number[];
  color: string;
  bundle_sizes: number[];
  fallback_prices: number[]; // per bundle, parallel to bundle_sizes
  icon: string;
  // set when the material can be made from a lower tier's material
  from?: { label: string; ratio: number };
}

// Rust's cost arrays start with this many base materials, before the juices.
export const NUM_BASE_MATS = 7;
export const NUM_TIERS = TIER_LABELS.length;

// Market prices are stored per bundle, so a multi-bundle material has several entries.
export const bundle_key = (label: string, size: number) => `${label} x${size}`;

function build_materials(): Record<string, Material> {
  const out: Record<string, Material> = {};
  const add = (
    label: string,
    tiers: number[],
    color: string,
    bundle_sizes: number[],
    fallback_prices: number[],
    icon: string,
  ) => {
    const from = CONVERTS_FROM[label];
    out[label] = {
      label,
      tiers,
      color: `--series-${color}`,
      bundle_sizes,
      fallback_prices,
      icon: `/Icons/Materials/${icon}`,
      ...(from ? { from: { label: from[0], ratio: from[1] } } : {}),
    };
  };
  for (const [label, spec] of Object.entries(MATERIAL_TABLE)) {
    add(label, ...spec);
  }
  // special leaps are materials too, they just live outside the tier cost arrays
  SPECIAL_LEAP_LABELS.forEach((label, tier) =>
    add(
      label,
      [tier],
      "leaps",
      [1],
      [0],
      tier === 0
        ? "Special Leapstone.webp"
        : "Serca unique/Serca Special Leapstone.png",
    ),
  );
  return out;
}

export const MATERIALS: Record<string, Material> = build_materials();

// Each tier's materials in the row order of Rust's cost tables (RUST_LABELS). Special leaps are
// excluded on purpose.
export const ALL_LABELS: string[][] = Array.from(
  { length: NUM_TIERS },
  (_, tier) =>
    Object.keys(MATERIAL_TABLE).filter((label) =>
      MATERIALS[label].tiers.includes(tier),
    ),
);

// The rows Rust's cost tables have, sent as `material_labels`: Part 2 keeps the two base rows it
// does not use, under names no material has.
export const RUST_LABELS: string[][] = [
  ALL_LABELS[0],
  ALL_LABELS[1],
  ALL_LABELS[2].toSpliced(2, 0, "No leaps", "No shards"),
];

export const TIER_MATERIALS: Material[][] = ALL_LABELS.map((labels) =>
  labels.map((label) => MATERIALS[label]),
);

// Every label that holds a stored value, in table order. One column covers all of them,
// so a material shared between tiers has exactly one entry and needs no syncing.
export const ALL_MATERIAL_LABELS: string[] = Object.keys(MATERIALS);

// Materials that exist in more than one tier, so their stored value is shared.
export const SHARED_LABELS: string[] = ALL_MATERIAL_LABELS.filter(
  (label) => MATERIALS[label].tiers.length > 1,
);

// Materials that can be made from a lower tier.
export const CONVERTIBLE_MATERIALS: Material[] = ALL_MATERIAL_LABELS.map(
  (label) => MATERIALS[label],
).filter((mat) => mat.from !== undefined);

// What a material of the tier can still be made from; the Part 2 update converts everything itself.
export function sources_of(label: string): { label: string; ratio: number }[] {
  const from = MATERIALS[label]?.from;
  if (from) return [from];
  if (PART2_LIVE) return [];
  return (PART2_SOURCES[label] ?? []).map(([label, ratio]) => ({
    label,
    ratio,
  }));
}

// a material and those it converts to or from, of every tier
const LINKED: string[][] = [
  ...Object.entries(PART2_SOURCES).map(([label, sources]) => [
    ...sources.map(([source]) => source),
    label,
  ]),
  ...CONVERTIBLE_MATERIALS.map((mat) => [mat.from.label, mat.label]),
];
// they share whether they are traded
export function linked_labels(label: string): string[] {
  const group = LINKED.find((labels) => labels.includes(label)) ?? [];
  return [label, ...group.filter((other) => other !== label)];
}

// Every (material, bundle size) pair a market price is stored against.
export const ALL_BUNDLE_KEYS: string[] = ALL_MATERIAL_LABELS.flatMap((label) =>
  MATERIALS[label].bundle_sizes.map((size) => bundle_key(label, size)),
);

export const FALLBACK_PRICES: Record<string, number> = Object.fromEntries(
  ALL_MATERIAL_LABELS.flatMap((label) =>
    MATERIALS[label].bundle_sizes.map((size, i) => [
      bundle_key(label, size),
      MATERIALS[label].fallback_prices[i],
    ]),
  ),
);

// Which bundle the user buys, per material. The largest is the usual best value, and it
// is what a market fetch would pick for shards.
const default_bundle = (label: string) => MATERIALS[label].bundle_sizes.at(-1);
export const default_selected_bundles = (): Record<string, number> =>
  Object.fromEntries(
    ALL_MATERIAL_LABELS.map((label) => [label, default_bundle(label)]),
  );

// What a bundle sells for after the market's 5% fee.
export const sell_tax = (price: number) =>
  Math.max(Math.min(1, price), Math.floor(price * 0.95));

// Price of one unit of each material, from its selected bundle's price (taxed by `of`). `part2_sold`:
// the region's market sells the Part 2 materials (sells_part2).
export function unit_prices(
  bundle_prices: Record<string, number>,
  selected: Record<string, number>,
  of = (price: number) => price,
  part2_sold = PART2_LIVE,
): Record<string, number> {
  const out: Record<string, number> = {};
  for (const label of ALL_MATERIAL_LABELS) {
    // a missing or stale selection is the default bundle
    const size = MATERIALS[label].bundle_sizes.includes(selected[label])
      ? selected[label]
      : default_bundle(label);
    out[label] = of(bundle_prices[bundle_key(label, size)]) / size;
  }
  // where nobody sells the Part 2 materials yet, each is worth the cheapest that turns into it
  if (!part2_sold)
    for (const [label, sources] of Object.entries(PART2_SOURCES))
      out[label] = Math.min(
        ...sources.map(([source, ratio]) => out[source] * ratio),
      );
  return out;
}

// Cheapest bundle per unit, which is what a fetch selects. 0 is no price, not free.
export function cheapest_bundles(
  bundle_prices: Record<string, number>,
): Record<string, number> {
  const out: Record<string, number> = {};
  for (const label of ALL_MATERIAL_LABELS) {
    const sizes = MATERIALS[label].bundle_sizes;
    const unit = (size: number) =>
      (bundle_prices[bundle_key(label, size)] || Infinity) / size;
    out[label] = sizes.reduce((best, size) =>
      unit(size) < unit(best) ? size : best,
    );
  }
  return out;
}

// What a unit actually costs to obtain: bought outright, or made from a lower tier.
export function effective_unit_prices(
  unit: Record<string, number>,
): Record<string, number> {
  const out = { ...unit };
  for (const mat of CONVERTIBLE_MATERIALS) {
    const source = unit[mat.from.label];
    if (source !== undefined) {
      out[mat.label] = Math.min(source * mat.from.ratio, unit[mat.label]);
    }
  }
  return out;
}

// True when making the material from its source costs less than buying it outright.
export function convert_is_cheaper(
  mat: Material,
  unit: Record<string, number>,
): boolean {
  return (
    mat.from !== undefined &&
    unit[mat.from.label] * mat.from.ratio < unit[mat.label]
  );
}

// A juice row only shows when the character wants an upgrade in its range:
// [low, high, is_weapon, is_adv], inclusive.
export const JUICE_RANGES: Record<string, [number, number, boolean, boolean]> =
  {
    "11-14 Armor": [11, 14, false, false],
    "11-14 Weapon": [11, 14, true, false],
    "15-18 Armor": [15, 18, false, false],
    "15-18 Weapon": [15, 18, true, false],
    "19-20 Armor": [19, 20, false, false],
    "19-20 Weapon": [19, 20, true, false],
    "Enhanced 19-20 Armor": [19, 20, false, false],
    "Enhanced 19-20 Weapon": [19, 20, true, false],
    "12-15 Armor": [12, 15, false, false],
    "12-15 Weapon": [12, 15, true, false],
    "16-19 Armor": [16, 19, false, false],
    "16-19 Weapon": [16, 19, true, false],
    "Scroll 1 Armor": [1, 1, false, true],
    "Scroll 1 Weapon": [1, 1, true, true],
    "Scroll 2 Armor": [2, 2, false, true],
    "Scroll 2 Weapon": [2, 2, true, true],
    "Scroll 3 Armor": [3, 3, false, true],
    "Scroll 3 Weapon": [3, 3, true, true],
    "Scroll 4 Armor": [4, 4, false, true],
    "Scroll 4 Weapon": [4, 4, true, true],
  };

export const GRAPH_FONT_SIZE = 10;
export const GRAPH_HEIGHT = 40;

export const NUM_PIECES = 8;
export const NUM_ADV_PIECES = 6;
// the pieces honed in each tier: the vambrace from Serca on, the belt in Part 2
export const PIECES_IN_TIER = [6, 7, 8];
// The game gives every advanced honing double balls now. False brings back the rule of
// before: only with the express event, or pretended for +30 and +40.
export const ADV_ALWAYS_DOUBLE_BALLS = true;
export const NORMAL_COLS = 25;
export const ADV_COLS = 4;

export const PIECE_NAMES = [
  "Helmet",
  "Shoulder",
  "Chest",
  "Pants",
  "Glove",
  "Weapon",
  "Vambrace",
  "Belt",
];
export const WEAPON_ROW = 5;
// Sidereal weapon by level (0 unused), one entry per Ella: its item level, and in Part 2 its slot's
// level and its item level. The first is taken when Ella is not known.
const SIDEREAL_STAGES: [number, number, number][][] = [
  [[1100, 0, 1100]],
  [[1200, 0, 1100]],
  [[1300, 0, 1100]],
  [[1400, 0, 1100]],
  [[1500, 0, 1100]],
  [[1600, 0, 1100]],
  [
    [1675, 9, 1625],
    [1625, 0, 1625],
    [1650, 9, 1625],
  ],
  [
    [1695, 12, 1735],
    [1635, 0, 1625],
    [1665, 9, 1625],
    [1785, 14, 1735],
  ],
  [
    [1715, 18, 1735],
    [1645, 11, 1625],
    [1680, 14, 1735],
    [1775, 20, 1735],
  ],
  [
    [1745, 22, 1735],
    [1800, 25, 1840],
  ],
  [[1830, 25, 1865]],
];
// The stage of a level nearest an item level, which may be off by rounding.
export function sidereal_stage(level: number, ilevel?: number | null) {
  const stages = SIDEREAL_STAGES[Math.min(level, 10)];
  return stages.find(([old]) => Math.abs(old - ilevel!) < 2) ?? stages[0];
}

// Classes with an emblem and gear icons, by display name lower case, letters only.
export const CLASS_KEYS = new Set([
  "aeromancer",
  "arcanist",
  "artillerist",
  "artist",
  "bard",
  "berserker",
  "breaker",
  "deadeye",
  "deathblade",
  "destroyer",
  "dimensionalist",
  "glaivier",
  "guardianknight",
  "gunlancer",
  "gunslinger",
  "machinist",
  "paladin",
  "reaper",
  "scrapper",
  "shadowhunter",
  "sharpshooter",
  "slayer",
  "sorceress",
  "souleater",
  "soulfist",
  "striker",
  "summoner",
  "valkyrie",
  "wardancer",
  "wildsoul",
]);

// Icons for everything that is not a material or a piece of gear.
const OTHER_ICONS: Record<string, string> = {
  "Forecast Icon": "/Icons/Forecast Icon.webp",
  Pity: "/Icons/Artist Caught.png",
  Warning: "/Icons/Warning.png",
  "Artist Cry": "/Icons/artist_cry.png",
  [COIN]: "/Icons/Materials/Part 2/Growth Coin.webp",
};

export const IconMap: Record<string, string> = {
  ...OTHER_ICONS,
  ...Object.fromEntries(
    Object.values(MATERIALS).map((mat) => [mat.label, mat.icon]),
  ),
};

// the header and character tab rows; touch drags start on a long press, so swiping still scrolls
export const TAB_DRAG = {
  animation: 150,
  ghostClass: "drag-ghost",
  delay: 300,
  delayOnTouchOnly: true,
  touchStartThreshold: 5,
};
