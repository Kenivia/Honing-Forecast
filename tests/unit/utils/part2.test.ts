// Part 2 as a preview (VITE_PART2_LIVE off, the default).
import { beforeEach, describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";

vi.mock("@/../crates/wasm/pkg/hf_wasm.js", () => ({ default: vi.fn() }));
vi.mock("@/Components/Character/CharWorkerUtils", () => ({
  grid_change_callback: vi.fn(),
}));

import { fresh_profile_id, useRosterStore } from "@/Stores/RosterConfig";
import type { CharProfile } from "@/Stores/CharacterProfile";
import { from_saved, to_saved } from "@/Stores/SavedConfig";
import {
  apply_remaining_mats,
  deduct,
} from "@/Components/Character/Instructions/Details/NormalDetails/SuccessUtils";
import CoinTip from "@/Components/Character/CoinTip.vue";
import PriceTip from "@/Components/Character/MaterialDist/PriceTip.vue";
import { toggle_preview } from "@/Components/Character/StatusInput/StatusInputUtil";
import { apply_results } from "@/Components/Common/Uwuowo/ApplyResults";
import { coin_chest, process_chests } from "@/Utils/Chest";
import { bundle_key, RUST_LABELS } from "@/Utils/Constants";
import { ilevel } from "@/Utils/HoningUtil";
import { grids_to_keyed, UpgradeStatus } from "@/Utils/KeyedUpgrades";
import { piece_grade, transfer_piece } from "@/Utils/Part2";
import { snapshot_of } from "@/Utils/Scans";
import { apply_done_want, row_level } from "@/Utils/StatusGrid";
import { store_payload } from "@/WasmInterface/PayloadBuilder";

let store: ReturnType<typeof useRosterStore>;
let profile: CharProfile;
beforeEach(() => {
  setActivePinia(createPinia());
  store = useRosterStore();
  profile = store.active_profile;
});

const rekey = () =>
  (profile.keyed_upgrades = grids_to_keyed(
    profile.normal_grid,
    profile.adv_grid,
    profile.keyed_upgrades,
    profile.tier,
  ));
// a Serca character: armour +15 wanting +17, weapon +20, vambrace +12 wanting +14
function serca() {
  profile.tier = 1;
  for (let piece = 0; piece < 5; piece++)
    apply_done_want(15, 17, profile.normal_grid[piece]);
  apply_done_want(20, 20, profile.normal_grid[5]);
  apply_done_want(12, 14, profile.normal_grid[6]);
  profile.adv_grid.forEach((row) => row.fill(UpgradeStatus.Done));
  rekey();
  profile.keyed_upgrades["0,15,true,1"].starting_artisan = 0.42;
}
// a T4 helmet at +20 with 3 advanced steps, wanting +22 and the 4th
function t4() {
  profile.tier = 0;
  for (const row of profile.adv_grid) row.fill(UpgradeStatus.NotYet);
  for (const row of profile.normal_grid) apply_done_want(10, 10, row, true);
  for (const piece of [6, 7]) apply_done_want(0, 0, profile.normal_grid[piece]);
  apply_done_want(20, 22, profile.normal_grid[0], false, 10);
  profile.adv_grid[0] = [0, 0, 0, 1];
  rekey();
}
const levels = (want: boolean) =>
  profile.normal_grid.map((row) => row_level(row, want));

describe("transfer_piece", () => {
  const becomes = (...args: Parameters<typeof transfer_piece>) => {
    const { slot, ilevel } = transfer_piece(...args);
    return [slot, ilevel];
  };
  it("gives one slot level per 5 item levels past 1675", () => {
    expect([11, 18, 25].map((n) => transfer_piece(1, n, NaN).slot)).toEqual([
      11, 18, 25,
    ]);
    expect(becomes(0, 20, 40)).toEqual([11, 1730]);
    expect(becomes(0, 25, 40)).toEqual([16, 1755]);
    // 1724: the slot counts whole levels, the gear goes up to the next 5
    expect(becomes(0, 20, 34)).toEqual([9, 1725]);
    expect(becomes(0, 10, 0)).toEqual([0, 1675]);
  });
  it("raises the item level of the top gear", () => {
    expect(
      [19, 20, 21, 22, 23, 24, 25].map((n) => transfer_piece(1, n, NaN).ilevel),
    ).toEqual([1770, 1785, 1790, 1795, 1800, 1810, 1815]);
  });
  it("takes a sidereal weapon by the official table, with Ella 2 unless known", () => {
    const of = (level: number, ilevel: number | null) =>
      becomes(0, 25, 40, { level, ilevel });
    expect([6, 7, 8, 9, 10].map((n) => of(n, null)[0])).toEqual([
      9, 12, 18, 22, 25,
    ]);
    expect(of(7, 1785)).toEqual([14, 1735]);
    expect(of(8, 1645)).toEqual([11, 1625]);
    expect(of(9, 1800)).toEqual([25, 1840]);
  });
});

describe("the preview", () => {
  it("shows a Serca character's slots, wants and artisan", () => {
    serca();
    toggle_preview(profile);
    expect(profile.tier).toBe(2);
    expect(levels(false)).toEqual([15, 15, 15, 15, 15, 20, 12, 0]);
    expect(levels(true)).toEqual([17, 17, 17, 17, 17, 20, 14, 0]);
    expect(profile.keyed_upgrades["0,15,true,2"].starting_artisan).toBe(0.42);
    expect(Object.keys(profile.keyed_upgrades)).toHaveLength(12);
  });

  it("counts a T4 piece's advanced honing, the step in progress too", () => {
    apply_done_want(20, 22, profile.normal_grid[0]);
    profile.adv_grid[0] = [0, 0, 0, 1];
    rekey();
    // 5 of the last step's 10 levels
    profile.keyed_upgrades["0,3,false,0"].adv_progress = [50, 0, false, false];
    toggle_preview(profile);
    // 1590 + 100 + 35 done, 1590 + 110 + 40 wanted
    expect([levels(false)[0], levels(true)[0]]).toEqual([10, 13]);
  });

  it("leaves everything as it was when nothing was changed", () => {
    for (const setup of [serca, t4]) {
      setup();
      const before = JSON.stringify(to_saved(store.roster_config).profiles[0]);
      toggle_preview(profile);
      toggle_preview(profile);
      const after = to_saved(store.roster_config).profiles[0];
      expect(JSON.stringify({ ...after, part2_wants: null })).toBe(before);
      profile.part2_wants = null;
    }
  });

  it("shares a Serca character's wants both ways", () => {
    serca();
    toggle_preview(profile);
    apply_done_want(0, 5, profile.normal_grid[7]);
    apply_done_want(15, 15, profile.normal_grid[0]);
    apply_done_want(15, 19, profile.normal_grid[1]);
    apply_done_want(12, 16, profile.normal_grid[6]);
    // only marked done in the preview: still to do
    apply_done_want(16, 16, profile.normal_grid[2]);
    toggle_preview(profile);
    expect(levels(false)).toEqual([15, 15, 15, 15, 15, 20, 12, 0]);
    expect(levels(true)).toEqual([15, 19, 16, 17, 17, 20, 16, 0]);
    expect(Object.keys(profile.keyed_upgrades)).toHaveLength(13);

    apply_done_want(15, 18, profile.normal_grid[0]);
    apply_done_want(15, 15, profile.normal_grid[1]);
    toggle_preview(profile);
    // the belt has no old gear, so its own want is kept
    expect(levels(true)).toEqual([18, 15, 16, 17, 17, 20, 16, 5]);
  });

  it("shares a T4 character's wants both ways", () => {
    t4();
    const adv = () => row_level(profile.adv_grid[0], true);
    toggle_preview(profile);
    // 1590 + 100 + 30 done, 1590 + 110 + 40 wanted
    expect([levels(false)[0], levels(true)[0]]).toEqual([9, 13]);
    apply_done_want(9, 15, profile.normal_grid[0]);
    toggle_preview(profile);
    expect([levels(true)[0], adv()]).toEqual([24, 4]);

    // past what T4 reaches: all of it, and the preview keeps its own
    toggle_preview(profile);
    apply_done_want(9, 20, profile.normal_grid[0]);
    toggle_preview(profile);
    expect([levels(true)[0], adv()]).toEqual([25, 4]);
    toggle_preview(profile);
    expect(levels(true)[0]).toBe(20);
    toggle_preview(profile);
    apply_done_want(20, 23, profile.normal_grid[0]);
    toggle_preview(profile);
    expect(levels(true)[0]).toBe(14);

    apply_done_want(9, 9, profile.normal_grid[0]);
    toggle_preview(profile);
    expect([levels(true)[0], adv()]).toEqual([20, 3]);
  });

  it("keeps a started advanced step when its wants are cleared", () => {
    t4();
    profile.keyed_upgrades["0,3,false,0"].adv_progress = [50, 0, false, false];
    toggle_preview(profile);
    expect(levels(false)[0]).toBe(10);
    apply_done_want(10, 10, profile.normal_grid[0]);
    toggle_preview(profile);
    expect(levels(true)[0]).toBe(20);
    expect(profile.keyed_upgrades["0,3,false,0"].adv_progress[0]).toBe(50);
    toggle_preview(profile);
    expect([levels(false)[0], levels(true)[0]]).toEqual([10, 10]);
  });

  it("survives a save, and a save from before the belt", () => {
    serca();
    toggle_preview(profile);
    // a load makes the levels under the Serca floor fetched ones
    const load = (saved: any) =>
      JSON.parse(JSON.stringify(to_saved(from_saved(saved))));
    const once = load(to_saved(store.roster_config));
    const text = JSON.stringify(once);
    expect(load(JSON.parse(text))).toEqual(once);
    expect(once.profiles[0].tier).toBe(2);
    const old = JSON.parse(text);
    Object.assign(old.profiles[0], old.profiles[0].part1, { part1: null });
    old.profiles[0].normal_grid.length = 7;
    const loaded = from_saved(old).profiles[0];
    expect(loaded.tier).toBe(1);
    expect(loaded.normal_grid.map((row) => row_level(row, false))).toEqual([
      15, 15, 15, 15, 15, 20, 12, 0,
    ]);
  });

  it("shows the new gear, and snapshots the old", () => {
    serca();
    const before = ilevel(profile, "achieved");
    toggle_preview(profile);
    // armour 1750 twice each, the weapon's 1785 six times
    expect(ilevel(profile, "achieved")).toBe("1763.13");
    expect(piece_grade(profile, 0)).toEqual({
      rarity: "legendary",
      polish: 0,
      ilevel: 1750,
    });
    for (const piece of [5, 6, 7])
      expect(piece_grade(profile, piece)).toEqual({
        rarity: "relic",
        polish: 2,
        ilevel: 1785,
      });
    toggle_preview(profile);
    expect(ilevel(profile, "achieved")).toBe(before);
    expect(piece_grade(profile, 0)).toBe(null);
    toggle_preview(profile);
    const snapshot = snapshot_of(
      store.roster_config,
      profile.roster_id,
      "manual" as any,
    );
    expect(snapshot.chars[profile.id].tier).toBe(1);
  });

  it("puts a fetch on the gear below and previews that", () => {
    serca();
    toggle_preview(profile);
    const piece = { plus_n: 18, ilevel: 1765, tier: 1, adv: NaN };
    apply_results(profile, Array(7).fill(piece), true);
    expect(profile.tier).toBe(2);
    expect(levels(false)).toEqual([18, 18, 18, 18, 18, 18, 18, 0]);
    expect(row_level(profile.part1.normal_grid[0], false)).toBe(18);
    // wants past the fetched levels stay
    apply_done_want(18, 20, profile.normal_grid[0]);
    apply_results(profile, Array(7).fill({ ...piece, plus_n: 19 }), true);
    expect(levels(true).slice(0, 2)).toEqual([20, 19]);
    expect(row_level(profile.part1.normal_grid[0], true)).toBe(20);
  });

  it("keeps fetched levels fetched, and hand ticks past them not", () => {
    const row = (piece: number) => profile.normal_grid[piece];
    const fetched = (piece: number) =>
      row(piece).filter((x) => x === UpgradeStatus.FetchedDone).length;
    const pieces: any[] = Array(7).fill({
      plus_n: 11,
      ilevel: 1730,
      tier: 1,
      adv: NaN,
    });
    pieces[6] = { ...pieces[6], plus_n: 9 };
    apply_results(profile, pieces, true);
    apply_done_want(14, 16, row(0), false, 11);
    toggle_preview(profile);
    expect(levels(false)).toEqual([14, 11, 11, 11, 11, 11, 9, 0]);
    expect([0, 1, 5, 6, 7].map(fetched)).toEqual([11, 11, 11, 9, 0]);
    toggle_preview(profile);
    // T4 with a started advanced step
    apply_results(
      profile,
      Array(6).fill({ plus_n: 20, ilevel: 1724, tier: 0, adv: 34 }),
      true,
    );
    toggle_preview(profile);
    expect([levels(false)[0], fetched(0)]).toEqual([9, 9]);
  });

  it("locks nothing of a character typed by hand", () => {
    serca();
    toggle_preview(profile);
    expect(profile.normal_grid.flat()).not.toContain(UpgradeStatus.FetchedDone);
  });

  it("takes a fetched sidereal weapon", () => {
    const piece = { plus_n: 25, ilevel: 1800, tier: 1, adv: NaN };
    const pieces: any[] = Array(7).fill(piece);
    pieces[5] = { ...piece, tier: 0, adv: 40, sidereal_level: 9 };
    apply_results(profile, pieces, true);
    toggle_preview(profile);
    expect(levels(false)[5]).toBe(25);
    expect(piece_grade(profile, 5)).toEqual({
      rarity: "sidereal",
      polish: 0,
      ilevel: 1840,
    });
    expect(piece_grade(profile, 7).ilevel).toBe(1815);
    expect(ilevel(profile, "achieved")).toBe("1816.56");
  });

  it("does not deduct from the character's materials", () => {
    serca();
    profile.bound_budgets.values["Life Blue"] = "500";
    toggle_preview(profile);
    deduct(Object.values(profile.keyed_upgrades)[0], { "Life Blue": 100 });
    apply_remaining_mats();
    expect(profile.bound_budgets.values["Life Blue"]).toBe("500");
  });
});

describe("KR, where Part 2 is out", () => {
  const row = (piece: number) => profile.normal_grid[piece];
  beforeEach(() => {
    serca();
    store.set_region(profile.roster_id, "kr");
  });

  it("is always in Part 2: by region, on load, added and reset", () => {
    expect(profile.tier).toBe(2);
    expect(levels(true)).toEqual([17, 17, 17, 17, 17, 20, 14, 0]);
    expect(store.add_char(profile.roster_id).tier).toBe(2);
    store.reset_active_profile();
    expect(store.active_profile.tier).toBe(2);
    const saved: any = JSON.parse(
      JSON.stringify(to_saved(store.roster_config)),
    );
    Object.assign(saved.profiles[0], saved.profiles[0].part1, { part1: null });
    expect(saved.profiles[0].tier).toBe(0);
    expect(from_saved(saved).profiles.map((p) => p.tier)).toEqual([2, 2]);
    store.add_roster("nae");
    expect(store.roster_config.profiles.map((p) => p.tier)).toEqual([2, 2, 0]);
  });

  it("an untouched character still counts as fresh", () => {
    expect(fresh_profile_id(store.roster_config)).toBe(null);
    store.reset_active_profile();
    const fresh = store.active_profile;
    expect(fresh_profile_id(store.roster_config)).toBe(fresh.id);
    apply_done_want(0, 3, fresh.normal_grid[0]);
    expect(fresh_profile_id(store.roster_config)).toBe(null);
  });

  it("takes a fetch as it is, low levels and the belt too", () => {
    const levels_now = [3, 11, 12, 13, 14, 15, 9, 4];
    const pieces: any[] = levels_now.map((plus_n, i) => ({
      plus_n,
      ilevel: i < 6 ? 1700 + 5 * i : NaN,
      tier: 1,
      adv: NaN,
      part2: true,
    }));
    apply_done_want(20, 22, row(0));
    apply_results(profile, pieces, true);
    expect(levels(false)).toEqual(levels_now);
    expect(row(0).slice(0, 3)).toEqual(
      Array(3).fill(UpgradeStatus.FetchedDone),
    );
    // what was wanted still is
    expect(levels(true)[0]).toBe(22);
    expect(profile.part2_ilevels).toEqual([
      1700, 1705, 1710, 1715, 1720, 1725, 1725,
    ]);
  });

  it("converts the old stock, on a change of region and on load", () => {
    const id = profile.roster_id;
    const bound = profile.bound_budgets.values;
    const roster = store.active_roster_mats_owned.values;
    store.set_region(id, "nae");
    bound["Red"] = (1049).toLocaleString();
    bound["Serca Red"] = "14";
    bound["Life Red"] = "5";
    bound["Leaps"] = "7";
    bound["Gold"] = "9";
    profile.special_budget.values["Special Leap"] = "3";
    roster["Lava's Breath"] = "6";
    const typed = JSON.stringify(to_saved(store.roster_config));
    store.set_region(id, "kr");
    const now = () => profile.bound_budgets.values;
    expect([now()["Red"], now()["Serca Red"], now()["Leaps"]]).toEqual([
      "0",
      "0",
      "0",
    ]);
    expect([now()["Life Red"], now()["Gold"]]).toEqual(["48", "9"]); // 41 + 2 + 5
    expect(profile.special_budget.values["Special Leap"]).toBe("0");
    expect(store.active_roster_mats_owned.values["Great Ember"]).toBe("6");
    expect(store_payload().materials["Life Red"].bound).toBe(48);

    // the same from a save, once
    const saved = JSON.parse(typed);
    saved.all_regions[id] = "kr";
    const once = to_saved(from_saved(saved));
    expect(once.profiles[0].bound_budgets.values["Life Red"]).toBe(48);
    expect(once.profiles[0].bound_budgets.values["Red"]).toBe(0);
    expect(to_saved(from_saved(JSON.parse(JSON.stringify(once))))).toEqual(
      once,
    );

    // a region picked by mistake gives the stock back, others leave it alone
    store.set_region(id, "nae");
    expect(now()["Red"]).toBe((1049).toLocaleString());
    expect(now()["Life Red"]).toBe("5");
    now()["Red"] = "1";
    store.set_region(id, "euc");
    expect(now()["Red"]).toBe("1");
  });

  it("deducts from the character's materials", () => {
    profile.bound_budgets.values["Life Blue"] = "500";
    deduct(Object.values(profile.keyed_upgrades)[0], { "Life Blue": 100 });
    expect(profile.bound_budgets.values["Life Blue"]).toBe("400");
  });
});

describe("the preview's payload", () => {
  it("uses the new materials' own prices where they are sold", () => {
    serca();
    toggle_preview(profile);
    for (const region of ["nae", "kr"] as const) {
      const prices = store.roster_config.mats_prices[region].values;
      prices["Red x100"] = "200";
      prices["Serca Red x100"] = "1,000";
      prices["Life Red x1"] = "100";
    }
    const life_red = () => store_payload().materials["Life Red"];
    const tip = () => mount(PriceTip).text();
    expect(life_red().market_price).toBe(50);
    expect(tip()).toContain("5 Serca Red");
    store.roster_config.all_regions[profile.roster_id] = "kr";
    expect(life_red()).toMatchObject({ market_price: 100, taxed_price: 95 });
    expect(tip()).toContain("actual KR market prices");
    expect(tip()).not.toContain("Serca Red");
    expect(tip()).not.toContain("equivalent existing");
  });

  it("converts stock per source and keeps the band", () => {
    serca();
    toggle_preview(profile);
    const mats = store.active_roster_mats_owned.values;
    const tradable = store.active_tradable_mats_owned.values;
    profile.bound_budgets.values["Red"] = "49";
    profile.bound_budgets.values["Serca Red"] = "14";
    mats["Serca Fusion"] = "7";
    mats["Fusion"] = "9";
    tradable["Lava's Breath"] = "3";
    const { material_labels, materials, tier } = store_payload();
    expect(tier).toBe(2);
    expect(material_labels).toEqual(RUST_LABELS[2]);
    expect(Object.keys(materials)).toEqual(RUST_LABELS[2]);
    expect(materials["Life Red"].bound).toBe(1 + 2);
    expect(materials["Lumenter Fusion"].roster).toBe(7 + 1);
    expect(materials["Great Ember"]).toMatchObject({ roster: 0, tradable: 3 });
    expect(materials["No shards"]).toMatchObject({ bound: 0, market_price: 0 });
  });

  it("prices each material at the cheapest that turns into it", () => {
    serca();
    const prices = store.active_mats_prices.values;
    prices[bundle_key("Red", 100)] = "200"; // 2 each, 50 for 25
    prices[bundle_key("Serca Red", 100)] = "800"; // 8 each, 40 for 5
    toggle_preview(profile);
    const { materials } = store_payload();
    expect(materials["Life Red"].market_price).toBe(40);
    expect(materials["Life Red"].taxed_price).toBe(38);
  });

  it("leaves out a material its owner does not trade", () => {
    serca();
    profile.bound_budgets.enabled["Red"] = false;
    const config = from_saved(to_saved(store.roster_config) as any);
    const enabled = config.profiles[0].bound_budgets.enabled;
    expect([enabled["Life Red"], enabled["Life Blue"]]).toEqual([false, true]);
  });

  it("takes chests of both tiers as Part 2 materials", () => {
    const chest = {
      key: "a",
      title: "",
      band: 2,
      count: 4,
      obtain_all: false,
      options: [{ "Serca Blue": 10 }, { Blue: 25 }, { Leaps: 25 }],
    };
    // the leapstones' 10 coins as red, blue or fusion; their blue beats both stones
    expect(process_chests([chest], 2)).toMatchObject([
      {
        band: 0,
        count: 4,
        options: [
          { "Life Blue": 30 },
          { "Life Red": 3 },
          { "Lumenter Fusion": 0.5 },
        ],
      },
    ]);
  });

  it("counts old leapstones, shards and books as coins, unticked ones too", () => {
    serca();
    profile.bound_budgets.values["Serca Leaps"] = "100";
    profile.bound_budgets.enabled["Serca Leaps"] = false;
    store.active_tradable_mats_owned.values["Shards"] = "10000";
    expect(store_payload().chests).toEqual({});
    toggle_preview(profile);
    expect(store_payload().chests.coins).toMatchObject({ band: 0, count: 16 });
    // the same by source, with the chests' and those typed in
    profile.chests = [
      coin_chest(0, 25),
      { ...coin_chest(0, 2), key: "a", options: [{ "12-15 Armor": 1 }] },
    ];
    const cells = mount(CoinTip).findAll(".grid > span");
    expect(cells.slice(3).map((x) => x.text())).toEqual([
      ...["Serca Leaps", "1 / 2", "100"],
      ...["Shards", "3 / 6 per 1,000", "60"],
      ...["Chests", "", "200"],
      ...["Typed in", "", "25"],
      ...["Total", "385"],
    ]);
    profile.chests = [];
    toggle_preview(profile);
    expect(store_payload().chests).toEqual({});
  });
});
