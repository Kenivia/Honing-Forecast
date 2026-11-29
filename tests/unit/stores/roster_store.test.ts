import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { useRosterStore } from "@/Stores/RosterConfig";
import {
  new_char_profile,
  DEFAULT_CHAR_PROFILE,
} from "@/Stores/CharacterProfile";
import { write_state } from "@/Stores/ConfigStorage";
import { start_fetch } from "@/Utils/MarketDataFetcher";
import { bundle_key } from "@/Utils/Constants";
import { chest, rich_config } from "./fixtures";

vi.mock("@/Utils/MarketDataFetcher", async (original) => ({
  ...(await original<any>()),
  start_fetch: vi.fn(),
}));

let store: ReturnType<typeof useRosterStore>;
beforeEach(() => {
  setActivePinia(createPinia());
  store = useRosterStore();
  store.replace_config(rich_config());
});

describe("getters", () => {
  it("active profile, roster columns and region follow the active index", () => {
    expect(store.active_profile.char_name).toBe("Gamma");
    expect(store.active_region).toBe("euc");
    expect(store.active_tradable_mats_owned.values.Blue).toBe("77");
    expect(store.active_mats_prices).toBe(store.roster_config.mats_prices.euc);
    store.switch_profile(0);
    expect(store.active_profile.char_name).toBe("Alpha");
    expect(store.active_region).toBe("nae");
    expect(store.active_roster_mats_owned.values.Red).toBe("1,234");
  });

  it("active chests are the character's then its roster's", () => {
    store.switch_profile(0);
    expect(store.active_chests.map((c) => c.title)).toEqual([
      "Alpha chest",
      "Alpha chest 2",
      "Roster chest",
    ]);
    store.switch_profile(1);
    expect(store.active_chests.map((c) => c.title)).toEqual(["Roster chest"]);
  });

  it("a roster without a chest entry gives the character's chests only", () => {
    store.roster_config.roster_chests = {};
    store.switch_profile(0);
    expect(store.active_chests).toHaveLength(2);
  });

  it("processed chests follow the character's tier", () => {
    store.roster_config.profiles[1].chests = [chest("Serca", 0)];
    store.roster_config.roster_chests = {};
    store.switch_profile(1); // tier 1
    const labels = store.processed_chests.flatMap((c) =>
      c.options.flatMap((o) => Object.keys(o)),
    );
    expect(labels).not.toContain("Red");
    expect(labels).toContain("Serca Red");
  });

  it("a forbidden chest is processed apart, for this character only", () => {
    store.switch_profile(0);
    const key = store.active_chests[2].key;
    store.active_profile.forbidden_chests = [key];
    const titles = (chests: { title: string }[]) => chests.map((c) => c.title);
    expect(titles(store.processed_chests)).not.toContain("Roster chest");
    expect(titles(store.forbidden_processed_chests)).toEqual(["Roster chest"]);
    store.switch_profile(1);
    expect(titles(store.processed_chests)).toContain("Roster chest");
  });

  it("roster ids are unique, in order of first appearance", () => {
    store.roster_config.profiles[0].roster_id = "5";
    expect(store.roster_ids).toEqual(["5", "0", "1"]);
  });

  it("unit prices use the selected bundle", () => {
    store.switch_profile(0);
    const prices = store.roster_config.mats_prices.nae;
    prices.values[bundle_key("Shards", 1000)] = "100";
    prices.values[bundle_key("Shards", 3000)] = "600";
    store.roster_config.selected_bundles.nae.Shards = 1000;
    expect(store.active_unit_prices.Shards).toBeCloseTo(0.1);
    store.roster_config.selected_bundles.nae.Shards = 3000;
    expect(store.active_unit_prices.Shards).toBeCloseTo(0.2);
  });

  it("effective price is never above the unit price", () => {
    for (const [label, price] of Object.entries(store.active_unit_prices))
      expect(store.active_effective_prices[label]).toBeLessThanOrEqual(price);
  });
});

