import { add_stack, type Bag, type ManifestChest, merge } from "./Chest";
import {
  add_loose,
  add_material,
  empty_content,
  type PageContent,
  ROSTER_WINDOWS,
  type SavedSlot,
} from "./Scans";
import ITEMS from "../../scanner_setup/templates/items.json";
import CHESTS from "../../scanner_setup/templates/chests.json";

// What the materials and chests of an inventory add up to, by the scanner's tables: which chest opens to what, and how
// what is inside is bound.

export const BAND_OF = { CharBound: 0, RosterBound: 1, Tradable: 2 };

export type ChestKind = "SelectOne" | "Random" | "ObtainAll";

// one row of scanner_setup/templates/chests.json; contents are title, amount, and the chest it is
type Opens = {
  id: number;
  title: string;
  icon: string;
  kind: ChestKind;
  contents: [string, number, number | null][];
  // how each content is bound, where one is gold or bound more loosely than to a character
  content_binds?: (string | null)[];
  // each content's chance in %, null for a certain one, where one only comes with a chance
  chances?: (number | null)[];
  // only there to tell a slot from the chest it is drawn like
  irrelevant?: boolean;
  top?: boolean;
  rarity?: string;
  binds?: string[];
};

const ICON_LABEL: Record<string, string> = {};
// An icon several materials are drawn with (the books) says nothing on its own: the tooltip
// says which, or the user does, picking one of these.
export const SHARED_ICONS: Record<string, string[]> = {};
// what a chest gives as currency, which no slot holds
const TITLE_LABEL: Record<string, string> = { Gold: "Gold", Silver: "Silver" };
for (const item of ITEMS as any[]) {
  if (item.label && item.title) TITLE_LABEL[item.title] = item.label;
  if (!item.label || !item.icon) continue;
  const labels = (ITEMS as any[])
    .filter((other) => other.icon === item.icon && other.label)
    .map((other) => other.label);
  if (new Set(labels).size === 1) ICON_LABEL[item.icon] = item.label;
  else SHARED_ICONS[item.icon] = [...new Set(labels)];
}
const SHARED_LABELS = new Set(Object.values(SHARED_ICONS).flat());
// every chest of the table, by id, without what it only gives with a chance: that counts once opened
const OPENS: Record<number, Opens> = Object.fromEntries(
  (CHESTS as any[]).map((chest) => {
    const certain = (_: unknown, at: number) => !chest.chances?.[at];
    return [
      chest.id,
      {
        ...chest,
        contents: chest.contents.filter(certain),
        content_binds: chest.content_binds?.filter(certain),
      },
    ];
  }),
);
// slot icon -> the titles of the chests drawn with it that open to something counted
export const CHEST_ICONS: Record<string, string[]> = {};
for (const chest of CHESTS as any[]) {
  if (!chest.top || chest.irrelevant) continue;
  const titles = (CHEST_ICONS[`${chest.icon}@${chest.rarity}`] ??= []);
  if (!titles.includes(chest.title)) titles.push(chest.title);
}

// An icon drawn for chests that open to different things says no more than a shared one: the
// user picks one of its groups, as "<icon>#<n>", and the edit keeps the group's chests.
export const CHEST_GROUPS: Record<string, number[][]> = {};
for (const chest of CHESTS as any[]) {
  if (!chest.top || chest.irrelevant) continue;
  const groups = (CHEST_GROUPS[`${chest.icon}@${chest.rarity}`] ??= []);
  const group = groups.find((ids) => same_as(ids[0]) === same_as(chest.id));
  if (group) group.push(chest.id);
  else groups.push([chest.id]);
}
for (const icon in CHEST_GROUPS)
  if (CHEST_GROUPS[icon].length < 2) delete CHEST_GROUPS[icon];

// what can be picked for an icon
export const choices = (icon: string) =>
  CHEST_GROUPS[icon]?.map((_, n) => `${icon}#${n}`) ?? [icon];

