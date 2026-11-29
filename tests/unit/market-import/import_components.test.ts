import { afterEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { createPinia, setActivePinia } from "pinia";
import FetchRosterButton from "@/Components/Common/Uwuowo/FetchRosterButton.vue";
import FetchCharButton from "@/Components/Common/Uwuowo/FetchCharButton.vue";
import Uwuowo from "@/Components/Common/Uwuowo/Uwuowo.vue";
import { fill_default_names, useRosterStore } from "@/Stores/RosterConfig";
import { new_char_profile } from "@/Stores/CharacterProfile";
import char_t4 from "./fixtures/char_t4.html?raw";
import char_mixed from "./fixtures/char_mixed.html?raw";
import char_serca from "./fixtures/char_serca.html?raw";
import roster from "./fixtures/roster.html?raw";

// serves pages by the last path segments of the Worker URL
function serve(pages: Record<string, string | null>) {
  const fn = vi.fn((url: string) => {
    const key = Object.keys(pages).find((k) => String(url).endsWith(k));
    const html = key === undefined ? null : pages[key];
    return Promise.resolve({
      ok: html !== null,
      text: () => Promise.resolve(html ?? "Upstream error: 502"),
    });
  });
  vi.stubGlobal("fetch", fn);
  return fn;
}

// pinia with profiles named `names`, roster ids from `rosters`
function pinia_with(names: string[], rosters: number[] = []) {
  const pinia = createPinia();
  setActivePinia(pinia);
  const cfg = useRosterStore().roster_config;
  cfg.profiles = names.map((char_name, i) => ({
    ...new_char_profile(),
    char_name,
    roster_id: String(rosters[i] ?? 0),
  }));
  cfg.roster_default_names = {};
  fill_default_names(useRosterStore().roster_config);
  return pinia;
}

const opts = (pinia: any, props: any) => ({
  props,
  global: { plugins: [pinia], stubs: { teleport: true } },
});
const button = (w: any, text: string) =>
  w.findAll("button").find((b: any) => b.text() === text);

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

describe("FetchRosterButton", () => {
  it("fetches only the missing characters, one at a time, and confirms all", async () => {
    const fn = serve({
      "/NA/Alpha/roster": roster,
      "/NA/Beta/": char_t4,
      "/NA/Gamma/": char_serca,
    });
    const apply = vi.fn();
    const w = mount(
      FetchRosterButton,
      opts(pinia_with(["Alpha"]), {
        region: "NA",
        any_char_name: "Alpha",
        apply,
      }),
    );
    await button(w, "Fetch other characters in the roster").trigger("click");
    await flushPromises();
    expect(
      fn.mock.calls.map((c) => String(c[0]).split("/character")[1]),
    ).toEqual(["/NA/Alpha/roster", "/NA/Beta/", "/NA/Gamma/"]);
    expect(w.text()).toContain("Are these your children?");
    expect(w.text()).toContain("Class: Bard");
    expect(w.text()).toContain("Class: Berserker");

    await button(w, "Confirm all").trigger("click");
    expect(apply.mock.calls.map((c) => [c[1], c[0].length])).toEqual([
      ["Beta", 7],
      ["Gamma", 7],
    ]);
    expect(w.text()).not.toContain("Are these your children?");
  });

  it("confirming one by one closes the popup on the last", async () => {
    serve({
      "/NA/Alpha/roster": roster,
      "/NA/Beta/": char_t4,
      "/NA/Gamma/": null,
    });
    const apply = vi.fn();
    const w = mount(
      FetchRosterButton,
      opts(pinia_with(["Alpha"]), {
        region: "NA",
        any_char_name: "Alpha",
        apply,
      }),
    );
    await button(w, "Fetch other characters in the roster").trigger("click");
    await flushPromises();
    expect(w.text()).toContain("Gamma failed: Fetching failed");
    // Gamma failed, so Beta is not the last panel and the popup stays open
    await button(w, "Confirm").trigger("click");
    expect(apply).toHaveBeenCalledWith(expect.any(Array), "Beta", "Bard");
    expect(w.text()).not.toContain("Class: Bard");
    expect(w.text()).toContain("Gamma failed");
  });

  it("says when the whole roster is already here, or spread over rosters", async () => {
    serve({ "/NA/Alpha/roster": roster });
    const w = mount(
      FetchRosterButton,
      opts(pinia_with(["Alpha", "Beta", "Gamma"]), {
        region: "NA",
        any_char_name: "Alpha",
        apply: vi.fn(),
      }),
    );
    await button(w, "Fetch other characters in the roster").trigger("click");
    await flushPromises();
    expect(w.text()).toContain("are already here.");

    const w2 = mount(
      FetchRosterButton,
      opts(pinia_with(["Alpha", "Beta", "Gamma"], [0, 0, 5]), {
        region: "NA",
        any_char_name: "Alpha",
        apply: vi.fn(),
      }),
    );
    await button(w2, "Fetch other characters in the roster").trigger("click");
    await flushPromises();
    expect(w2.text()).toContain("somewhere in Honing Forecast.");
    expect(w2.text()).toContain("(Roster 2) Gamma");
  });
});

describe("FetchCharButton", () => {
  it("shows the parsed character and applies it on confirm", async () => {
    serve({ "/NA/Beta/": char_t4 });
    const apply = vi.fn();
    const w = mount(
      FetchCharButton,
      opts(pinia_with(["Beta"]), { region: "NA", char_name: "Beta", apply }),
    );
    await w.find("button").trigger("click");
    await flushPromises();
    expect(w.text()).toContain("This you?");
    expect(w.text()).toContain("Achieved ilevel: 1,712.50");
    expect(w.text()).not.toContain("(T4)");
    await button(w, "Confirm").trigger("click");
    expect(apply).toHaveBeenCalledWith(expect.any(Array), "Beta", "Bard");
    expect(w.text()).not.toContain("This you?");
  });

  it("mixed gear has a single confirm, no tier choice", async () => {
    serve({ "/NA/Beta/": char_mixed });
    const apply = vi.fn();
    const w = mount(
      FetchCharButton,
      opts(pinia_with(["Beta"]), { region: "NA", char_name: "Beta", apply }),
    );
    await w.find("button").trigger("click");
    await flushPromises();
    expect(w.text()).not.toContain("both Serca gear and T4 gear");
    expect(button(w, "Confirm (T4)")).toBeUndefined();
    await button(w, "Confirm").trigger("click");
    expect(apply).toHaveBeenLastCalledWith(
      expect.any(Array),
      "Beta",
      "Sorceress",
    );
  });

  it("shows the error and a link on failure; disabled without a region", async () => {
    serve({});
    const w = mount(
      FetchCharButton,
      opts(pinia_with(["Beta"]), {
        region: "NA",
        char_name: "Beta",
        apply: vi.fn(),
      }),
    );
    await w.find("button").trigger("click");
    await flushPromises();
    expect(w.text()).toContain("Fetching failed with message");
    expect(
      w.find('a[href="https://lostark.bible/character/NA/Beta"]').exists(),
    ).toBe(true);
    expect(button(w, "Confirm")).toBeUndefined();

    const off = mount(
      FetchCharButton,
      opts(pinia_with(["Beta"]), {
        region: null,
        char_name: "Beta",
        apply: vi.fn(),
      }),
    );
    expect(off.find("button").attributes("disabled")).toBeDefined();
  });
});

describe("late results", () => {
  it("a result that lands after the name changed is dropped", async () => {
    let resolve: (v: any) => void;
    vi.stubGlobal(
      "fetch",
      vi.fn(() => new Promise((r) => (resolve = r))),
    );
    const w = mount(
      FetchCharButton,
      opts(pinia_with(["Beta"]), {
        region: "NA",
        char_name: "Beta",
        apply: vi.fn(),
      }),
    );
    await w.find("button").trigger("click");
    await w.setProps({ char_name: "Other" });
    resolve({ ok: true, text: () => Promise.resolve(char_t4) });
    await flushPromises();
    expect(w.text()).not.toContain("This you?");
  });

  it("the roster import stops when the roster's name changes", async () => {
    let release: () => void;
    const gate = new Promise<void>((r) => (release = r));
    const fn = vi.fn(async (url: string) => {
      if (String(url).endsWith("/Beta/")) await gate;
      const html = String(url).endsWith("roster") ? roster : char_t4;
      return { ok: true, text: () => Promise.resolve(html) };
    });
    vi.stubGlobal("fetch", fn);
    const w = mount(
      FetchRosterButton,
      opts(pinia_with(["Alpha"]), {
        region: "NA",
        any_char_name: "Alpha",
        apply: vi.fn(),
      }),
    );
    await button(w, "Fetch other characters in the roster").trigger("click");
    await flushPromises();
    await w.setProps({ any_char_name: "Zed" });
    release();
    await flushPromises();
    expect(fn).toHaveBeenCalledTimes(2); // Gamma never fetched
    expect(w.text()).not.toContain("Class: Bard");
  });
});

describe("Uwuowo", () => {
  const mount_uwuowo = (name: string, region = "nae") => {
    const pinia = pinia_with([name]);
    const profile = useRosterStore().roster_config.profiles[0];
    return {
      profile,
      w: mount(Uwuowo, opts(pinia, { profile, region, hide_region: true })),
    };
  };
  const fetch_button = (w: any) =>
    w.findAll("button").find((b: any) => b.text() !== "Ok");

  it("a name change is cleaned, stored and triggers a fetch", async () => {
    const fn = serve({ "/NA/Newname/": char_t4 });
    const { w, profile } = mount_uwuowo("Beta");
    await w.find("input").setValue("  neWNAME ");
    expect(profile.char_name).toBe("Newname");
    await flushPromises();
    expect(fn).toHaveBeenCalledTimes(1);
  });

  it("does not fetch on a name change in the custom region", async () => {
    const fn = serve({});
    const { w } = mount_uwuowo("Beta", "Custom");
    await w.find("input").setValue("Other");
    await flushPromises();
    expect(fn).not.toHaveBeenCalled();
  });

  it("an invalid name reddens the fetch button, not the box, and blocks the fetch", async () => {
    const fn = serve({});
    const { w } = mount_uwuowo("Beta");
    await w.find("input").setValue("Bob2");
    await flushPromises();
    expect(fn).not.toHaveBeenCalled();
    expect(w.find("input").classes()).not.toContain("text-(--warning)");
    expect(fetch_button(w).classes()).toContain("text-(--warning)!");
    expect(fetch_button(w).text()).toBe("Cannot contain numbers");
    expect(fetch_button(w).attributes("disabled")).toBeDefined();
  });

  it("an empty name shows the hint and asks for a name, not in red", async () => {
    const fn = serve({});
    const { w, profile } = mount_uwuowo("Beta");
    await w.find("input").setValue("  ");
    await flushPromises();
    expect(profile.char_name).toBe("");
    expect(fn).not.toHaveBeenCalled();
    expect((w.find("input").element as HTMLInputElement).value).toBe("");
    expect(w.find("input").attributes("placeholder")).toBe("Newchar");
    expect(w.find("input").classes()).not.toContain("text-(--warning)");
    expect(fetch_button(w).text()).toBe("Enter a name to fetch");
    expect(fetch_button(w).attributes("disabled")).toBeDefined();
  });
});
