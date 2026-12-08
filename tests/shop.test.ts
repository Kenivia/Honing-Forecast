import { check as check_named, done, equal as equal_named } from "./helpers";
// The F4 shop's offers as materials (through the game's chests), Mari's deals and the prices.
import OFFERS from "./shop_offers.json";
import {
  bag_with,
  best_pick,
  gold_of,
  honing,
  mari_deals,
  mari_offer,
  on_sale_until,
  resolve,
  royal_of,
  spaced,
  type ShopOffer,
} from "@/Utils/Shop";
import { bundle_price, default_shop_settings } from "@/Utils/ShopSettings";

const equal = (got: unknown, want: unknown, name: string) =>
  equal_named(name, got, want);
const check = (cond: boolean, name: string) => check_named(name, cond);

const offer = (name: string) =>
  (OFFERS as ShopOffer[]).find((x) => x.name === name);

// the game's chests win over the shop's cut-off rows (checked in game: leapstone chest 20, pouch 1,000)
const vestiges = resolve(offer("(Normal)VestigesoftheEndClearPack").contents);
equal(
  vestiges.bag,
  {
    Gold: 50000,
    "Serca Red": 10000,
    "Serca Blue": 30000,
    "Serca Leaps": 200,
    "Serca Fusion": 400,
    Shards: 100000,
  },
  "Vestiges (Normal) pack",
);
equal(
  vestiges.selections.map((x) => [x.name, x.count, x.picks.length]),
  [["T4SupportMaterialsSelectionChestIII", 15, 2]],
  "Vestiges breath selection",
);

// a chest chain of four, each with the same two selection chests (Abidos chest of 15, checked in game)
const path = resolve(offer("[Limited]Adventurer'sPath...").contents);
equal(path.bag, { Shards: 120000, Fusion: 600 }, "Adventurer's Path");
equal(
  path.selections.map((x) => x.count),
  [4, 4],
  "Adventurer's Path selections",
);

// a chest name shared by chests of different sizes goes by what the shop listed under it
const growth = resolve(offer("[Monthly]T4GrowthSupportPack").contents);
equal(
  growth.bag,
  { Leaps: 400, Fusion: 300, Shards: 100000 },
  "T4 growth pack",
);
equal(
  bag_with(growth, [1, 0]),
  { Leaps: 400, Fusion: 300, Shards: 100000, Blue: 25000, "Lava's Breath": 50 },
  "T4 growth pack with picks",
);
equal(
  best_pick(growth.selections[0], { Red: 1, Blue: 0.1 }),
  0,
  "the pick worth most at market prices",
);
equal(
  resolve(offer("HarvestParadisePack").contents).bag,
  { Fusion: 2000 },
  "Harvest Paradise pack",
);
check(
  !honing(resolve(offer("NeonGamerPack").contents)),
  "cosmetics are hidden",
);

// each offer's art: its first item that has some
equal(
  growth.chest_art?.split("@")[0],
  "shop_icon_8899",
  "a pack's art, a chest shared by title",
);
equal(
  vestiges.chest_art?.split("@")[0],
  "use_14_63",
  "a pack's art, its chest",
);

// Mari's deals: once each since MARI_SINCE, on sale in the period that holds now
const deals = mari_deals({
  "2026-11-01T06:00:00Z": [
    { name: "DestinyLeapstone(Bound)", quantity: 1, crystals: 1 },
  ],
  "2026-12-06T06:00:00Z": [
    { name: "DestinyShardPouch(S)", quantity: 10, crystals: 35 },
    { name: "Lava'sBreath(Bound)", quantity: 10, crystals: 45 },
  ],
  "2026-12-06T18:00:00Z": [
    { name: "DestinyShardPouch(S)", quantity: 10, crystals: 35 },
  ],
});
equal(deals.length, 2, "deals before MARI_SINCE are left out, repeats once");
const at = Date.parse("2026-12-07T01:00:00Z");
equal(
  on_sale_until(deals[0], at),
  Date.parse("2026-12-07T06:00:00Z"),
  "on sale now",
);
equal(on_sale_until(deals[1], at), undefined, "sold before");
equal(
  resolve(mari_offer(deals[0]).contents).bag,
  { Shards: 10000 },
  "shard pouches",
);
equal(
  resolve(mari_offer(deals[1]).contents).bag,
  { "Lava's Breath": 10 },
  "bound materials",
);

// prices: Royal Crystals at 238 per 100 Crystals
const blue = mari_offer(deals[0]);
equal(gold_of(blue, 16000, 238), 5600, "Crystals in gold");
equal(royal_of(blue, 238), 83.3, "Crystals in Royal Crystals");
equal(
  gold_of({ ...blue, currency: "royal", price: 2380 }, 16000, 238),
  160000,
  "Royal Crystals in gold",
);
equal(
  bundle_price({ ...default_shop_settings(), currency: "NZD", bundle: 2200 }),
  33,
  "a known price",
);
equal(
  bundle_price({ ...default_shop_settings(), currency: "GBP" }),
  null,
  "an unknown price",
);
equal(
  bundle_price({ ...default_shop_settings(), currency: "GBP", price: 8 }),
  8,
  "a typed price",
);
equal(
  spaced("DestinyShardPouch(S)"),
  "Destiny Shard Pouch (S)",
  "names spaced",
);

done();