// a choice as the item it sets and, for a group, its chests
export function split_choice(choice: string) {
  const [item, n] = choice.split("#");
  return { item, group: n === undefined ? undefined : CHEST_GROUPS[item][+n] };
}

// the choice for an icon read as these chests, the icon itself while they span groups
export function choice_of(icon: string, variants: number[]) {
  const groups = CHEST_GROUPS[icon];
  const ids = variants.filter((id) => OPENS[id] && !OPENS[id].irrelevant);
  const n = groups?.findIndex((group) => ids.every((id) => group.includes(id)));
  return ids.length && n !== undefined && n >= 0 ? `${icon}#${n}` : icon;
}

// how these chests are bound, when all are bound one way; nothing bound to a character is in roster storage
export function bound_alike(variants: number[], window: string) {
  const binds = variants
    .flatMap((id) => OPENS[id]?.binds ?? [])
    .filter((x) => !ROSTER_WINDOWS.includes(window) || x !== "CharBound");
  return binds.length && binds.every((x) => x === binds[0]) ? binds[0] : null;
}

// what to call a slot's icon: a chest's is named after its art, which says nothing
export function item_name(choice: string | null) {
  if (!choice) return choice;
  const { item, group } = split_choice(choice);
  const titles = group ? titles_of(group) : CHEST_ICONS[item];
  if (!titles) return item;
  const more = titles.length > 2 ? ` and ${titles.length - 2} more` : "";
  const name = titles.slice(0, 2).join(" / ") + more;
  // groups of one icon can share titles, and then the first content tells them apart
  const alike = (CHEST_GROUPS[item] ?? []).filter(
    (other) => titles_of(other).join() === titles.join(),
  );
  const [title, amount] = OPENS[group?.[0]]?.contents[0] ?? [];
  return group && alike.length > 1 ? `${name} (${title} x${amount})` : name;
}
const titles_of = (group: number[]) => [
  ...new Set(group.map((id) => OPENS[id].title)),
];

// What a chest opens to, all the way down, as text, gold with how it is bound: two chests are the
// same to the manifest when this is.
function opens_to(id: number): string {
  const chest = OPENS[id];
  const contents = chest.contents.map(([title, amount, inner], at) =>
    inner
      ? [opens_to(inner), amount]
      : title === "Gold"
        ? [title, amount, chest.content_binds?.[at]]
        : [title, amount],
  );
  // the order they are listed in says nothing
  return JSON.stringify([
    chest.kind,
    contents.map((x) => JSON.stringify(x)).sort(),
  ]);
}

// the same, a chest that only holds one obtain-all chest being that one
function same_as(id: number): string {
  const chest = OPENS[id];
  const [only, ...rest] = chest.contents;
  const inner = only?.[2] ? OPENS[only[2]] : undefined;
  return chest.kind === "ObtainAll" &&
    !rest.length &&
    only[1] === 1 &&
    inner?.kind === "ObtainAll"
    ? same_as(inner.id)
    : opens_to(id);
}

// The one chest these are, as far as what they open to goes. Chests that list the same things
// can hold different chests inside, and then there is no telling.
export function settle(variants: number[]): Opens | undefined {
  const [first, ...rest] = variants;
  if (first === undefined) return undefined;
  const same = rest.every((other) => same_as(other) === same_as(first));
  return same ? OPENS[first] : undefined;
}

// The alternatives one row of a select-one chest stands for. A chest inside it is flattened: an
// obtain-all is its contents, a select-one is its own options.
function alternatives(
  title: string,
  amount: number,
  chest: number | null,
): Bag[] {
  if (TITLE_LABEL[title]) return [{ [TITLE_LABEL[title]]: amount }];
  const opens = chest ? OPENS[chest] : undefined;
  if (!opens || opens.kind === "Random") return [];
  const parts = opens.contents.map(([inner, each, id]) =>
    alternatives(inner, each * amount, id),
  );
  if (opens.kind === "SelectOne") return parts.flat();
  return [merge(parts.flatMap((part) => (part.length === 1 ? part : [])))];
}

