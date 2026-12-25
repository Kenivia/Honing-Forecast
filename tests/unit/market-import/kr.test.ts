import { afterEach, describe, expect, it, vi } from "vitest";
import {
  kr,
  KR_PART2,
  KR_SLUGS,
  krCharacter,
  krPriceSlug,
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

describe("Worker: kr", () => {
  it("names a redirect instead of parsing its HTML page", async () => {
    const redirect = (to: string) =>
      vi.stubGlobal(
        "fetch",
        async () =>
          new Response(null, { status: 302, headers: { location: to } }),
      );
    redirect("https://developer-lostark.game.onstove.com/maintenance");
    await expect(kr({}, "/news/notices")).rejects.toThrow("KR API 503");
    redirect("https://developer-lostark.game.onstove.com/notfound");
    await expect(kr({}, "/auctions/items", {})).rejects.toThrow(
      /302 to .*notfound \(\/auctions\/items\)/,
    );
  });
});

describe("Worker: krCharacter", () => {
  it("the slots' honing, without the accessories", () => {
    const armour = { honing: 22, kind: "serca", ilvl: 1795 };
    const ancient = { honing: 25, kind: "serca", ilvl: 1815 };
    expect(worker(armory.ancient)).toEqual({
      name: "고대",
      class: "서머너",
      ilvl: 1802.5,
      items: {
        weapon: ancient,
        head: armour,
        shoulder: armour,
        upper_body: armour,
        lower_body: armour,
        hand: armour,
        bracer: ancient,
        belt: { ...ancient, honing: 0 },
      },
    });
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

describe("Worker: KR_SLUGS", () => {
  it("every KR slug is one the site maps to a bundle, and every item the site asks for has one", async () => {
    const slugs = [...Object.keys(KR_SLUGS).map(Number), ...KR_PART2].map(
      krPriceSlug,
    );
    const listed = slugs.map((item_slug) => ({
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
    expect(new Set(slugs)).toEqual(new Set(asked));
    expect(krPriceSlug(66420011)).toBe("kr-66420011");
    expect(krPriceSlug(66420003)).toBeUndefined();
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

  it("maps the Worker's character onto pieces and class", () => {
    const result = kr_to_result(worker(armory.relic));
    expect(result.class_name).toBe("Guardianknight");
    expect(result.achieved_ilevel).toBe("1,786.87");
    // head, shoulder, chest, pants, gloves, weapon, vambrace, belt
    expect(result.pieces.map((p) => p.plus_n)).toEqual([
      20, 20, 20, 20, 20, 21, 21, 0,
    ]);
    expect(result.pieces.every((p) => p.tier === 1 && isNaN(p.adv))).toBe(true);
  });

  it("keeps an unknown class as the API names it", () => {
    expect(
      kr_to_result({ ...worker(armory.relic), class: "새직업" }).class_name,
    ).toBe("새직업");
  });

  it("fetch_char goes to the Worker's KR route, never lostark.bible", async () => {
    const fn = serve(worker(armory.relic));
    const result = await fetch_char("KR", "업화");
    expect(fn.mock.calls[0][0]).toMatch(
      /\/character\/KR\/%EC%97%85%ED%99%94\/$/,
    );
    expect(typeof result).not.toBe("string");
    expect((result as any).pieces[0]).toEqual({
      plus_n: 20,
      ilevel: 1785,
      tier: 1,
      adv: NaN,
      part2: true,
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

  it("the gems tab fetches KR's gems (the collector's)", async () => {
    const fn = vi.fn(
      async (_url: string) => new Response('{"at":"x","searches":[]}'),
    );
    vi.stubGlobal("fetch", fn);
    await fetch_gems("kr");
    expect(String(fn.mock.calls[0][0])).toMatch(/\/latest\/gems\/kr$/);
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
