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
  next_sale,
  on_sale_until,
  resolve,
  royal_of,
  type ShopOffer,
} from "@/Utils/Shop";
import { bundle_price, default_shop_settings } from "@/Utils/ShopSettings";

const equal = (got: unknown, want: unknown, name: string) =>
  equal_named(name, got, want);
const check = (cond: boolean, name: string) => check_named(name, cond);

const offer = (name: string) =>
  (OFFERS as ShopOffer[]).find((x) => x.name === name);

// the game's chests as the scanner opens them (checked in game: leapstone chest 20, pouch 1,000); the Level 1 chest
// holds a Level 2 with 50,000 gold more
const vestiges = resolve(
  offer("(Normal) Vestiges of the End Clear Pack").contents,
);
equal(
  vestiges.bag,
  {
    Gold: 100000,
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
  [["T4 Support Materials Selection Chest III", 15, 2]],
  "Vestiges breath selection",
);

// a chest chain of four, each with the same two selection chests (Abidos chest of 15, checked in game)
const path = resolve(offer("[Limited] Adventurer's Path Package").contents);
equal(path.bag, { Shards: 120000, Fusion: 600 }, "Adventurer's Path");
equal(
  path.selections.map((x) => x.count),
  [4, 4],
  "Adventurer's Path selections",
);

// a chest name shared by chests of different sizes goes by what the shop listed under it
const growth = resolve(offer("[Monthly] T4 Growth Support Pack").contents);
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
  resolve(offer("Harvest Paradise Pack").contents).bag,
  { Fusion: 2000 },
  "Harvest Paradise pack",
);
const neon = resolve(offer("Neon Gamer Pack").contents);
check(!honing(neon), "cosmetics are hidden");
equal(
  neon.others.map((x) => [x.name, x.count, x.art?.length]),
  [
    ["Mount: Neon Gaming Chair", 1, 2],
    ["Gamer Cahni Pet Selection Chest", 1, 2],
  ],
  "what is no material (a selection of pets too), with its title and art by id",
);

// each offer's art: its first item that has some
equal(
  growth.art?.split("@")[0],
  "shop_icon_8899",
  "a pack's art, a chest shared by title",
);
equal(vestiges.art?.split("@")[0], "use_14_63", "a pack's art, its chest");

// Mari's deals: once each since MARI_SINCE, on sale in the period that holds now
// deals as the scanner decodes them: the shop's name, and what it holds with ids
const pouches = {
  name: "Destiny Shard Pouch (S) [10]",
  crystals: 35,
  contents: [
    {
      name: "Destiny Shard Pouch (S)",
      id: 66130241,
      count: 10,
      contents: [{ name: "Destiny Shard", id: 18, count: 1000 }],
    },
  ],
};
const breath = {
  name: "Lava's Breath (Bound) [10]",
  crystals: 45,
  contents: [{ name: "Lava's Breath (Bound)", id: 66111031, count: 10 }],
};
const deals = mari_deals({
  "2026-11-01T06:00:00Z": [{ ...breath, name: "Old" }],
  "2026-12-06T06:00:00Z": [pouches, breath],
  "2026-12-06T18:00:00Z": [pouches],
});
equal(deals.length, 2, "deals before MARI_SINCE are left out, repeats once");
const at = Date.parse("2026-12-07T01:00:00Z");
equal(
  on_sale_until(deals[0], at),
  Date.parse("2026-12-07T06:00:00Z"),
  "on sale now",
);
equal(on_sale_until(deals[1], at), undefined, "sold before");

// her stock repeats after 14 days
const time = (iso: string) => Date.parse(iso);
equal(
  next_sale(deals[1], at),
  time("2026-12-20T06:00:00Z"),
  "back 14 days later",
);
equal(
  on_sale_until(deals[1], time("2026-12-20T07:00:00Z")),
  time("2026-12-20T18:00:00Z"),
  "an expected period counts as on sale",
);
equal(
  next_sale(deals[1], time("2026-12-21T00:00:00Z")),
  undefined,
  "nothing expected past 14 days after the newest read",
);
const cycle = (newest: (typeof breath)[]) =>
  mari_deals({
    "2026-12-06T06:00:00Z": [breath],
    "2026-12-06T18:00:00Z": [pouches],
    "2026-12-07T06:00:00Z": [breath],
    "2026-12-20T18:00:00Z": newest,
  }).find((deal) => deal.name === breath.name);
const later = time("2026-12-20T20:00:00Z");
equal(
  next_sale(cycle([pouches]), later),
  time("2026-12-21T06:00:00Z"),
  "the cycle holds",
);
equal(
  next_sale(cycle([breath]), later),
  undefined,
  "her stock changed: nothing expected",
);
equal(
  next_sale(
    mari_deals({
      "2026-12-06T06:00:00Z": [breath],
      "2026-12-20T06:00:00Z": [pouches],
    }).find((deal) => deal.name === breath.name),
    at,
  ),
  undefined,
  "a read period wins over the expected one",
);
equal(mari_deals({}), [], "no periods");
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

done();
