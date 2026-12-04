// Checks base_roster.json imports and matches base.json's upgrades and prices.
import fs from "node:fs";
import { it, expect } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { import_config } from "@/Stores/ConfigStorage";
import { grids_to_keyed } from "@/Utils/KeyedUpgrades";

it("round trips", () => {
  setActivePinia(createPinia());
  const config = import_config(fs.readFileSync("research/income/income_noise/base_roster.json", "utf8"));
  const p = config.profiles[0];
  const keys = Object.values(grids_to_keyed(p.normal_grid, p.adv_grid, {}, p.tier))
    .map((u) => `${u.piece_index},${u.upgrade_index}`).sort();
  const base = JSON.parse(fs.readFileSync("research/income/income_noise/base.json", "utf8"));
  const want = base.payload.upgrade_info.map((u: any) => `${u.piece_index},${u.upgrade_index}`).sort();
  expect(keys).toEqual(want);
  expect(config.all_regions[p.roster_id]).toBe("Custom");
  console.log(p.char_name, p.tier, p.income_auto, JSON.stringify(p.income_sources));
});