describe("actions", () => {
  it("init loads what is in localStorage", () => {
    write_state({ roster_config: rich_config() });
    setActivePinia(createPinia());
    const fresh = useRosterStore();
    expect(fresh.all_profiles).toHaveLength(1);
    fresh.init();
    expect(fresh.all_profiles.map((p) => p.char_name)).toEqual([
      "Alpha",
      "Beta",
      "Gamma",
    ]);
  });

  it("add_profile appends as given", () => {
    const p = { ...new_char_profile(), char_name: "Delta", roster_id: "1" };
    store.add_profile(p);
    expect(store.all_profiles.at(-1).char_name).toBe("Delta");
    expect(store.all_profiles.at(-1).id).toBe(p.id);
  });

  it("add_profile keeps a roster's characters together", () => {
    store.add_profile({
      ...new_char_profile(),
      char_name: "Delta",
      roster_id: "0",
    });
    expect(store.all_profiles.map((p) => p.char_name)).toEqual([
      "Alpha",
      "Beta",
      "Delta",
      "Gamma",
    ]);
    expect(store.active_profile.char_name).toBe("Gamma");
  });

  it("reset keeps id, name, default name and roster, clears everything else", () => {
    store.switch_profile(0);
    const { id } = store.active_profile;
    store.active_profile.tier = 1;
    store.reset_active_profile();
    const p = store.active_profile;
    expect([p.id, p.char_name, p.roster_id]).toEqual([id, "Alpha", "0"]);
    expect(p.tier).toBe(0);
    expect(p.chests).toEqual([]);
    expect(p.income_manual).toBe(false);
    expect(p.bound_income).toEqual({});
    expect(p.choice_levels).toEqual({});
    expect(p.normal_grid).toEqual(DEFAULT_CHAR_PROFILE.normal_grid);
    // other profiles untouched
    expect(store.all_profiles[2].bound_income).toEqual({ Blue: 9 });
    // Newchar is free again, but the reset character keeps Newchar1
    const a = store.add_char("0");
    const b = store.add_char("0");
    store.delete_profile(store.all_profiles.indexOf(a));
    store.point_active_at(b.id);
    store.reset_active_profile();
    expect(store.char_label(store.active_profile)).toBe("Newchar1");
  });

  it("region change sets the active roster's region and fetches it", () => {
    store.switch_profile(0);
    store.active_region_change({ target: { value: "euc" } } as any);
    expect(store.roster_config.all_regions).toEqual({ 0: "euc", 1: "euc" });
    expect(start_fetch).toHaveBeenCalledWith("euc");
  });
});

describe("new_char_profile", () => {
  it("gives a fresh id and a deep copy of the defaults", () => {
    const a = new_char_profile();
    const b = new_char_profile();
    expect(a.id).not.toBe(b.id);
    a.normal_grid[0][0] = 9 as any;
    a.bound_budgets.values.Red = "5";
    expect(b.normal_grid[0][0]).toBe(DEFAULT_CHAR_PROFILE.normal_grid[0][0]);
    expect(DEFAULT_CHAR_PROFILE.bound_budgets.values.Red).toBe("0");
    expect(DEFAULT_CHAR_PROFILE.id).toBe("");
  });
});

