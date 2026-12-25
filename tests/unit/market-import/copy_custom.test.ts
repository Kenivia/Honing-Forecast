import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import CopyCustomPopup from "@/Components/Common/CopyCustomPopup.vue";
import { useRosterStore } from "@/Stores/RosterConfig";
import {
  custom_for_ru,
  offer_custom_copy,
  set_price,
} from "@/Utils/MarketDataFetcher";

let store: ReturnType<typeof useRosterStore>;
const value = (region: "ru" | "Custom", key: string) =>
  store.roster_config.mats_prices[region].values[key];
beforeEach(() => {
  setActivePinia(createPinia());
  store = useRosterStore();
  store.roster_config.all_regions[store.roster_ids[0]] = "Custom";
});
afterEach(() => (offer_custom_copy.value = false));

const popup = () =>
  mount(CopyCustomPopup, { global: { stubs: { teleport: true } } });
const click = (w: any, text: string) =>
  w
    .findAll("button")
    .find((b: any) => b.text() === text)
    .trigger("click");

describe("Custom prices to RU", () => {
  it("offers only what was typed under Custom and not already typed for RU", () => {
    expect(custom_for_ru()).toEqual([]);
    set_price("Custom", "Red x100", "4321");
    set_price("Custom", "Leaps x1", "77");
    set_price("ru", "Leaps x1", "88");
    expect(custom_for_ru().map((x) => x.key)).toEqual(["Red x100"]);
  });

  it("switching Custom to RU asks; Use copies them as typed prices", async () => {
    set_price("Custom", "Red x100", "4321");
    store.set_region(store.roster_ids[0], "ru");
    const w = popup();
    expect(w.text()).toContain("Red x100");
    await click(w, "Use Custom");
    expect(value("ru", "Red x100")).toBe("4,321");
    expect(store.roster_config.manual_prices.ru!["Red x100"]).toBeGreaterThan(
      0,
    );
    expect(value("Custom", "Red x100")).toBe("4,321");
    expect(offer_custom_copy.value).toBe(false);
  });

  it("a bag without a price isn't picked as the cheapest", async () => {
    set_price("Custom", "Shards x3000", "150");
    store.set_region(store.roster_ids[0], "ru");
    await click(popup(), "Use Custom");
    expect(store.roster_config.selected_bundles.ru.Shards).toBe(3000);
  });

  it("says how old RU's oldest fetched price is", () => {
    const row = (item_slug: string, days: number) => ({
      item_slug,
      price: 5,
      timestamp: Date.now() / 1000 - days * 86_400 - 60,
    });
    store.roster_config.latest_market_data.ru = [
      Date.now(),
      [row("destiny-leapstone", 3), row("lavas-breath", 25)],
    ];
    set_price("Custom", "Red x100", "4321");
    store.set_region(store.roster_ids[0], "ru");
    const text = popup().text();
    expect(text).toContain("but they are 25 days out of date.");
    expect(text).toContain("RU 25 days ago");
  });

  it("Keep changes nothing", async () => {
    set_price("Custom", "Red x100", "4321");
    const before = value("ru", "Red x100");
    store.set_region(store.roster_ids[0], "ru");
    await click(popup(), "Keep RU");
    expect(value("ru", "Red x100")).toBe(before);
    expect(offer_custom_copy.value).toBe(false);
  });

  it("doesn't ask with nothing typed, or for another switch", () => {
    store.set_region(store.roster_ids[0], "ru");
    expect(offer_custom_copy.value).toBe(false);
    set_price("Custom", "Red x100", "4321");
    store.set_region(store.roster_ids[0], "nae");
    store.set_region(store.roster_ids[0], "ru");
    expect(offer_custom_copy.value).toBe(false);
  });
});
