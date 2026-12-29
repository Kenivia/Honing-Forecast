import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount, type VueWrapper } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import { useRosterStore } from "@/Stores/RosterConfig";
import { from_saved, to_saved } from "@/Stores/SavedConfig";
import { input_column_to_num, set_cell } from "@/Utils/InputColumn";
import { PRESET_CHOICES, raids_of } from "@/Utils/Choices";
import { UpgradeStatus } from "@/Utils/KeyedUpgrades";
import Choices from "@/Components/Character/Choices/Choices.vue";
import type { ChoiceJob } from "@/Components/Character/Choices/ChoiceJobs";
import { queue_jobs, stop_jobs } from "@/WasmInterface/OptimizerJobs";
import { fake_out, fake_state, want_upgrade } from "./helpers";
import SHOP_OFFERS from "../../shop_offers.json";

// The Choices page: what is queued, the worth shown, raids and difficulties, adding to budgets.
vi.mock("@/WasmInterface/OptimizerJobs", async (original) => ({
  ...(await original<object>()),
  queue_jobs: vi.fn(),
  stop_jobs: vi.fn(),
}));

let store: ReturnType<typeof useRosterStore>;
let wrapper: VueWrapper;
// bound gold differs per test so the session's results never carry over
let gold = 100000;

beforeEach(() => {
  vi.mocked(queue_jobs).mockClear();
  setActivePinia(createPinia());
  store = useRosterStore();
  set_cell(store.active_profile.bound_budgets, "Gold", String(gold++));
});
afterEach(() => wrapper?.unmount());

const open = () => (wrapper = mount(Choices));
// high enough for every raid
const raise_item_level = () => {
  for (const grid of [
    store.active_profile.normal_grid,
    store.active_profile.adv_grid,
  ])
    for (const row of grid) row.fill(UpgradeStatus.Done);
};
const queued = (): ChoiceJob[] => vi.mocked(queue_jobs).mock.lastCall[0];
const headers = () => wrapper.findAll('[role="rowheader"]');
const worth_cells = () => wrapper.findAll('[aria-label$=" worth"]');
const add_buttons = () =>
  wrapper.findAll("button").filter((b) => b.text() === "Add to budget");
const shown_difficulty = (group: string) =>
  wrapper
    .findAll(`[aria-label="${group} difficulty"] button`)
    .find((b) => b.attributes("aria-pressed") === "true")
    .text();

