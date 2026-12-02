import { afterEach, describe, expect, it, vi } from "vitest";
import {
  KR_SLUGS,
  krCharacter,
  krPrices,
  krRoster,
} from "../../../cloudflare/kr.js";
import {
  fetch_char,
  fetch_roster,
  kr_to_result,
  profile_link,
  source_name,
} from "@/Components/Common/Uwuowo/UwuowoUtils";
import { fetch_market_data, parse_response } from "@/Utils/MarketDataFetcher";
import { fetch_gems } from "@/Utils/GemDataFetcher";
import armory from "./fixtures/kr_armory.json";
import siblings from "./fixtures/kr_siblings.json";

afterEach(() => vi.unstubAllGlobals());

// what the Worker sends for each fixture, through JSON as on the wire
const worker = (sheet: any) => JSON.parse(JSON.stringify(krCharacter(sheet)));

describe("Worker: krCharacter", () => {
  it("Serca armour, an Esther weapon and the vambrace", () => {
    expect(worker(armory.serca)).toEqual({
      name: "세르카",
      class: "호크아이",
      ilvl: 1805,
      items: {
        weapon: { honing: 10, kind: "esther", adv: 0, ilvl: 1830 },
        head: { honing: 25, kind: "serca", adv: 0, ilvl: 1800 },
        upper_body: { honing: 25, kind: "serca", adv: 0, ilvl: 1800 },
        lower_body: { honing: 25, kind: "serca", adv: 0, ilvl: 1800 },
        hand: { honing: 25, kind: "serca", adv: 0, ilvl: 1800 },
        shoulder: { honing: 25, kind: "serca", adv: 0, ilvl: 1800 },
        // the vambrace has a tier but no item level
        bracer: { honing: 25, kind: "serca", adv: 0, ilvl: null },
      },
    });
  });

  it("T4 relic and ancient sets with their advanced honing", () => {
    const relic = krCharacter(armory.t4);
    expect(relic.ilvl).toBe(1650.83);
    expect(relic.items.weapon).toEqual({
      honing: 11,
      kind: "t4",
      adv: 10,
      ilvl: 1655,
    });
    expect(relic.items.bracer).toBeUndefined();
    const ancient = krCharacter(armory.t4_ancient);
    expect(ancient.items.head).toEqual({
      honing: 20,
      kind: "t4",
      adv: 40,
      ilvl: 1730,
    });
    // accessories are left out
    expect(Object.keys(ancient.items)).not.toContain("necklace");
  });

  it("null when the API knows no such character", () => {
    expect(krCharacter(null)).toBeNull();
  });
});

describe("Worker: krRoster", () => {
  it("the named character's server only, highest item level first, any case", () => {
    expect(krRoster(siblings, "alt")).toEqual(["세르카", "Alt", "결단"]);
    expect(krRoster(siblings, "없음")).toBeNull();
    expect(krRoster(null, "결단")).toBeNull();
  });
});

describe("Worker: krPrices", () => {
  const hours = (...v: (number | null)[]) => [
    ...v,
    ...Array(24 - v.length).fill(null),
  ];
  const rows = [
    {
      day: "2026-12-02",
      body: JSON.stringify({
        "66102007/min": hours(900, 950, null),
        "66102007/recent": hours(1, 2, 3),
      }),
    },
    {
      day: "2026-12-01",
      body: JSON.stringify({
        "66102007/min": hours(800),
        "66130141/min": hours(null, null, 61),
      }),
    },
  ];

  it("newest hour of the newest day, else the day before; only wanted items", () => {
    const wanted = new Set([
      "destiny-crystallized-destruction-stone",
      "destiny-shard-pouch-s",
      "metallurgy-tremor-12-15",
    ]);
    expect(krPrices(rows, wanted)).toEqual([
      {
        item_slug: "destiny-crystallized-destruction-stone",
        price: 950,
        timestamp: Date.UTC(2026, 11, 2, 1) / 1000,
        source: "kr",
      },
      {
        item_slug: "destiny-shard-pouch-s",
        price: 61,
        timestamp: Date.UTC(2026, 11, 1, 2) / 1000,
        source: "kr",
      },
    ]);
    expect(krPrices(rows, new Set())).toEqual([]);
  });

  it("every KR slug is one the site maps to a bundle, and every item the site asks for has one", async () => {
    const listed = Object.values(KR_SLUGS).map((item_slug) => ({
      item_slug,
      price: 1,
    }));
    expect(Object.keys(parse_response(listed))).toHaveLength(listed.length);
    const fn = vi.fn((_url: string) =>
      Promise.resolve({ json: () => Promise.resolve([]) }),
    );
    vi.stubGlobal("fetch", fn);
    await fetch_market_data("kr");
    const asked = new URL(fn.mock.calls[0][0], "http://worker").searchParams
      .get("items")!
      .split(",");
    expect(new Set(Object.values(KR_SLUGS))).toEqual(new Set(asked));
  });
});

