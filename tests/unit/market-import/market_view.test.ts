import { beforeEach, describe, expect, it, vi } from "vitest";
import { h } from "vue";
import { createMemoryHistory, createRouter, RouterView } from "vue-router";
import { flushPromises, mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import MarketView from "@/Components/Market/MarketView.vue";
import BudgetGrid from "@/Components/Market/BudgetGrid.vue";
import {
  create_default_owned_input_column,
  useRosterStore,
} from "@/Stores/RosterConfig";
import { from_saved, to_saved } from "@/Stores/SavedConfig";
import { useRuntimeStore } from "@/Stores/RuntimeState";
import { input_column_to_num } from "@/Utils/InputColumn";
import { start_fetch } from "@/Utils/MarketDataFetcher";

vi.mock("@/Utils/MarketDataFetcher", async (orig) => ({
  ...(await orig<typeof import("@/Utils/MarketDataFetcher")>()),
  start_fetch: vi.fn(),
}));

// renders both slots in place of the responsive sidebar, whose footer would need a router
vi.mock("@/Components/Common/Sidebar.vue", () => ({
  default: {
    setup:
      (_: any, { slots }: any) =>
      () =>
        h("div", [slots.sidebar?.({ close: () => {} }), slots.main?.()]),
  },
}));

// MarketView at its materials sub-page; `setup` edits the store before mounting
async function mount_view(setup?: () => void) {
  const pinia = createPinia();
  setActivePinia(pinia);
  setup?.();
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      {
        path: "/market-mats",
        name: "market",
        component: MarketView,
        children: [
          {
            path: "materials",
            name: "market-materials",
            component: BudgetGrid,
          },
        ],
      },
    ],
  });
  await router.push("/market-mats/materials");
  await router.isReady();
  return mount(
    { render: () => h(RouterView) },
    {
      global: { plugins: [pinia, router] },
    },
  );
}

const row = (w: any, tier: string, label: string) =>
  w.find(`[aria-label="${tier}"]`).find(`[aria-label="${label}"]`);

beforeEach(() => vi.mocked(start_fetch).mockClear());

describe("market sidebar", () => {
  it("changing region stores it and fetches it", async () => {
    const w = await mount_view();
    await w.find("select.selector").setValue("euc");
    expect(
      useRosterStore().roster_config.all_regions[
        useRosterStore().roster_ids[0]
      ],
    ).toBe("euc");
    expect(start_fetch).toHaveBeenCalledWith("euc");
  });

  it("fetch button forces a fetch; custom disables it and hides the overwrite toggle", async () => {
    const w = await mount_view();
    const btn = () =>
      w.findAll("button").find((b) => b.text().includes("Fetch Market Data"));
    await btn().trigger("click");
    expect(start_fetch).toHaveBeenCalledWith("nae", true);
    expect(w.text()).toContain("Overwrite manual prices");
    useRosterStore().roster_config.all_regions[useRosterStore().roster_ids[0]] =
      "Custom";
    await flushPromises();
    expect(btn().attributes("disabled")).toBeDefined();
    expect(w.text()).not.toContain("Overwrite manual prices");
  });

  it("the overwrite toggle sets the flag and re-applies prices", async () => {
    const w = await mount_view();
    await w.find('input[type="checkbox"]').setValue(false);
    expect(useRosterStore().roster_config.overwrite_manual_prices).toBe(false);
    expect(start_fetch).toHaveBeenCalledWith("nae");
  });

  it("shows fetch status", async () => {
    const w = await mount_view();
    const runtime = useRuntimeStore();
    expect(w.text()).toContain("✅");
    runtime.market_fetch_failed.nae = true;
    await flushPromises();
    expect(w.text()).toContain("Failed");
    runtime.market_fetch_failed.euc = false;
    await flushPromises();
    expect(w.text()).toContain("Failed"); // only the shown region counts
    runtime.is_fetching.nae = true;
    await flushPromises();
    expect(w.text()).toContain("Fetching...");
  });

  it("roster picker switches the shown roster", async () => {
    const w = await mount_view(() => {
      const store = useRosterStore();
      const second = {
        ...store.roster_config.profiles[0],
        id: "b",
        roster_id: "3",
      };
      store.roster_config.profiles.push(second);
      store.roster_config.roster_mats_owned[3] =
        create_default_owned_input_column();
      store.roster_config.tradable_mats_owned[3] =
        create_default_owned_input_column();
      store.roster_config.all_regions[3] = "euc";
      store.roster_config.roster_mats_owned[3].values.Red = "42";
    });
    await w.findAll("select.selector")[1].setValue("3");
    const input = row(w, "T4 materials", "Red").find(
      'input[aria-label="Roster bound owned"]',
    );
    expect((input.element as HTMLInputElement).value).toBe("42");
  });
});