describe("roster CRUD", () => {
  const names = () => store.all_profiles.map((p) => store.char_label(p));

  it("deleting a character keeps the active one by id", () => {
    store.delete_profile(0);
    expect(names()).toEqual(["Beta", "Gamma"]);
    expect(store.active_profile.char_name).toBe("Gamma");
  });

  it("deleting the active first character moves to the next one", () => {
    store.switch_profile(0);
    store.delete_profile(0);
    expect(store.active_profile.char_name).toBe("Beta");
  });

  it("deleting a character drops its own scan pages only", () => {
    const gamma = store.all_profiles[2];
    store.add_profile({ ...new_char_profile(), roster_id: "1" });
    store.delete_profile(2);
    const config = store.roster_config;
    expect(config.scan_pages.map((p) => p.char_id)).toEqual([null]);
    expect(config.scan_pages.some((p) => p.char_id === gamma.id)).toBe(false);
    expect(config.roster_mats_owned[1]).toBeDefined();
    expect(config.snapshots).toHaveLength(2);
  });

  it("deleting a roster's last character drops all its data", () => {
    store.delete_profile(2);
    const config = store.roster_config;
    for (const record of [
      config.roster_mats_owned,
      config.tradable_mats_owned,
      config.all_regions,
      config.roster_chests,
      config.roster_income,
    ])
      expect(record[1]).toBeUndefined();
    expect(config.scan_pages.every((p) => p.roster_id === "0")).toBe(true);
    expect(config.snapshots.map((s) => s.roster_id)).toEqual(["0"]);
    expect(config.roster_chests[0]).toHaveLength(1);
  });

  it("a roster added after one was deleted starts empty", () => {
    store.delete_profile(2);
    store.add_roster();
    const config = store.roster_config;
    const [first, added] = store.roster_ids;
    expect(store.roster_ids).toHaveLength(2);
    expect([first, added.length]).toEqual(["0", 36]);
    expect(config.all_regions[added]).toBe("nae");
    expect(config.roster_chests[added]).toBeUndefined();
    expect(config.snapshots.some((s) => s.roster_id === added)).toBe(false);
    expect(names().at(-1)).toBe("Newchar");
  });

  it("deleting a roster's first character keeps the rosters' order", () => {
    store.add_char("0");
    store.delete_profile(0);
    store.delete_profile(0);
    expect(names()).toEqual(["Newchar", "Gamma"]);
    expect(store.roster_ids).toEqual(["0", "1"]);
  });

  it("add_char leaves it unnamed, labelled uniquely, and returns the stored profile", () => {
    const a = store.add_char("1");
    const b = store.add_char("1");
    expect([a.char_name, b.char_name]).toEqual(["", ""]);
    expect([store.char_label(a), store.char_label(b)]).toEqual([
      "Newchar",
      "Newchar1",
    ]);
    a.char_name = "Delta";
    expect(names().at(-2)).toBe("Delta");
  });

  it("duplicate is an identical character under a new id and name", () => {
    store.duplicate_profile(0);
    const [alpha, , copy] = store.all_profiles;
    expect(copy.id).not.toBe(alpha.id);
    expect(copy.char_name).toBe("");
    expect(copy.chests).toEqual(alpha.chests);
    expect(copy.chests).not.toBe(alpha.chests);
    expect(copy.bound_income).toEqual(alpha.bound_income);
    expect(store.active_profile.char_name).toBe("Gamma");
  });

  it("a character is labelled and routed by its name, else its default", () => {
    const added = store.add_char("1");
    expect(store.char_params(added)).toEqual({
      region: "EU",
      characterName: "Newchar",
    });
    expect(store.profile_index_by_route("EU", "Newchar")).toBe(3);
    store.rename_char(added.id, " dElTa! ");
    expect(added.char_name).toBe("Delta!");
    expect(store.char_label(added)).toBe("Delta!");
    // a repeat keeps its name; only its url key differs
    store.rename_char(added.id, "Gamma");
    expect(added.char_name).toBe("Gamma");
    expect(store.name_taken(added)).toBe(true);
    expect(store.char_params(added).characterName).toBe("Gamma-2");
    expect(store.profile_index_by_route("EU", "Gamma-2")).toBe(3);
    store.rename_char(added.id, "  ");
    expect(added.char_name).toBe("");
    expect(store.char_default_label(added)).toBe("Newchar");
  });

  it("two characters of one name on both servers: each region keeps its own pair apart", () => {
    // roster 0 is NA (Alpha, Beta), roster 1 is EU (Gamma)
    store.rename_char(store.all_profiles[1].id, "Alpha");
    const eu1 = store.all_profiles[2];
    store.rename_char(eu1.id, "Alpha");
    const eu2 = store.add_char("1");
    store.rename_char(eu2.id, "Alpha");
    const keys = store.all_profiles.map((p) => store.char_params(p));
    expect(keys).toEqual([
      { region: "NA", characterName: "Alpha" },
      { region: "NA", characterName: "Alpha-2" },
      { region: "EU", characterName: "Alpha" },
      { region: "EU", characterName: "Alpha-2" },
    ]);
    for (const [i, { region, characterName }] of keys.entries())
      expect(store.profile_index_by_route(region, characterName)).toBe(i);
    expect(store.all_profiles.map((p) => store.name_taken(p))).toEqual([
      false,
      true,
      false,
      true,
    ]);
    // the first goes: the second takes the plain key
    store.delete_profile(0);
    expect(store.char_params(store.all_profiles[0]).characterName).toBe(
      "Alpha",
    );
    expect(store.name_taken(store.all_profiles[0])).toBe(false);
  });

  it("a region change keeps names; a clash in the new region only moves the url key", () => {
    store.rename_char(store.all_profiles[2].id, "Alpha");
    expect(store.char_params(store.all_profiles[2]).characterName).toBe(
      "Alpha",
    );
    store.set_region("1", "nae");
    expect(store.all_profiles.map((p) => p.char_name)).toEqual([
      "Alpha",
      "Beta",
      "Alpha",
    ]);
    expect(store.char_params(store.all_profiles[2])).toEqual({
      region: "NA",
      characterName: "Alpha-2",
    });
  });

  it("names with / ? % # route by themselves and look back up", () => {
    const p = store.all_profiles[0];
    for (const name of ["A/b", "A?b", "A%b", "A#b", "A%2fb", "A b"]) {
      store.rename_char(p.id, name);
      expect(store.char_params(p).characterName).toBe(name);
      expect(store.profile_index_by_route("NA", name)).toBe(0);
    }
  });

  it("a roster is labelled by its name, else its default", () => {
    expect(store.roster_label("0")).toBe("Roster 1");
    store.rename_roster("1", "  Alts  ");
    expect(store.roster_config.roster_names).toEqual({ 1: "Alts" });
    expect(store.roster_label("1")).toBe("Alts");
    store.rename_roster("1", "   ");
    expect(store.roster_config.roster_names).toEqual({});
    expect(store.roster_label("1")).toBe("Roster 2");
  });

  it("moving a roster moves its characters as one block and keeps the active one", () => {
    store.add_roster();
    const third = store.roster_ids[2];
    store.switch_profile(0);
    store.move_roster(2, 0);
    expect(store.roster_ids).toEqual([third, "0", "1"]);
    expect(names()).toEqual(["Newchar", "Alpha", "Beta", "Gamma"]);
    expect(store.active_profile.char_name).toBe("Alpha");
    store.move_roster(1, 2);
    expect(store.roster_ids).toEqual([third, "1", "0"]);
    expect(names()).toEqual(["Newchar", "Gamma", "Alpha", "Beta"]);
    expect(store.active_profile.char_name).toBe("Alpha");
  });

  it("moving a roster out of range or onto itself does nothing", () => {
    store.move_roster(0, 5);
    store.move_roster(1, 1);
    expect(store.roster_ids).toEqual(["0", "1"]);
    expect(names()).toEqual(["Alpha", "Beta", "Gamma"]);
  });

  it("a default name stays through moves and deletes, and its gap is reused", () => {
    store.add_roster();
    const third = store.roster_ids[2];
    store.move_roster(0, 2);
    expect(store.roster_ids.map((id) => store.roster_label(id))).toEqual([
      "Roster 2",
      "Roster 3",
      "Roster 1",
    ]);
    store.delete_profile(
      store.all_profiles.findIndex((p) => p.roster_id === "1"),
    );
    expect(store.roster_label(third)).toBe("Roster 3");
    store.add_roster();
    expect(store.roster_label(store.roster_ids[2])).toBe("Roster 2");
  });

  it("unnamed characters keep their default through moves and deletes", () => {
    const a = store.add_char("1");
    const b = store.add_char("1");
    store.reorder_roster("1", [b.id, a.id, store.all_profiles[2].id]);
    expect([a, b].map((p) => store.char_label(p))).toEqual([
      "Newchar",
      "Newchar1",
    ]);
    store.delete_profile(store.all_profiles.findIndex((p) => p.id === a.id));
    expect(store.char_label(b)).toBe("Newchar1");
    expect(store.char_label(store.duplicate_profile(0))).toBe("Newchar");
  });

  it("naming releases the default; clearing takes the lowest free one", () => {
    const a = store.add_char("1");
    store.rename_char(a.id, "Delta");
    expect(a.default_name).toBe("");
    const b = store.add_char("1");
    expect(store.char_label(b)).toBe("Newchar");
    store.rename_char(a.id, "");
    expect(store.char_label(a)).toBe("Newchar1");
  });

  it("a region change renumbers only the moved defaults that clash", () => {
    const na = store.add_char("0");
    const clash = store.add_char("1");
    const free = store.add_char("1");
    expect([na, clash, free].map((p) => store.char_label(p))).toEqual([
      "Newchar",
      "Newchar",
      "Newchar1",
    ]);
    store.set_region("1", "nae");
    expect([na, clash, free].map((p) => store.char_label(p))).toEqual([
      "Newchar",
      "Newchar2",
      "Newchar1",
    ]);
  });

  it("a moved default clashing with a typed name in the new region is renumbered", () => {
    const moved = store.add_char("1");
    store.rename_char(store.all_profiles[0].id, "Newchar");
    expect(store.char_label(moved)).toBe("Newchar");
    store.set_region("1", "nae");
    expect(store.char_label(moved)).toBe("Newchar1");
  });

  it("a typed name repeating a default is warned about and moved, in either order", () => {
    // typed before the unnamed one, then after it
    const a = store.all_profiles[0];
    const b = store.add_char("0");
    store.rename_char(a.id, "Newchar");
    expect([store.name_taken(a), store.name_taken(b)]).toEqual([true, false]);
    expect(store.char_params(a).characterName).toBe("Newchar-2");
    expect(store.char_params(b).characterName).toBe("Newchar");
    store.rename_char(a.id, "Alpha");
    const c = store.add_char("0");
    store.rename_char(c.id, "Newchar");
    expect(store.name_taken(c)).toBe(true);
    expect(store.char_params(b).characterName).toBe("Newchar");
  });

  it("a new roster's default skips a typed roster name", () => {
    store.rename_roster("1", "Roster 2");
    store.add_roster();
    expect(store.roster_label(store.roster_ids[2])).toBe("Roster 3");
  });

  it("deleting a roster's last character drops its name", () => {
    store.rename_roster("1", "Alts");
    store.delete_profile(2);
    expect(store.roster_config.roster_names).toEqual({});
  });

  it("moving keeps the active character", () => {
    store.switch_profile(0);
    store.move_profile(0, 1);
    expect(names()).toEqual(["Beta", "Alpha", "Gamma"]);
    expect(store.active_profile.char_name).toBe("Alpha");
  });
});
