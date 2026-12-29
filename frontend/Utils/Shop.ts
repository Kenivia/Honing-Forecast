import SHOP_ITEMS from "@/Data/shop_items.json";
import ITEMS from "../../scanner_setup/templates/items.json";
import type { Bag } from "./Chest";
import type { Choice } from "./Choices";
import { WORKER_URL } from "./Constants";
import type { Equivalent } from "./Equivalents";

// The F4 shop's offers (Mari's Secret Shop and the Royal Crystal packages, GET /mari and /shop/<region>) turned into
// materials, and priced in gold or cash. Both hold the game's titles, every entry with
// its id (an Item id, or a currency's Money id) and the contents of its chests, a chest's kind when not obtain all.

export interface ShopNode {
  name: string;
  id: number;
  count: number;
  kind?: "select" | "random";
  contents?: ShopNode[];
  partial?: boolean;
}
export interface ShopOffer {
  source: "mari" | "shop";
  name: string;
  price: number;
  currency: "blue" | "royal";
  contents: ShopNode[];
}
interface ShopResponse {
  gold_per_100_crystals: number | null;
  royal_per_100_crystals: number;
  offers: ShopOffer[];
}
type MariResponse = Record<
  string,
  { name: string; crystals: number; contents: ShopNode[] }[]
>;

// Mari's deals seen from this period on are listed; move it to a content patch that changes her stock
export const MARI_SINCE = "2026-11-18T00:00:00Z";
export const MARI_PERIOD_MS = 12 * 3600 * 1000;
// her stock repeats after this long
const MARI_CYCLE_MS = 14 * 24 * 3600 * 1000;

const MATERIALS = new Map<string, string>([
  ...ITEMS.map((row): [string, string] => [row.title, row.label]),
  ["Gold", "Gold"],
]);
const material = (name: string) =>
  MATERIALS.get(name.replace(/ \(Bound\)$/, ""));
// an item's title and art ("icon@rarity" or null) by id (scripts/game_files/shop_items.py)
const ITEM_INFO = SHOP_ITEMS as unknown as Record<
  string,
  [string, string | null]
>;

// One of a selection chest's options, for `count` of the chest.
export interface Selection {
  name: string;
  count: number;
  picks: { name: string; bag: Bag; gold: number }[];
}
export interface Resolved {
  bag: Bag;
  selections: Selection[];
  // what is not a material: a random chest, a chest listed partial, anything else
  others: Other[];
  // what the items counted as gold (Equivalents.ts) are worth, as tradable gold
  gold: number;
  // what it looks like: an item's "icon@rarity", or a material's label
  art?: string;
  label_art?: string;
}

// [icon, rarity] when it has art
export interface Other {
  name: string;
  count: number;
  art?: string[];
  // what it was counted as, when it was (Equivalents.ts)
  note?: string;
}
const other = (node: ShopNode, count: number): Other => {
  const [name, art] = ITEM_INFO[node.id] ?? [node.name, null];
  return { name, count, art: art?.split("@") };
};

const add = (bag: Bag, label: string, amount: number) =>
  (bag[label] = (bag[label] ?? 0) + amount);

// what an item counts as, when its toggle is on (Equivalents.ts)
export type Equivalence = (name: string) => Equivalent | undefined;
const empty = (): Resolved => ({
  bag: {},
  selections: [],
  others: [],
  gold: 0,
});

// An item counted as gold or materials (`equivalent`) is that, listed with what it counted as. A selection chest's
// contents are its picks, when one gives something (else it is listed as it is); a random one is not opened (the client
// has no odds for it); any other chest's contents are all given.
function walk(
  node: ShopNode,
  times: number,
  out: Resolved,
  equivalent?: Equivalence,
) {
  const n = times * node.count;
  const label = material(node.name);
  if (label) return void add(out.bag, label, n);
  const counted = equivalent?.(node.name);
  if (counted) {
    for (const [l, amount] of Object.entries(counted.bag))
      add(out.bag, l, amount * n);
    out.gold += counted.gold * n;
    const note = counted.gold
      ? `≈ ${Math.round(counted.gold * n).toLocaleString("en-US")} gold`
      : "as materials";
    return void out.others.push({ ...other(node, n), note });
  }
  const contents = node.contents ?? [];
  if (node.kind === "select" && contents.length) {
    const known = out.selections.find((x) => x.name === node.name);
    if (known) return void (known.count += n);
    const picks = contents.map((child) => {
      const pick = empty();
      walk(child, 1, pick, equivalent);
      return {
        name: `${child.name} x${child.count}`,
        bag: pick.bag,
        gold: pick.gold,
      };
    });
    if (picks.some((pick) => Object.keys(pick.bag).length || pick.gold))
      out.selections.push({ name: node.name, count: n, picks });
    else out.others.push(other(node, n));
  } else if (node.kind !== "random" && contents.length)
    for (const child of contents) walk(child, n, out, equivalent);
  else out.others.push(other(node, n));
}

export function resolve(
  contents: ShopNode[],
  equivalent?: Equivalence,
): Resolved {
  const out = empty();
  for (const node of contents) walk(node, 1, out, equivalent);
  // the first item with art: a material's icon, else its own
  for (const node of contents) {
    out.label_art = material(node.name);
    if (out.label_art) break;
    out.art = ITEM_INFO[node.id]?.[1] ?? undefined;
    if (out.art) break;
  }
  return out;
}