describe("Choices page", () => {
  it("without upgrades runs nothing and says so", () => {
    open();
    expect(queued()).toEqual([]);
    expect(wrapper.find('[role="alert"]').exists()).toBe(true);
    expect(worth_cells().every((c) => c.text() === "N/A")).toBe(true);
  });

  it("runs the base first, then every option shown, and shows the worth", async () => {
    want_upgrade(store.active_profile);
    open();
    expect(queued()).toHaveLength(1);
    expect(
      worth_cells().every((c) => c.find('[aria-label="Loading"]').exists()),
    ).toBe(true);

    queued()[0].store(fake_out(-5000, -4000), fake_state());
    await wrapper.vm.$nextTick();
    const options = queued();
    expect(options).toHaveLength(worth_cells().length);
    expect(new Set(options.map((job) => job.hash)).size).toBe(options.length);

    options[0].store(fake_out(0, -3499.6), fake_state());
    options[1].store(fake_out(0, -4600), fake_state());
    await wrapper.vm.$nextTick();
    expect(worth_cells()[0].text()).toBe("+500 (Should buy)");
    expect(worth_cells()[1].text()).toBe("−600 (Don't buy)");
    // the next queue leaves out what is done
    expect(queued()).toHaveLength(options.length - 2);
  });

  it("a worth under one gold shows as 0, neither green nor red", async () => {
    want_upgrade(store.active_profile);
    open();
    queued()[0].store(fake_out(0, 1000), fake_state());
    await wrapper.vm.$nextTick();
    queued()[0].store(fake_out(0, 999.6), fake_state());
    await wrapper.vm.$nextTick();
    expect(worth_cells()[0].text()).toBe("0 (Don't buy)");
    expect(worth_cells()[0].attributes("style")).toContain("--text-main");
  });

  it("lists only the raids its item level reaches", () => {
    open();
    const lowest = new Map(
      raids_of(PRESET_CHOICES).map((raid) => [
        raid.name,
        raid.difficulties[0]?.item_level ?? 0,
      ]),
    );
    const names = headers().map((h) =>
      [...lowest.keys()].find((name) => h.text().startsWith(name)),
    );
    expect(names).not.toContain("Horizon Cathedral");
    expect(names.every((name) => lowest.get(name) <= 1640)).toBe(true);
  });

  it("shows three raids, one more per press", async () => {
    raise_item_level();
    open();
    expect(headers()).toHaveLength(3);
    expect(headers()[0].text()).toContain("Belgardin, Arbiter of Death");
    const more = wrapper
      .findAll("button")
      .find((b) => b.text().startsWith("Show one more raid"));
    expect(more.text()).toContain("(8 hidden)");
    await more.trigger("click");
    expect(headers()).toHaveLength(4);
  });

  it("a difficulty picked by hand is saved and lists its gates", async () => {
    raise_item_level();
    open();
    const group = "Horizon Cathedral";
    const button = wrapper
      .findAll(`[aria-label="${group} difficulty"] button`)
      .find((b) => b.text() === "Level 3");
    await button.trigger("click");
    expect(store.active_profile.choice_levels[group]).toBe("Level 3");
    expect(shown_difficulty(group)).toBe("Level 3");
    const titles = worth_cells()
      .map((c) => c.attributes("aria-label"))
      .filter((label) => label.startsWith(group));
    expect(titles).toEqual([`${group} Gate 1 worth`, `${group} Gate 2 worth`]);
  });

  it("Add to budget takes the gold and adds what it gives", async () => {
    raise_item_level();
    open();
    const profile = store.active_profile;
    const group = "Belgardin, Arbiter of Death";
    const choice = PRESET_CHOICES.find(
      (x) =>
        x.group === group &&
        x.difficulty === shown_difficulty(group) &&
        x.title === "Gate 1",
    );
    const before = input_column_to_num(profile.bound_budgets, true);
    await add_buttons()[0].trigger("click");
    const after = input_column_to_num(profile.bound_budgets, true);
    for (const [label, amount] of Object.entries(choice.options[1]))
      expect(after[label] - (before[label] ?? 0)).toBe(amount);
  });

  it("Add to budget is disabled when no band can pay", () => {
    set_cell(store.active_profile.bound_budgets, "Gold", "0");
    open();
    expect(
      add_buttons().every((b) => b.attributes("disabled") !== undefined),
    ).toBe(true);
  });

  it("gold in the looser bands pays too", () => {
    set_cell(store.active_profile.bound_budgets, "Gold", "0");
    set_cell(store.active_tradable_mats_owned, "Gold", "1000000");
    open();
    expect(add_buttons()[0].attributes("disabled")).toBeUndefined();
  });

  it("opens on the character's last tab, and keeps the tab on another character", async () => {
    const shown = () => wrapper.find('[aria-selected="true"]').text();
    const pick = (name: string) =>
      wrapper
        .findAll('[role="tab"]')
        .find((t) => t.text() === name)
        .trigger("click");
    const [first] = store.roster_config.profiles;
    const second = store.add_char(first.roster_id);
    const go = async (id: string) => {
      store.switch_profile(
        store.roster_config.profiles.findIndex((p) => p.id === id),
      );
      await flushPromises();
    };
    await go(first.id);
    open();
    expect(shown()).toBe("Bonus chests");
    await pick("Custom");
    wrapper.unmount();

    // the other character has its own
    await go(second.id);
    open();
    expect(shown()).toBe("Bonus chests");
    await pick("Paradise");
    // seen on the page, the tab stays and becomes the character's
    await go(first.id);
    expect(shown()).toBe("Paradise");
    wrapper.unmount();
    const saved = JSON.parse(JSON.stringify(to_saved(store.roster_config)));
    expect(from_saved(saved).profiles.map((p) => p.choice_tab)).toEqual([
      "Paradise",
      "Paradise",
    ]);

    first.choice_tab = "a tab since removed";
    open();
    expect(shown()).toBe("Bonus chests");
  });

  it("stops the runs on leaving", () => {
    open().unmount();
    expect(stop_jobs).toHaveBeenCalled();
    wrapper = undefined;
  });
});

