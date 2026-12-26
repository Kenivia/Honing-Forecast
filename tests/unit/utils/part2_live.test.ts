// The deploy that turns Part 2 on: VITE_PART2_LIVE is read as the modules load.
import { existsSync, readFileSync } from "fs";
import {
  afterAll,
  beforeAll,
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from "vitest";
import LZString from "lz-string";
import { createPinia, setActivePinia } from "pinia";

vi.mock("@/../crates/wasm/pkg/hf_wasm.js", () => ({ default: vi.fn() }));
vi.mock("@/Components/Character/CharWorkerUtils", () => ({
  grid_change_callback: vi.fn(),
}));

let storage: typeof import("@/Stores/ConfigStorage");
let apply: typeof import("@/Components/Common/Uwuowo/ApplyResults");
let roster: typeof import("@/Stores/RosterConfig");
let payload: typeof import("@/WasmInterface/PayloadBuilder");
let grid: typeof import("@/Utils/StatusGrid");
beforeAll(async () => {
  vi.stubEnv("VITE_PART2_LIVE", "true");
  vi.resetModules();
  storage = await import("@/Stores/ConfigStorage");
  apply = await import("@/Components/Common/Uwuowo/ApplyResults");
  roster = await import("@/Stores/RosterConfig");
  payload = await import("@/WasmInterface/PayloadBuilder");
  grid = await import("@/Utils/StatusGrid");
});
// the worker goes on to other files
afterAll(() => {
  vi.unstubAllEnvs();
});
beforeEach(() => {
  localStorage.clear();
  setActivePinia(createPinia());
});

const row = (done: number, want = done) =>
  Array.from({ length: 25 }, (_, i) => (i < done ? 0 : i < want ? 1 : 2));
const levels = (profile: any, want = false) =>
  profile.normal_grid.map((cells) => grid.row_level(cells, want));
const adv = (cell: number) => Array(6).fill(Array(4).fill(cell));
const serca_gear = {
  tier: 1,
  normal_grid: [...Array(5).fill(row(15, 17)), row(20), row(12), row(0)],
  adv_grid: adv(0),
  keyed_upgrades: {},
};
// a V15 save: a Serca character and one left in the preview
const v15 = () =>
  structuredClone({
    version: 15,
    active_profile_index: 0,
    profiles: [
      {
        ...serca_gear,
        id: "a",
        char_name: "Main",
        roster_id: "r",
        bound_budgets: {
          values: {
            Red: 50,
            "Serca Red": 10,
            Leaps: 99,
            Gold: 5,
            "Life Red": 777,
          },
        },
        special_budget: { values: { "Special Leap": 9 } },
      },
      {
        id: "b",
        char_name: "Alt",
        roster_id: "r",
        tier: 2,
        normal_grid: [row(3, 9), ...Array(7).fill(row(0, 4))],
        adv_grid: adv(3),
        keyed_upgrades: {},
        part1: serca_gear,
      },
    ],
    roster_mats_owned: { r: { values: { Fusion: 11, "Lava's Breath": 6 } } },
    tradable_mats_owned: { r: { values: { "Serca Blue": 24 } } },
    all_regions: { r: "Custom" },
    mats_prices: {
      Custom: { values: { "Red x100": 200, "Serca Red x100": 800 } },
    },
  }) as any;

describe("the transfer", () => {
  it("turns every character's gear into slots", () => {
    const { profiles } = storage.import_config(JSON.stringify(v15()));
    expect(profiles.map((p) => p.tier)).toEqual([2, 2]);
    expect(levels(profiles[0])).toEqual([15, 15, 15, 15, 15, 20, 12, 0]);
    expect(levels(profiles[0], true)).toEqual([17, 17, 17, 17, 17, 20, 12, 0]);
    // from the gear, not the preview's grid, but wanting what the preview did
    expect(levels(profiles[1])).toEqual([15, 15, 15, 15, 15, 20, 12, 0]);
    expect(levels(profiles[1], true)).toEqual([15, 15, 15, 15, 15, 20, 12, 4]);
    expect(profiles.every((p) => p.part1 === null)).toBe(true);
    const gear = [1750, 1750, 1750, 1750, 1750, 1785, 1785];
    expect(profiles.map((p) => p.part2_ilevels)).toEqual([gear, gear]);
  });

  it("converts the materials and empties the old ones", () => {
    const config = storage.import_config(JSON.stringify(v15()));
    const bound = config.profiles[0].bound_budgets.values;
    // what was typed in the preview is gone
    expect(bound["Life Red"]).toBe("4");
    expect(bound["Gold"]).toBe("5");
    for (const label of ["Red", "Serca Red", "Leaps"])
      expect(bound[label]).toBe("0");
    const owned = config.roster_mats_owned["r"].values;
    expect([owned["Lumenter Fusion"], owned["Great Ember"]]).toEqual([
      "2",
      "6",
    ]);
    expect(config.tradable_mats_owned["r"].values["Life Blue"]).toBe("4");
    expect(config.mats_prices.Custom.values["Life Red x1"]).toBe("40");
  });

  it("turns leapstones, shards and books into coins", () => {
    const coins = (region: string) => {
      const save = v15();
      save.all_regions.r = region;
      save.profiles[0].bound_budgets.values["Serca Leaps"] = 21;
      save.roster_mats_owned.r.values["Shards"] = 5000;
      save.tradable_mats_owned.r.values["12-15 Weapon"] = 1;
      const typed = (band: number, count: number) => ({
        key: `coins|${band}`,
        title: "Growth Coins",
        band,
        count,
        options: [{ "Growth Coin": 1 }],
        obtain_all: true,
      });
      save.profiles[0].chests = [typed(0, 1000)];
      save.roster_chests = { r: [typed(1, 1000)] };
      const config = storage.import_config(JSON.stringify(save));
      return [
        ...config.profiles.map((p) => p.chests),
        config.roster_chests["r"],
      ].map((chests) => chests.map((x) => x.count));
    };
    // 99 leapstones (19.8, rounded), 9 special leaps and 21 Serca leapstones; those typed in the preview are gone
    expect(coins("Custom")).toEqual([[20 + 90 + 21], [], [230]]);
    // real where Part 2 was already out
    expect(coins("kr")).toEqual([[1131], [], [1230]]);
  });

  it("adds to the new stock typed where Part 2 was already out", () => {
    const save = v15();
    save.all_regions.r = "kr";
    save.roster_mats_owned.r.values["Lumenter Fusion"] = 100;
    const config = storage.import_config(JSON.stringify(save));
    expect(config.profiles[0].bound_budgets.values["Life Red"]).toBe("781");
    const owned = config.roster_mats_owned["r"].values;
    expect(owned["Lumenter Fusion"]).toBe("102");
    expect(owned["Fusion"]).toBe("0");
    // the slots typed or fetched there are the real ones
    const [main, alt] = config.profiles;
    expect(levels(main)).toEqual([15, 15, 15, 15, 15, 20, 12, 0]);
    expect(levels(alt)).toEqual([3, 0, 0, 0, 0, 0, 0, 0]);
    expect(levels(alt, true)).toEqual([9, 4, 4, 4, 4, 4, 4, 4]);
    expect(alt.part1).toBe(null);
  });

  it("happens once on load and keeps the save from before", () => {
    const old = v15();
    localStorage.setItem(
      "HF_CONFIG_V15_COMPRESSED",
      LZString.compressToUTF16(JSON.stringify(old)),
    );
    const config = storage.load_roster_config();
    expect(storage.STORAGE_KEY).toBe("HF_CONFIG_V16_COMPRESSED");
    expect(localStorage.getItem("HF_CONFIG_V15_COMPRESSED")).toBe(null);
    expect(JSON.parse(storage.before_part2_backup())).toEqual(old);
    storage.write_state({ roster_config: config });
    const again = storage.load_roster_config();
    expect(storage.export_config(again)).toBe(storage.export_config(config));
    storage.dismiss_before_part2();
    expect(localStorage.getItem("hf_before_part2")).toBe(null);
  });

  for (const file of ["V14 config.json", "v13 config.json", "v12 config.json"])
    it.skipIf(!existsSync(`tests/${file}`))(
      `takes a real save, ${file}`,
      () => {
        const config = storage.import_config(
          readFileSync(`tests/${file}`, "utf8"),
        );
        expect(config.profiles.every((p) => p.tier === 2)).toBe(true);
        const text = storage.export_config(config);
        expect(storage.export_config(storage.import_config(text))).toBe(text);
      },
    );
});

describe("after it", () => {
  it("starts new characters in Part 2", () => {
    const profile = roster.useRosterStore().active_profile;
    expect(profile.tier).toBe(2);
    expect(levels(profile)).toEqual(Array(8).fill(0));
  });

  it("only raises slots from a fetch of the old gear", () => {
    const profile = roster.useRosterStore().active_profile;
    profile.normal_grid[0] = row(20, 22);
    const piece = { plus_n: 18, ilevel: 1765, tier: 1, adv: NaN };
    apply.apply_results(profile, Array(7).fill(piece), true);
    expect(levels(profile)).toEqual([20, 18, 18, 18, 18, 18, 18, 0]);
    expect(levels(profile, true)[0]).toBe(22);
    expect(profile.part2_ilevels).toEqual(Array(7).fill(1765));
    // a character with the new gear is taken as it is
    apply.apply_results(
      profile,
      Array(7).fill({ ...piece, ilevel: 1775, part2: true }),
      true,
    );
    expect(profile.part2_ilevels).toEqual(Array(7).fill(1775));
  });

  it("uses the market's prices and only the new stock", () => {
    const store = roster.useRosterStore();
    store.active_mats_prices.values["Life Red x1"] = "123";
    store.active_profile.bound_budgets.values["Red"] = "1000";
    const { materials } = payload.store_payload();
    expect(materials["Life Red"]).toMatchObject({
      bound: 0,
      market_price: 123,
      taxed_price: 116,
    });
  });
});
