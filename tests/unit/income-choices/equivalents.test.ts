import { describe, expect, it } from "vitest";
import HELL from "@/Data/hell_keys.json";
import COMMUNITY from "@/Data/income_community.json";
import {
  default_ignored,
  drop_gold,
  equivalent,
  gem_lv10,
  ignored_text,
  named_gold,
  type EquivalentContext,
  type Equivalents,
} from "@/Utils/Equivalents";
import { auto_income, config_of } from "@/Utils/IncomeSources";
import { gold_with, resolve, type ShopNode } from "@/Utils/Shop";

// What gems, battle items, hell keys and brews count as (Utils/Equivalents.ts), and where it is used.
const search = (item: string, gem_level: number, buy_now: number) => ({
  at: "",
  item,
  gem_level,
  rows: [{ buy_now }],
});
const all = (value: boolean): Equivalents => ({
  gems: value,
  brilliant: value,
  battle_items: value,
  hell_keys: value,
  brews: value,
});
const ctx = (over: Partial<EquivalentContext> = {}): EquivalentContext => ({
  ignored: all(false),
  item_level: 1750,
  lv10: 2187_000,
  battle: { "splendid-dark-grenade": 300 },
  ...over,
});

describe("gem_lv10", () => {
  it("is Lv. 10 at the cheaper kind", () => {
    expect(
      gem_lv10([search("doomfire", 10, 500), search("blazing", 10, 400)]),
    ).toBe(400);
  });
  it("takes the other kind when one is missing", () => {
    expect(gem_lv10([search("doomfire", 10, 500)])).toBe(500);
  });
  it("else the highest level either kind is listed at, times 3 a level", () => {
    expect(
      gem_lv10([search("doomfire", 8, 50), search("blazing", 9, 200)]),
    ).toBe(600);
    expect(gem_lv10([])).toBeNull();
  });
  it("prices KR's single kind", () => {
    expect(gem_lv10([search("brilliant", 9, 100)])).toBe(300);
  });
});

describe("equivalent", () => {
  it("prices a gem as Lv. 10 / 3 a level, a gem chest as its gem", () => {
    expect(equivalent("Lv. 3 Doomfire Gem", ctx())).toEqual({
      bag: {},
      gold: 1000,
    });
    expect(equivalent("T4 Gem Chest (Lv. 3)", ctx())?.gold).toBe(1000);
    expect(equivalent("Lv. 8 Brilliant Gem", ctx())?.gold).toBe(243_000);
  });
  it("prices a bound battle item at the market's", () => {
    expect(equivalent("Splendid Dark Grenade (Bound)", ctx())?.gold).toBe(300);
  });
  it("gives a hell key's bag at the key tier, a brew one unrested run", () => {
    expect(
      equivalent(
        "Legendary Hell Key of Destiny Exchange Ticket (Season 4)",
        ctx(),
      ),
    ).toEqual({ bag: HELL["1750"].legendary, gold: 0 });
    expect(
      equivalent("Epic Hell Key of Destiny", ctx({ item_level: 1700 }))?.bag,
    ).toEqual(HELL["1700"].epic);
    expect(
      equivalent("Rare Hell Key of Destiny", ctx({ item_level: 1600 })),
    ).toBeUndefined();
    const rift = COMMUNITY.chaos.find((c) => c.item_level === 1750)!.bag;
    expect(
      equivalent("Aura of Resonance Recov. Brew (30 d.)", ctx())?.bag,
    ).toEqual(rift);
    expect(equivalent("Rest Bonus Recovery Brew", ctx())?.bag).toEqual(rift);
  });
  it("is nothing when ignored or without a price", () => {
    const off = ctx({ ignored: all(true) });
    for (const name of [
      "Lv. 3 Doomfire Gem",
      "Lv. 8 Brilliant Gem",
      "Splendid Dark Grenade",
      "Rare Hell Key of Destiny",
      "Rest Bonus Recovery Brew",
    ])
      expect(equivalent(name, off)).toBeUndefined();
    expect(
      equivalent("Lv. 3 Doomfire Gem", ctx({ lv10: null })),
    ).toBeUndefined();
    expect(equivalent("Splendid Sacred Bomb", ctx())).toBeUndefined();
    expect(equivalent("Mount: Neon Gaming Chair", ctx())).toBeUndefined();
  });
  it("reads a count", () => {
    expect(named_gold("Lv. 8 Brilliant Gem x5", ctx())).toBe(5 * 243_000);
    expect(named_gold("Elysian Attempt +1 x2", ctx())).toBe(0);
  });
  it("takes a drop range's middle", () => {
    expect(drop_gold("15-18 lvl-1", 19_683)).toBe(16.5);
    expect(drop_gold("7 lvl-3 gem chests", 2187_000)).toBe(7000);
    expect(drop_gold(undefined, 1)).toBe(0);
  });
});