describe("Paradise tab", () => {
  const tab = (name: string) =>
    wrapper.findAll('[role="tab"]').find((b) => b.text() === name);
  const button = (group: string, name: string) =>
    wrapper
      .findAll(`[aria-label="${group}"] button`)
      .find((b) => b.text() === name);
  // the 1750 Destiny base screen, every option of which gives something
  const open_paradise = async () => {
    open();
    await tab("Paradise").trigger("click");
    await button("Paradise item level", "1750").trigger("click");
  };

  it("queues only its own runs, base first, and sorts by worth", async () => {
    want_upgrade(store.active_profile);
    await open_paradise();
    expect(queued()).toHaveLength(1);
    queued()[0].store(fake_out(0, 1000), fake_state());
    await wrapper.vm.$nextTick();
    const options = queued();
    expect(options).toHaveLength(worth_cells().length);
    // a T4 character keeps only the shards, juice and gold of Serca rewards, so most read the same
    const labels = worth_cells().map((c) => c.attributes("aria-label"));
    const job = (name: string) =>
      options[labels.findIndex((x) => x.startsWith(name))];
    job("Ancient Bracelet Chest").store(fake_out(0, 1100), fake_state());
    job("5,500 Gold Bars").store(fake_out(0, 1300), fake_state());
    await wrapper.vm.$nextTick();
    const cells = worth_cells();
    expect(cells[0].attributes("aria-label")).toMatch(/^5,500 Gold Bars/);
    expect(cells[0].text()).toBe("+300");
    expect(cells[1].text()).toBe("+100");
    expect(cells.at(-1).attributes("aria-label")).toMatch(/^Lava's Breath/);
    expect(cells.at(-1).find('[aria-label="Loading"]').exists()).toBe(true);
  });

  it("Wealth runs that reward's Wealth option instead", async () => {
    want_upgrade(store.active_profile);
    await open_paradise();
    queued()[0].store(fake_out(0, 1000), fake_state());
    await wrapper.vm.$nextTick();
    const plain = queued().map((job) => job.hash);
    await wrapper.find('input[aria-label="Wealth"]').setValue(true);
    const wealth = queued().map((job) => job.hash);
    // each reward has its own tick, so only the first reward's run is new
    expect(wealth).toHaveLength(plain.length);
    expect(wealth.filter((x) => !plain.includes(x))).toHaveLength(1);
  });

  it("Netherworld has no Wealth to tick", async () => {
    await open_paradise();
    expect(wrapper.find('input[aria-label="Wealth"]').exists()).toBe(true);
    await button("Paradise mode", "Netherworld").trigger("click");
    expect(wrapper.find('input[aria-label="Wealth"]').exists()).toBe(false);
  });

  it("mode, item level and level are saved per character", async () => {
    await open_paradise();
    await button("Paradise mode", "Netherworld").trigger("click");
    await button("Paradise level", "Level 3").trigger("click");
    expect(store.active_profile.choice_levels).toMatchObject({
      "Paradise mode": "Netherworld",
      "Paradise level": "Level 3",
      "Paradise: Destiny": "1750",
    });
  });
});

describe("Custom tab", () => {
  const open_custom = async () => {
    open();
    await wrapper
      .findAll('[role="tab"]')
      .find((b) => b.text() === "Custom")
      .trigger("click");
  };
  const add = async (option: string, label: string, amount: number) => {
    await wrapper.find(`[aria-label="${option} add material"]`).setValue(label);
    await wrapper.find(`[aria-label="${option} ${label}"]`).setValue(amount);
  };

  it("runs only options that give something, saved for the roster", async () => {
    want_upgrade(store.active_profile);
    await open_custom();
    expect(queued()).toHaveLength(1);
    queued()[0].store(fake_out(0, 1000), fake_state());
    await wrapper.vm.$nextTick();
    expect(queued()).toEqual([]);

    await add("Option 1", "Red", 500);
    await add("Option 1", "Gold", -100);
    await wrapper
      .findAll("button")
      .find((b) => b.text() === "Add option")
      .trigger("click");
    await add("Option 3", "Blue", 1000);
    expect(
      store.roster_config.custom_choices[store.active_profile.roster_id]
        .options,
    ).toEqual([{ Red: 500, Gold: -100 }, {}, { Blue: 1000 }]);
    expect(queued()).toHaveLength(2);
    queued()[1].store(fake_out(0, 1200), fake_state());
    await wrapper.vm.$nextTick();
    // best first
    expect(worth_cells()[0].attributes("aria-label")).toBe("Option 3 worth");
    expect(worth_cells()[0].text()).toBe("+200");
  });

  it("adds an option to the band picked", async () => {
    await open_custom();
    await wrapper
      .findAll('[aria-label="Custom choice band"] button')
      .find((b) => b.text() === "Roster bound")
      .trigger("click");
    await add("Option 1", "Red", 500);
    // the empty option, worth 0, sorts above the one not run
    await add_buttons()
      .find((b) => b.attributes("disabled") === undefined)
      .trigger("click");
    expect(input_column_to_num(store.active_roster_mats_owned).Red).toBe(500);
  });
});

describe("Shop tab", () => {
  // a period on sale now and one before it, the exchange at 16,000 gold per 100 Crystals
  const start = Date.now() - 3600_000;
  const iso = (ms: number) =>
    new Date(ms).toISOString().replace(/\.\d+Z$/, "Z");
  const fetched = vi.fn(async (url: string) => ({
    ok: true,
    json: async () =>
      url.endsWith("/mari")
        ? {
            [iso(start - 12 * 3600_000)]: [
              {
                name: "Lava's Breath (Bound) [10]",
                crystals: 45,
                contents: [
                  { name: "Lava's Breath (Bound)", id: 66111031, count: 10 },
                ],
              },
            ],
            [iso(start)]: [
              {
                name: "Destiny Shard Pouch (S) [10]",
                crystals: 35,
                contents: [
                  {
                    name: "Destiny Shard Pouch (S)",
                    id: 66130241,
                    count: 10,
                    contents: [{ name: "Destiny Shard", id: 18, count: 1000 }],
                  },
                ],
              },
              {
                name: "Guild Honor Banner [x5]",
                crystals: 40,
                contents: [
                  { name: "Guild Honor Banner", id: 120233, count: 5 },
                ],
              },
            ],
          }
        : {
            gold_per_100_crystals: 16000,
            royal_per_100_crystals: 238,
            offers: SHOP_OFFERS,
          },
  }));
  beforeEach(() => vi.stubGlobal("fetch", fetched));
  afterEach(() => vi.unstubAllGlobals());

  const open_shop = async () => {
    open();
    await wrapper
      .findAll('[role="tab"]')
      .find((b) => b.text() === "Shop")
      .trigger("click");
    await flushPromises();
  };
  const titles = () =>
    wrapper.findAll('[aria-label="Offer"]').map((cell) => cell.text());

  it("says so for a region without shop data", async () => {
    store.roster_config.all_regions[store.active_profile.roster_id] = "kr";
    await open_shop();
    expect(wrapper.text()).toContain(
      "F4 shop data not available for region KR",
    );
  });

  it("lists Mari's deals for gold, the packages only for cash, worth after the price", async () => {
    want_upgrade(store.active_profile);
    await open_shop();
    // the banner gives no material
    expect(titles()).toEqual([
      "Lava's Breath (Bound) [10]",
      "Destiny Shard Pouch (S) [10]",
    ]);
    expect(wrapper.text()).toContain("on sale:");
    expect(wrapper.text()).toContain("Mari, back in 13d 10h");
    queued()[0].store(fake_out(0, 1000), fake_state());
    await wrapper.vm.$nextTick();
    expect(queued()).toHaveLength(2);
    // 35 Crystals at 16,000 per 100 cost 5,600 gold
    // in the list's order
    const pouch = queued()[1];
    pouch.store(fake_out(0, 7000), fake_state());
    await wrapper.vm.$nextTick();
    expect(
      wrapper.find('[aria-label="Destiny Shard Pouch (S) [10] worth"]').text(),
    ).toBe("+400");

    await wrapper
      .findAll('[aria-label="Pay with"] button')
      .find((b) => b.text() === "Cash")
      .trigger("click");
    expect(store.roster_config.shop_settings.cash).toBe(true);
    expect(titles()).toContain("[Monthly] T4 Growth Support Pack");
    expect(titles()).not.toContain("Neon Gamer Pack");
  });

  it("adds an offer's materials to the roster-bound budget", async () => {
    await open_shop();
    await add_buttons()[1].trigger("click");
    const owned = input_column_to_num(store.active_roster_mats_owned);
    expect(owned.Shards + owned["Lava's Breath"]).toBeGreaterThan(0);
  });
});
