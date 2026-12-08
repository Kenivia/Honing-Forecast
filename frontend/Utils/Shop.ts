import SHOP_CHESTS from "@/Data/shop_chests.json";
import ITEMS from "../../scanner_setup/templates/items.json";
import type { Bag } from "./Chest";
import type { Choice } from "./Choices";
import { WORKER_URL } from "./Constants";

// The F4 shop's offers (Mari's Secret Shop and the Royal Crystal packages, as the market scanner reads them,
// GET /mari and /shop/<region>) turned into materials through the game's chests (shop_chests.py), and priced in
// gold or cash.

export interface ShopNode {
  name: string;
  count: number;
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
  { name: string; quantity: number; crystals: number }[]
>;

// Mari's deals seen from this period on are listed; move it to a content patch that changes her stock
export const MARI_SINCE = "2026-11-18T00:00:00Z";
export const MARI_PERIOD_MS = 12 * 3600 * 1000;

type Entry = [string | number | null, number, string];
const CHESTS = SHOP_CHESTS as unknown as Record<
  string,
  [string, boolean, Entry[], string | null]
>;
const bare = (title: string) => title.replace(/ /g, "");
const MATERIALS = new Map<string, string>([
  ...ITEMS.map((row): [string, string] => [bare(row.title), row.label]),
  ["Gold", "Gold"],
]);

// a name as read: "(Bound)" cut; a cut-off one ("...", or ".") matches the start of a title
const clean = (name: string) => name.replace(/\(Bound\)$/, "");
const same = (read: string, title: string) => {
  const cut = read.replace(/\.+$/, "");
  return cut === read ? read === title : title.startsWith(cut);
};
const BY_TITLE = Map.groupBy(Object.keys(CHESTS), (id) => CHESTS[id][0]);

// a material's label; a cut-off name ("Stone(B...") when every title it starts is one material
function material(name: string) {
  if (MATERIALS.has(name)) return MATERIALS.get(name);
  const cut = name.replace(/\.+$/, "");
  if (cut === name) return undefined;
  const start = cut.replace(/\([^)]*$/, "");
  const labels = new Set(
    [...MATERIALS]
      .filter(([title]) => title.startsWith(start))
      .map(([, label]) => label),
  );
  return labels.size === 1 ? [...labels][0] : undefined;
}

// The chest a name is: the parent's child of that title (null when that child opens to no material), else the
// only chest of that title, or several that hold the same.
function find(name: string, parent: Entry[] | null): string | null {
  if (parent) {
    const hit = parent.find(([, , title]) => same(name, title));
    if (hit) return typeof hit[0] === "number" ? String(hit[0]) : null;
  }
  const ids = [...BY_TITLE]
    .filter(([title]) => same(name, title))
    .flatMap(([, list]) => list);
  const kinds = new Set(ids.map((id) => JSON.stringify(CHESTS[id].slice(1))));
  return kinds.size === 1 ? ids[0] : null;
}

// One of a selection chest's options, for `count` of the chest.
export interface Selection {
  name: string;
  count: number;
  picks: { name: string; bag: Bag }[];
}
export interface Resolved {
  bag: Bag;
  selections: Selection[];
  others: string[];
  // what it looks like: "icon@rarity" of a chest, or a material's label
  chest_art?: string;
  label_art?: string;
}

const add = (bag: Bag, label: string, amount: number) =>
  (bag[label] = (bag[label] ?? 0) + amount);

function expand(id: string, times: number, out: Resolved) {
  const [title, select, contents] = CHESTS[id];
  if (select) {
    const known = out.selections.find((x) => x.name === title);
    if (known) return void (known.count += times);
    out.selections.push({
      name: title,
      count: times,
      picks: contents.map(([what, amount, name]) => {
        const pick: Resolved = { bag: {}, selections: [], others: [] };
        if (typeof what === "string") add(pick.bag, what, amount);
        else if (typeof what === "number") expand(String(what), amount, pick);
        return { name: `${name} x${amount}`, bag: pick.bag };
      }),
    });
    return;
  }
  for (const [what, amount, name] of contents) {
    if (typeof what === "string") add(out.bag, what, amount * times);
    else if (typeof what === "number")
      expand(String(what), amount * times, out);
    else out.others.push(`${name} x${amount * times}`);
  }
}

function walk(
  node: ShopNode,
  times: number,
  parent: Entry[] | null,
  out: Resolved,
) {
  const n = times * node.count;
  const name = clean(node.name);
  const label = material(name);
  if (label) return void add(out.bag, label, n);
  // the game's chest when it is known (the shop's rows can be cut off), else what the shop listed under it
  const id = find(name, parent);
  if (id) expand(id, n, out);
  else if (node.contents?.length)
    for (const child of node.contents) walk(child, n, null, out);
  else out.others.push(`${node.name} x${n}`);
}

export function resolve(contents: ShopNode[]): Resolved {
  const out: Resolved = { bag: {}, selections: [], others: [] };
  for (const node of contents) walk(node, 1, null, out);
  // the first item with art: a material's icon, else a chest's (chests sharing a title share their art)
  for (const node of contents) {
    const name = clean(node.name);
    out.label_art = material(name);
    if (out.label_art) break;
    out.chest_art = [...BY_TITLE]
      .filter(([title]) => same(name, title))
      .flatMap(([, ids]) => ids)
      .map((id) => CHESTS[id][3])
      .find(Boolean);
    if (out.chest_art) break;
  }
  return out;
}

// whether it gives a honing material (gold alone is not shown)
export const honing = (resolved: Resolved) =>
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
      worth_at(pick.bag, prices) > worth_at(all[best].bag, prices)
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

// "DestinyShardPouch(S)" as "Destiny Shard Pouch (S)"
export const spaced = (name: string) =>
  name.replace(/([a-z0-9)\]':])(?=[A-Z(\[])/g, "$1 ");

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
  name: string;
  quantity: number;
  crystals: number;
  // the periods it was sold in (ms)
  starts: number[];
}

// Every deal seen since MARI_SINCE once.
export function mari_deals(periods: MariResponse): MariDeal[] {
  const out = new Map<string, MariDeal>();
  for (const [start, deals] of Object.entries(periods)) {
    if (start < MARI_SINCE) continue;
    for (const deal of deals) {
      const key = `${deal.name}|${deal.quantity}|${deal.crystals}`;
      const known = out.get(key) ?? { ...deal, starts: [] };
      known.starts.push(Date.parse(start));
      out.set(key, known);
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

export const mari_offer = (deal: MariDeal): ShopOffer => ({
  source: "mari",
  name: deal.name,
  price: deal.crystals,
  currency: "blue",
  contents: [{ name: deal.name, count: deal.quantity }],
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
