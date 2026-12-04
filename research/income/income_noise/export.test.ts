// Writes base.json through the site's own builders. Run from the repo root:
//   pnpm exec vitest run --config research/income/income_noise/vitest.config.ts
import fs from "node:fs";
import { createPinia, setActivePinia } from "pinia";
import { it } from "vitest";
import { new_char_profile } from "@/Stores/CharacterProfile";
import { payload_for } from "@/WasmInterface/PayloadBuilder";
import { parse_response } from "@/Utils/MarketDataFetcher";
import { bundle_key, cheapest_bundles } from "@/Utils/Constants";
import { auto_income, config_of } from "@/Utils/IncomeSources";
import COMMUNITY from "@/Data/income_community.json";
import { default_roster_config } from "@/Stores/RosterConfig";
import { export_config } from "@/Stores/ConfigStorage";
import { ALL_BUNDLE_KEYS } from "@/Utils/Constants";
import { create_input_column, InputType } from "@/Utils/InputColumn";
import { UpgradeStatus } from "@/Utils/KeyedUpgrades";

const DIR = "research/income/income_noise";
const ILVL = 1750;

it("exports", () => {
  setActivePinia(createPinia());
  const profile = new_char_profile();
  profile.tier = 1;
  const prices = parse_response(
    JSON.parse(fs.readFileSync(`${DIR}/prices_nae.json`, "utf8")),
  );
  // gold is not listed; the site fills it in as 1
  prices[bundle_key("Gold", 1)] = 1;
  const payload: any = payload_for(
    profile, {}, {}, {}, {}, [], prices, cheapest_bundles(prices),
  );
  if (!payload.materials.Gold.market_price) throw new Error("gold unpriced");
  // six pieces, no vambrace, +15 to +19
  payload.upgrade_info = [0, 1, 2, 3, 4, 5].flatMap((piece_index) =>
    [15, 16, 17, 18].map((upgrade_index) => ({
      piece_index,
      upgrade_index,
      is_normal_honing: true,
      starting_artisan: 0,
      starting_num_taps: 0,
      state: null,
      unlocked: false,
      adv_progress: null,
      double_balls: false,
    })),
  );
  // the rift is random and kept apart; guardians, cube, hourglass, Crucible and events are left out
  const config = config_of(
    { chaos: 0, guardian: 0, cube: 0, hourglass: false, crucible: false, event_shop: false },
    ILVL,
  );
  const auto = auto_income(config, ILVL, profile.tier, Date.UTC(2026, 10, 29));
  const rift = COMMUNITY.chaos.findLast((x) => x.item_level <= ILVL)!;
  fs.writeFileSync(
    `${DIR}/base.json`,
    JSON.stringify(
      {
        payload,
        constant: auto.rates,
        rift: rift.bag,
        sources: auto.sources.map((s) => ({ title: s.title, weekly: s.weekly })),
        grants: auto.grants.length,
      },
      null,
      1,
    ),
  );
});

// week 0 as a roster backup for "Import from file": frozen prices under Custom, Auto income
// with the rift at 7 non-rested runs (the average player less Hell)
it("exports the roster", () => {
  setActivePinia(createPinia());
  const prices = parse_response(
    JSON.parse(fs.readFileSync(`${DIR}/prices_nae.json`, "utf8")),
  );
  prices[bundle_key("Gold", 1)] = 1;
  const config = default_roster_config();
  const p = config.profiles[0];
  config.all_regions[p.roster_id] = "Custom";
  config.mats_prices.Custom = create_input_column(InputType.Int, ALL_BUNDLE_KEYS, {
    value: (key) => String(prices[key] ?? 0),
  });
  config.selected_bundles.Custom = cheapest_bundles(prices);
  p.char_name = "IncomeStudy";
  p.tier = 1;
  p.normal_grid = p.normal_grid.map((row, piece) =>
    row.map((s, col) =>
      piece > 5 || col < 11 ? s : col < 15 ? UpgradeStatus.Done : col < 19 ? UpgradeStatus.Want : s,
    ),
  );
  p.income_auto = true;
  p.income_sources = {
    chaos: 7, chaos_rested: 0, guardian: 0, cube: 0,
    hourglass: false, crucible: false, event_shop: false,
  };
  fs.writeFileSync(`${DIR}/base_roster.json`, export_config(config));
});
