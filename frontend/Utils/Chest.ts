import {
  COIN,
  COIN_LOT,
  COIN_RATES,
  COIN_SHOP,
  CONVERTIBLE_MATERIALS,
  MATERIALS,
  PART2,
  PART2_SOURCES,
  SPECIAL_LEAP_LABELS,
} from "./Constants";

export type Bag = Record<string, number>; // label -> amount

// One stack of identical chests. An option is what one chest gives when it is picked; an
// obtain-all chest is a chest with one option.
export interface Chest {
  key: string;
  title: string;
  band: number;
  count: number;
  options: Bag[];
  // the art each chest of the stack is drawn with, as icon@rarity; none for one added by hand
  icons?: string[];
  // of the stack of Growth Coins: all of them, those short of a lot too
  coins?: number;
}

// A stack as the scanner found it, with both tiers in it.
export interface ManifestChest extends Chest {
  obtain_all: boolean;
}

export function merge(bags: Bag[]): Bag {
  const out: Bag = {};
  for (const bag of bags) {
    for (const [label, amount] of Object.entries(bag)) {
      out[label] = (out[label] ?? 0) + amount;
    }
  }
  return out;
}

export const total = (bag: Bag) =>
  Object.values(bag).reduce((sum, amount) => sum + amount, 0);

export const amount_text = (amount: number) =>
  amount.toLocaleString("en-US", { maximumFractionDigits: 1 });

// by tier: what a lower tier's material becomes, and how many of it make one
const INTO: Record<string, [string, number]>[] = [
  {},
  Object.fromEntries(
    CONVERTIBLE_MATERIALS.map((mat) => [
      mat.from.label,
      [mat.label, mat.from.ratio],
    ]),
  ),
  Object.fromEntries(
    Object.entries(PART2_SOURCES).flatMap(([label, sources]) =>
      sources.map(([source, ratio]) => [source, [label, ratio]]),
    ),
  ),
];

// Lower tiers' materials as the tier's they convert to. Not rounded: a count multiplies it later.
const to_tier = (option: Bag, tier: number): Bag =>
  merge(
    Object.entries(option).map(([label, amount]) => {
      const [into, ratio] = INTO[tier][label] ?? [label, 1];
      return { [into]: amount / ratio };
    }),
  );
export const to_serca = (option: Bag): Bag => to_tier(option, 1);

// Growth Coins as chests. Those typed in are stored as a chest of one coin each, one per character and one
// per roster; all that can be spent is a stack of COIN_LOTs, opened as one of the shop's offers.
const COINS_KEY = "coins";
export const is_coins = (chest: Chest) => chest.key.startsWith(COINS_KEY);
export const coin_chest = (band: number, count: number): ManifestChest => ({
  key: `${COINS_KEY}|${band}`,
  title: "Growth Coins",
  band,
  count,
  options: [{ [COIN]: 1 }],
  obtain_all: true,
});

// the coins a material of the band turns into
const coin_rate = (label: string, band: number) =>
  COIN_RATES[label]?.[band === 2 || (band === 1 && label === "Shards") ? 1 : 0];

// The coins a stock turns into, per band and material, each rounded. Special leaps count from the free taps alone: the scanner's
// export writes them to the bands too.
export function stock_coins(bands: Bag[], special: Bag = {}): Bag[] {
  return bands.map((stock, band) => {
    const own = Object.entries(stock).filter(
      ([label]) => !SPECIAL_LEAP_LABELS.includes(label),
    );
    return Object.fromEntries(
      [...own, ...(band ? [] : Object.entries(special))]
        .map(([label, amount]): [string, number] => [
          label,
          Math.round((coin_rate(label, band) ?? 0) * amount),
        ])
        .filter(([, coins]) => coins),
    );
  });
}

const to_coins = (option: Bag, band: number): Bag =>
  merge(
    Object.entries(option).map(([label, amount]) => {
      const rate = coin_rate(label, band);
      return rate ? { [COIN]: amount * rate } : { [label]: amount };
    }),
  );

// an option as what its coins can buy
function spend_coins({ [COIN]: coins, ...rest }: Bag): Bag[] {
  if (!coins) return [rest];
  return COIN_SHOP.map((offer) =>
    merge([
      rest,
      Object.fromEntries(
        Object.entries(offer).map(([label, amount]) => [
          label,
          (amount * coins) / COIN_LOT,
        ]),
      ),
    ]),
  );
}

// the same options whatever order they, or the things in them, were listed in
const sorted = (options: Bag[]): Bag[] =>
  options
    .map((bag) =>
      Object.fromEntries(
        Object.entries(bag).sort(([a], [b]) => (a < b ? -1 : 1)),
      ),
    )
    .sort((a, b) => (JSON.stringify(a) < JSON.stringify(b) ? -1 : 1));