describe("the roster last picked", () => {
  it("is shown again, the first once it is gone", async () => {
    const w = await mount_view(() => useRosterStore().add_roster("nae"));
    const store = useRosterStore();
    const [first, second] = store.roster_ids;
    const shown = (view: typeof w) =>
      (view.find('[aria-label="Active roster"]').element as HTMLSelectElement)
        .value;
    expect(shown(w)).toBe(first);
    await w.find('[aria-label="Active roster"]').setValue(second);
    const saved = JSON.parse(JSON.stringify(to_saved(store.roster_config)));
    w.unmount();

    const again = await mount_view(
      () => (useRosterStore().roster_config = from_saved(saved)),
    );
    expect(shown(again)).toBe(second);
    useRosterStore().roster_config.market_roster = "a deleted roster";
    await flushPromises();
    expect(shown(again)).toBe(first);
  });
});

describe("budget grid", () => {
  it("lists only the new materials on KR, with editable prices", async () => {
    const w = await mount_view();
    expect(w.find('[aria-label="Materials"]').exists()).toBe(false);
    const store = useRosterStore();
    store.roster_config.all_regions[store.roster_ids[0]] = "kr";
    await flushPromises();
    for (const old of ["T4 materials", "Serca materials"])
      expect(w.find(`[aria-label="${old}"]`).exists()).toBe(false);
    expect(row(w, "Materials", "Red").exists()).toBe(false);
    await row(w, "Materials", "Life Red")
      .find('input[aria-label="Market price"]')
      .setValue("61");
    expect(store.active_effective_prices["Life Red"]).toBe(61);
  });

  it("edits the store through the roster cell", async () => {
    const w = await mount_view();
    const input = row(w, "T4 materials", "Red").find(
      'input[aria-label="Roster bound owned"]',
    );
    await input.setValue("100+20");
    expect(
      useRosterStore().roster_config.roster_mats_owned[
        useRosterStore().roster_ids[0]
      ].values.Red,
    ).toBe((120).toLocaleString());
  });

  it("shard price follows the chosen bag", async () => {
    const w = await mount_view();
    const cfg = useRosterStore().roster_config;
    cfg.mats_prices.nae.values["Shards x1000"] = "11";
    cfg.mats_prices.nae.values["Shards x3000"] = "33";
    await flushPromises();
    const shards = row(w, "T4 materials", "Shards");
    const price = () =>
      (shards.find('input[aria-label="Market price"]').element as any).value;
    expect(price()).toBe("33");
    await shards.find('select[aria-label="Shards bundle size"]').setValue(1000);
    expect(cfg.selected_bundles.nae.Shards).toBe(1000);
    expect(price()).toBe("11");
    await shards.find('input[aria-label="Market price"]').setValue("12");
    expect(cfg.mats_prices.nae.values["Shards x1000"]).toBe("12");
    expect(cfg.mats_prices.nae.values["Shards x3000"]).toBe("33");
  });

  it("effective Serca price takes the cheaper of buying and converting", async () => {
    const w = await mount_view();
    const cfg = useRosterStore().roster_config;
    cfg.mats_prices.nae.values["Red x100"] = "100";
    cfg.mats_prices.nae.values["Serca Red x100"] = "1,000";
    cfg.mats_prices.nae.values["Blue x100"] = "100";
    cfg.mats_prices.nae.values["Serca Blue x100"] = "400";
    await flushPromises();
    const red = row(w, "Serca materials", "Serca Red").text();
    expect(red).toContain("5"); // 1 per unit * 5
    expect(red).toContain("Convert T4");
    const blue = row(w, "Serca materials", "Serca Blue").text();
    expect(blue).toContain("Buy Serca");
    // shared labels show no effective price
    expect(row(w, "Serca materials", "Gold").text()).not.toContain("Buy");
  });
});