describe("KR import on the site", () => {
  function serve(body: any, ok = true) {
    const fn = vi.fn((_url: string) =>
      Promise.resolve({
        ok,
        text: () => Promise.resolve(JSON.stringify(body)),
      }),
    );
    vi.stubGlobal("fetch", fn);
    return fn;
  }

  it("maps the Worker's character onto pieces, sidereal and class", () => {
    const result = kr_to_result(worker(armory.serca));
    expect(result.class_name).toBe("Sharpshooter");
    expect(result.achieved_ilevel).toBe("1,805.00");
    // head, shoulder, chest, pants, gloves, weapon, vambrace
    expect(
      result.pieces
        .slice(0, 5)
        .every((p) => p.plus_n === 25 && p.tier === 1 && isNaN(p.adv)),
    ).toBe(true);
    expect(result.pieces[5]).toMatchObject({
      plus_n: 25,
      tier: 1,
      sidereal_level: 10,
      ilevel: 1830,
    });
    expect(result.pieces[6]).toMatchObject({ plus_n: 25, tier: 1 });

    const t4 = kr_to_result(worker(armory.t4));
    expect(t4.class_name).toBe("Destroyer");
    expect(t4.pieces[0]).toEqual({
      plus_n: 10,
      ilevel: 1650,
      tier: 0,
      adv: 10,
    });
    expect(t4.pieces[5]).toEqual({
      plus_n: 11,
      ilevel: 1655,
      tier: 0,
      adv: 10,
    });
    expect(t4.pieces[6].plus_n).toBe(0);
  });

  it("keeps an unknown class as the API names it", () => {
    expect(
      kr_to_result({ ...worker(armory.t4), class: "새직업" }).class_name,
    ).toBe("새직업");
  });

  it("fetch_char goes to the Worker's KR route, never lostark.bible", async () => {
    const fn = serve(worker(armory.t4_ancient));
    const result = await fetch_char("KR", "업화");
    expect(fn.mock.calls[0][0]).toMatch(
      /\/character\/KR\/%EC%97%85%ED%99%94\/$/,
    );
    expect(typeof result).not.toBe("string");
    expect((result as any).pieces[0]).toEqual({
      plus_n: 20,
      ilevel: 1730,
      tier: 0,
      adv: 40,
    });
  });

  it("not found and failures come back as messages", async () => {
    serve(null);
    expect(await fetch_char("KR", "없음")).toBe(
      "Character: 없음 not found (region: KR)",
    );
    serve("Rate limited", false);
    expect(await fetch_char("KR", "결단")).toMatch(/^Fetching failed/);
  });

  it("fetch_roster lists the Worker's names", async () => {
    const fn = serve(krRoster(siblings, "결단"));
    expect(await fetch_roster("KR", "결단")).toEqual(["세르카", "Alt", "결단"]);
    expect(fn.mock.calls[0][0]).toMatch(/\/character\/KR\/[^/]+\/roster$/);
  });

  it("the gems tab never fetches KR (no scanner passes)", async () => {
    const fn = vi.fn();
    vi.stubGlobal("fetch", fn);
    await fetch_gems("kr");
    expect(fn).not.toHaveBeenCalled();
  });

  it("names the right source and profile page", () => {
    expect(source_name("KR")).toBe("the KR API");
    expect(source_name("NA")).toBe("lostark.bible");
    expect(profile_link("KR", "결단")).toBe(
      "https://lostark.game.onstove.com/Profile/Character/%EA%B2%B0%EB%8B%A8",
    );
    expect(profile_link("CE", "Bob")).toBe(
      "https://lostark.bible/character/CE/Bob",
    );
  });
});