// Adds a stack to the one that gives the same, if there is one: counts summed, titles joined.
// `kind` keeps apart stacks that are not to be one although they give the same.
export function add_stack<T extends Chest>(
  stacks: Map<string, T>,
  chest: Omit<T, "key">,
  kind = "",
) {
  const options = sorted(chest.options);
  const key = `${kind}${chest.band}|${JSON.stringify(options)}`;
  const old = stacks.get(key);
  if (!old) return void stacks.set(key, { ...chest, key, options } as T);
  old.count += chest.count;
  old.icons = [...new Set([...(old.icons ?? []), ...(chest.icons ?? [])])];
  if (!old.title.split(" / ").includes(chest.title))
    old.title += ` / ${chest.title}`;
}

// a gives at least what b does, label for label over both (a cost is negative)
const covers = (a: Bag, b: Bag) =>
  Object.keys({ ...a, ...b }).every(
    (label) => (a[label] ?? 0) >= (b[label] ?? 0),
  );

// without the options that another is at least as good as; of two alike the first stays
const undominated = (bags: Bag[]) =>
  bags.filter(
    (bag, at) =>
      !bags.some(
        (other, index) =>
          index !== at &&
          covers(other, bag) &&
          (index < at || !covers(bag, other)),
      ),
  );

// The stacks as a character of this tier takes them: T4 materials as Serca ones for a Serca
// character, both as Part 2 ones in Part 2, nothing of the other tier, and no option that another is at least as good as.
// Stacks that come out alike are one, keyed by what they give. In Part 2 the coins of chests with no choice
// join `coins`, those of the stock, in one stack, the last.
export function process_chests(
  chests: ManifestChest[],
  tier: number,
  coins = 0,
): Chest[] {
  const out = new Map<string, Chest>();
  for (const chest of chests) {
    const converted =
      tier === 1 &&
      chest.options.some((option) =>
        Object.keys(option).some((label) => INTO[1][label]),
      );
    // a material converted to Serca is roster bound at best, and a stack has one band
    let band = converted ? Math.min(chest.band, 1) : chest.band;
    const bags = chest.options
      .map((option) =>
        Object.fromEntries(
          Object.entries(
            tier === PART2
              ? to_coins(to_tier(option, tier), chest.band)
              : to_tier(option, tier),
          ).filter(
            ([label]) =>
              MATERIALS[label]?.tiers.includes(tier) ||
              (tier === PART2 && label === COIN),
          ),
        ),
      )
      .filter((bag) => Object.keys(bag).length);
    let options = undominated(bags);
    if (options.length === 1 && options[0][COIN]) {
      const { [COIN]: each, ...rest } = options[0];
      coins += Math.round(each * chest.count);
      options = Object.keys(rest).length ? [rest] : [];
    } else if (options.some((option) => option[COIN])) {
      // what coins buy is character bound, and a stack has one band
      band = 0;
      options = undominated(options.flatMap(spend_coins));
    }
    if (options.length)
      add_stack(out, {
        title: chest.title,
        band,
        count: chest.count,
        options,
        icons: chest.icons,
      });
  }
  const lots = Math.floor(coins / COIN_LOT);
  if (lots)
    out.set(COINS_KEY, {
      key: COINS_KEY,
      title: "Growth Coins",
      band: 0,
      count: lots,
      options: COIN_SHOP,
      coins,
    });
  return [...out.values()];
}

// Per label and band, what the chests give opened as the states say, floored as Rust does. A
// missing or unfitting state puts every chest on the first option, also as Rust does.
// a state Rust takes: one count per option, summing to the stack's count
export const state_fits = (chest: Chest, state?: number[]) =>
  state?.length === chest.options.length &&
  state.reduce((a, b) => a + b, 0) === chest.count;

export function chest_gains(
  chests: Chest[],
  states?: Map<string, number[]>,
): Record<string, number[]> {
  const out: Record<string, number[]> = {};
  for (const chest of chests) {
    let state = states?.get(chest.key);
    if (!state_fits(chest, state))
      state = chest.options.map((_, index) => (index ? 0 : chest.count));
    chest.options.forEach((option, index) => {
      for (const [label, amount] of Object.entries(option)) {
        out[label] ??= [0, 0, 0];
        out[label][chest.band] += amount * state[index];
      }
    });
  }
  for (const gains of Object.values(out)) {
    gains.forEach((x, band) => (gains[band] = Math.floor(x + 1e-6)));
  }
  return out;
}