// whether it gives a honing material or something counted as gold (gold alone is not shown)
export const honing = (resolved: Resolved) =>
  resolved.gold > 0 ||
  resolved.selections.some((x) => x.picks.some((p) => p.gold > 0)) ||
  [
    resolved.bag,
    ...resolved.selections.flatMap((x) => x.picks.map((p) => p.bag)),
  ].some((bag) => Object.keys(bag).some((label) => label !== "Gold"));

// the pick worth most at market prices
export const best_pick = (
  selection: Selection,
  prices: Record<string, number>,
) =>
  selection.picks.reduce(
    (best, pick, index, all) =>
      worth_at(pick.bag, prices) + pick.gold >
      worth_at(all[best].bag, prices) + all[best].gold
        ? index
        : best,
    0,
  );
const worth_at = (bag: Bag, prices: Record<string, number>) =>
  Object.entries(bag).reduce(
    (sum, [label, amount]) =>
      sum + amount * (label === "Gold" ? 1 : (prices[label] ?? 0)),
    0,
  );

// what it gives with these picks
export function bag_with(resolved: Resolved, picks: number[]): Bag {
  const bag = { ...resolved.bag };
  resolved.selections.forEach((selection, index) => {
    for (const [label, amount] of Object.entries(
      selection.picks[picks[index]].bag,
    ))
      add(bag, label, amount * selection.count);
  });
  return bag;
}
// the gold counted with these picks
export const gold_with = (resolved: Resolved, picks: number[]) =>
  resolved.selections.reduce(
    (sum, selection, index) =>
      sum + selection.picks[picks[index]].gold * selection.count,
    resolved.gold,
  );

// one offer as a choice of taking it; its materials are roster bound
export const as_shop_choice = (
  key: string,
  title: string,
  bag: Bag,
): Choice => ({
  id: `shop ${key}`,
  group: "Shop",
  title,
  band: 1,
  options: [bag],
});

// Royal Crystals and gold of a price
export const royal_of = (offer: ShopOffer, royal_per_100: number) =>
  offer.currency === "royal"
    ? offer.price
    : (offer.price * royal_per_100) / 100;
export const gold_of = (
  offer: ShopOffer,
  gold_per_100: number,
  royal_per_100: number,
) =>
  ((offer.currency === "blue"
    ? offer.price
    : (offer.price * 100) / royal_per_100) *
    gold_per_100) /
  100;

export interface MariDeal {
  // the quantity in brackets: "Honor Shard Pouch (L) [30]"
  name: string;
  crystals: number;
  contents: ShopNode[];
  // the periods it was sold in, then those it is expected in (ms)
  starts: number[];
}

// Every deal seen since MARI_SINCE once. The 14 days after the newest period read are expected to repeat the 14 before
// it, unless that period itself did not (a patch changed her stock).
export function mari_deals(periods: MariResponse): MariDeal[] {
  const deal_key = (deal: { name: string; crystals: number }) =>
    `${deal.name}|${deal.crystals}`;
  const read = new Map(
    Object.entries(periods)
      .filter(([start]) => start >= MARI_SINCE)
      .map(([start, deals]) => [Date.parse(start), deals]),
  );
  const out = new Map<string, MariDeal>();
  const add = (start: number, deals: MariResponse[string]) => {
    for (const deal of deals) {
      const known = out.get(deal_key(deal)) ?? { ...deal, starts: [] };
      known.starts.push(start);
      out.set(deal_key(deal), known);
    }
  };
  for (const [start, deals] of read) add(start, deals);

  const newest = Math.max(...read.keys());
  const stock = (start: number) => read.get(start)?.map(deal_key).sort().join();
  const before = stock(newest - MARI_CYCLE_MS);
  if (before === undefined || before === stock(newest)) {
    for (const [start, deals] of read) {
      if (start > newest - MARI_CYCLE_MS) add(start + MARI_CYCLE_MS, deals);
    }
  }
  return [...out.values()];
}

// when the period selling it now ends, if one does
export const on_sale_until = (deal: MariDeal, now: number) => {
  const start = deal.starts.find(
    (start) => start <= now && now < start + MARI_PERIOD_MS,
  );
  return start === undefined ? undefined : start + MARI_PERIOD_MS;
};

// when it is next expected on sale, if known
export const next_sale = (deal: MariDeal, now: number) =>
  deal.starts.find((start) => start > now);

export const mari_offer = (deal: MariDeal): ShopOffer => ({
  source: "mari",
  name: deal.name,
  price: deal.crystals,
  currency: "blue",
  contents: deal.contents,
});

// regions the shop is read in
export const SHOP_REGIONS = ["nae", "euc"];

// once a session per region
const fetched = new Map<string, Promise<[ShopResponse, MariResponse]>>();
export function fetch_shop(region: string) {
  if (!fetched.has(region)) {
    const get = (path: string) =>
      fetch(`${WORKER_URL}${path}`).then((r) => {
        if (!r.ok) throw new Error(`${path}: ${r.status}`);
        return r.json();
      });
    const both = Promise.all([get(`/shop/${region}`), get("/mari")]);
    // a failure is tried again next time
    both.catch(() => fetched.delete(region));
    fetched.set(region, both);
  }
  return fetched.get(region);
}