/// the chests of the table still in the game data
const known = (variants: number[]) => variants.filter((id) => OPENS[id]);
export const all_irrelevant = (variants: number[]) =>
  variants.length > 0 && variants.every((id) => OPENS[id].irrelevant);

// a stack of a material, of a chest by its id, or of one that can't be told
export type Held = { band: number; amount: number } & (
  { label: string } | { chest: number } | { unknown: string }
);

export function add_up(held: Held[]): PageContent {
  const content = empty_content();
  const stacks = new Map<string, ManifestChest>();

  function group(
    chest: Opens,
    band: number,
    count: number,
    options: Bag[],
    obtain_all: boolean,
  ) {
    const { title, icon, rarity } = chest;
    // an obtain-all and a select-one are never one stack
    add_stack(
      stacks,
      {
        title,
        band,
        count,
        options,
        obtain_all,
        icons: [rarity ? `${icon}@${rarity}` : icon],
      },
      `${obtain_all}|`,
    );
  }

  // What is inside a chest takes the chest's band, or its own where it is bound more loosely. No
  // select-one of the table holds such a thing, or gold, so its options all take the chest's.
  function open(chest: Opens, count: number, band: number) {
    const { kind, title } = chest;
    if (kind === "Random") return add_loose(content.random, title, count);
    if (kind === "SelectOne") {
      // an option that is no material, or a chest of chance, is not offered
      const options = chest.contents.flatMap(([inner, each, id]) =>
        alternatives(inner, each, id),
      );
      if (options.length) group(chest, band, count, options, false);
      return;
    }
    // an obtain-all inside is part of this chest; any other chest inside is opened in turn
    const bags: Bag[] = [{}, {}, {}];
    const gather = (chest: Opens, times: number, band: number) => {
      chest.contents.forEach(([inner, each, id], at) => {
        const bind = BAND_OF[chest.content_binds?.[at] ?? ""];
        const own = Math.max(band, bind ?? 0);
        const label = TITLE_LABEL[inner];
        const opens = id ? OPENS[id] : undefined;
        if (label) bags[own][label] = (bags[own][label] ?? 0) + each * times;
        else if (opens?.kind === "ObtainAll") gather(opens, each * times, own);
        else if (opens) open(opens, each * times * count, own);
      });
    };
    gather(chest, 1, band);
    // listed once for each band it gives into
    bags.forEach((bag, own) => {
      if (Object.keys(bag).length) group(chest, own, count, [bag], true);
    });
  }

  for (const stack of held) {
    const { band, amount } = stack;
    if ("label" in stack) add_material(content, stack.label, band, amount);
    else if ("unknown" in stack)
      add_loose(content.unknown, stack.unknown, amount);
    else open(OPENS[stack.chest], amount, band);
  }
  content.chests = [...stacks.values()];
  return content;
}

// What saved or live slots of one page add up to, before conversion.
export const content_of = (saved: SavedSlot[]): PageContent =>
  add_up(saved.flatMap(held_in));

function held_in(slot: SavedSlot): Held[] {
  const { item, amount } = slot;
  const band = BAND_OF[slot.tradability ?? ""];
  if (!item || band === undefined) return [];
  // a shared icon set by hand is set to the material itself
  const label =
    slot.label ??
    ICON_LABEL[item] ??
    (SHARED_LABELS.has(item) ? item : undefined);
  if (label) return [{ label, band, amount }];
  if (!CHEST_ICONS[item]) return [];
  const variants = known(slot.variants);
  if (all_irrelevant(variants)) return [];
  const chest = settle(variants);
  // read, but as chests that hold different chests inside
  return chest
    ? [{ chest: chest.id, band, amount }]
    : [{ unknown: OPENS[variants[0]]?.title ?? item, band, amount }];
}