describe("ignored_text", () => {
  const shop = ["gems", "battle_items", "hell_keys", "brews"] as const;
  it("says what the toggles do as they are set", () => {
    expect(ignored_text([...shop], default_ignored())).toBe(
      "Gems, hell keys and brews are considered with their gold price or average rewards and battle items are ignored.",
    );
    expect(ignored_text([...shop], all(true))).toBe(
      "Gems, battle items, hell keys and brews are ignored.",
    );
    expect(ignored_text(["brilliant"], all(false))).toBe(
      "Brilliant gems are considered with their gold price.",
    );
    expect(ignored_text([...shop], { ...all(true), brews: false })).toBe(
      "Brews are considered with their average rewards and gems, battle items and hell keys are ignored.",
    );
  });
});

describe("in the shop", () => {
  const node = (name: string, count: number, more: Partial<ShopNode> = {}) =>
    ({ name, id: 0, count, ...more }) as ShopNode;
  it("counts items as gold and materials, listed with what they counted as", () => {
    const rift = COMMUNITY.chaos.find((c) => c.item_level === 1750)!.bag;
    const resolved = resolve(
      [
        node("Splendid Dark Grenade (Bound)", 10),
        node("Rest Bonus Recovery Brew", 2),
      ],
      (name) => equivalent(name, ctx()),
    );
    expect(resolved.gold).toBe(3000);
    expect(resolved.bag.Shards).toBe(2 * rift.Shards);
    expect(resolved.others.map((o) => o.note)).toEqual([
      "≈ 3,000 gold",
      "as materials",
    ]);
    // without the lookup they are listed as they are
    expect(
      resolve([node("Rest Bonus Recovery Brew", 2)]).others[0].note,
    ).toBeUndefined();
  });
  it("a selection's pick carries its gold", () => {
    const resolved = resolve(
      [
        node("Battle Item Selection Chest", 3, {
          kind: "select",
          contents: [
            node("Splendid Dark Grenade", 5),
            node("Splendid Sacred Bomb", 5),
          ],
        }),
      ],
      (name) => equivalent(name, ctx()),
    );
    expect(resolved.selections[0].picks.map((p) => p.gold)).toEqual([1500, 0]);
    expect(gold_with(resolved, [0])).toBe(4500);
  });
});

describe("in the Auto income", () => {
  const config = { ...config_of({}, 1750), guardian: 2, cube: 0 };
  it("adds gems as tradable gold and hell keys as character-bound bags", () => {
    const off = auto_income(config, 1750, 1, 0);
    const on = auto_income(config, 1750, 1, 0, {
      ignored: all(false),
      lv10: 19_683,
    });
    // Guardian's Shade II: 11-12 lvl-1 a run, 2 runs
    const guardian = (r: typeof on) =>
      r.sources.find((s) => s.key === "guardian")!.weekly[2].Gold ?? 0;
    expect(guardian(off)).toBe(0);
    expect(guardian(on)).toBe(23);
    const hell = (r: typeof on) => r.sources.find((s) => s.key === "hell")!;
    expect(hell(off).weekly[0]).toEqual({});
    expect(hell(on).weekly[0]["Serca Red"]).toBeCloseTo(
      3 * HELL["1750"].rare["Serca Red"],
    );
  });
});
