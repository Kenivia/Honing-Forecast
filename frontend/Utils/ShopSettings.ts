// What the Choices page's Shop tab is set to (saved, global), and the Royal Crystal bundles' cash prices.

// Royal Crystal bundles and what they cost; null where unknown. Only the cash price of a Steam account's
// currency is shown in game.
export const BUNDLES = [1000, 2200, 5750, 12000];
export const CURRENCIES: Record<
  string,
  { symbol: string; prices: (number | null)[] }
> = {
  USD: { symbol: "$", prices: [9.99, 19.99, 49.99, 99.99] },
  EUR: { symbol: "€", prices: [9.99, 19.99, null, null] },
  GBP: { symbol: "£", prices: [null, null, null, null] },
  CAD: { symbol: "CA$", prices: [null, null, null, null] },
  AUD: { symbol: "A$", prices: [null, null, null, null] },
  NZD: { symbol: "NZ$", prices: [17, 33, 85, 170] },
  PLN: { symbol: "zł", prices: [null, null, null, null] },
  BRL: { symbol: "R$", prices: [null, null, null, null] },
  CHF: { symbol: "CHF ", prices: [null, null, null, null] },
  SEK: { symbol: "kr ", prices: [null, null, null, null] },
  NOK: { symbol: "kr ", prices: [null, null, null, null] },
  DKK: { symbol: "kr ", prices: [null, null, null, null] },
};

export interface ShopSettings {
  // paying with cash shows the Royal Crystal packages too
  cash: boolean;
  // gold per 100 Crystals; null: the exchange's
  gold_per_100: number | null;
  currency: string;
  bundle: number;
  // the bundle's cash price; null: the known one, if any
  price: number | null;
}
export const default_shop_settings = (): ShopSettings => ({
  cash: false,
  gold_per_100: null,
  currency: "USD",
  bundle: 1000,
  price: null,
});

// the bundle's price as typed, else as known
export const bundle_price = (settings: ShopSettings) =>
  settings.price ??
  CURRENCIES[settings.currency]?.prices[BUNDLES.indexOf(settings.bundle)] ??
  null;
