import { afterEach, describe, expect, it, vi } from "vitest";
import { ruCharacter, ruPage, ruRoster } from "../../../cloudflare/ru.js";
import {
  fetch_char,
  fetch_roster,
  market_to_uwuowo_region,
  profile_link,
  ru_to_result,
  source_name,
} from "@/Components/Common/Uwuowo/UwuowoUtils";
import { name_problem } from "@/Utils/Helpers";
import t4 from "./fixtures/ru_t4.html?raw";
import sidereal from "./fixtures/ru_sidereal.html?raw";
import not_found from "./fixtures/ru_not_found.html?raw";

afterEach(() => vi.unstubAllGlobals());

const serve = (body: string, status = 200) => {
  const fn = vi.fn(async (_url: string) => new Response(body, { status }));
  vi.stubGlobal("fetch", fn);
  return fn;
};
// what the Worker sends, through JSON as on the wire
const worker = (page: string) => JSON.parse(JSON.stringify(ruCharacter(page)));

describe("Worker: ruPage", () => {
  it("a page, null when there is no such character, an error for anything else", async () => {
    serve(t4);
    expect(await ruPage("ТестЗакалка")).toBe(t4);
    serve(not_found);
    expect(await ruPage("Нет")).toBeNull();
    serve(
      not_found.replace(/Персонаж[^<]*/, "Информация о персонаже отсутствует."),
    );
    expect(await ruPage("Пусто")).toBeNull();
    serve("");
    await expect(ruPage("Тест")).rejects.toThrow("no character page");
    serve("", 503);
    await expect(ruPage("Тест")).rejects.toThrow("RU armory 503");
  });
});

describe("Worker: ruCharacter", () => {
  it("T4 with advanced honing", () => {
    const c = worker(t4);
    expect([c.name, c.class, c.ilvl]).toEqual([
      "ТестЗакалка",
      "berserker_female",
      1714.5,
    ]);
    expect(c.items.weapon).toEqual({
      honing: 20,
      kind: "t4",
      ilvl: 1730,
      adv: 40,
    });
    expect(c.items.upper_body.adv).toBe(22);
    expect(c.items.bracer).toBeUndefined();
  });

  it("Serca, a sidereal weapon and a vambrace", () => {
    const { items } = worker(sidereal);
    expect(items.weapon).toEqual({ honing: 10, kind: "esther", ilvl: 1830 });
    expect(items.head).toEqual({ honing: 25, kind: "serca", ilvl: 1800 });
    expect(items.bracer.honing).toBe(25);
  });

  it("honing of gear before T4 counts as none", () => {
    const old = t4
      .replace("Ур. 19: Шлем", "Ур. 12: Шлем")
      .replace("Ур. предмета: 1705", "Ур. предмета: 1445");
    expect(worker(old).items.head.honing).toBe(0);
  });
});

describe("Worker: ruRoster", () => {
  it("the character's server only", () => {
    expect(ruRoster(t4)).toEqual(["ТестЗакалка", "ТестЭсдо"]);
    expect(ruRoster(null)).toBeNull();
  });
});

describe("RU import on the site", () => {
  it("maps the Worker's character onto pieces and class, as gear from before Part 2", () => {
    const result = ru_to_result(worker(t4));
    expect(result.class_name).toBe("Slayer");
    expect(result.achieved_ilevel).toBe("1,714.50");
    // head, shoulder, chest, pants, gloves, weapon, vambrace
    expect(result.pieces.map((p) => p.plus_n)).toEqual([
      19, 19, 20, 20, 19, 20, 0,
    ]);
    expect(result.pieces.slice(0, 6).map((p) => p.adv)).toEqual([
      20, 20, 22, 30, 30, 40,
    ]);
    expect(result.pieces.some((p) => p.part2)).toBe(false);
  });

  it("a sidereal weapon counts as +25 Serca at +10", () => {
    const { pieces } = ru_to_result(worker(sidereal));
    expect(pieces[5]).toMatchObject({
      plus_n: 25,
      tier: 1,
      ilevel: 1830,
      sidereal_level: 10,
    });
    expect(pieces[6].plus_n).toBe(25);
  });

  it("fetches from the Worker's RU route", async () => {
    const fn = serve(JSON.stringify(worker(t4)));
    expect(typeof (await fetch_char("RU", "Маг"))).not.toBe("string");
    expect(fn.mock.calls[0][0]).toMatch(
      /\/character\/RU\/%D0%9C%D0%B0%D0%B3\/$/,
    );
    serve(JSON.stringify(["Маг", "Бард"]));
    expect(await fetch_roster("RU", "Маг")).toEqual(["Маг", "Бард"]);
    serve("null");
    expect(await fetch_char("RU", "Нет")).toBe(
      "Character: Нет not found (region: RU)",
    );
  });

  it("names, source and profile page", () => {
    expect(market_to_uwuowo_region("ru")).toBe("RU");
    for (const ok of ["Маг", "МастерУнь", "Zonterella"])
      expect(name_problem(ok, "RU"), ok).toBeNull();
    expect(name_problem("승건", "RU")).toBe("Latin or cyrillic letters only");
    expect(name_problem("Маг", "NA")).toBe("Latin letters only");
    expect(source_name("RU")).toBe("the RU armory");
    expect(profile_link("RU", "Маг")).toMatch(/xn--p1ai\/.*\/%D0%9C/);
  });
});
