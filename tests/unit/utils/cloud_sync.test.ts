import fs from "node:fs";
import { describe, expect, it } from "vitest";
import {
  CloudSave,
  covers,
  decide,
  fingerprint,
  merged,
} from "@/Utils/CloudSync";
import { export_config, import_config } from "@/Stores/ConfigStorage";
import { rich_config } from "../stores/fixtures";

const save = (
  device: string,
  counters: Record<string, number>,
  saved_at = 0,
): CloudSave => ({
  device,
  n: 1,
  version: 14,
  counters,
  summary: { rosters: 1, chars: 1 },
  saved_at,
});

describe("counters", () => {
  it("covers and merges per device", () => {
    expect(covers({ a: 2, b: 1 }, { a: 2 })).toBe(true);
    expect(covers({ a: 1 }, { a: 2 })).toBe(false);
    expect(covers({ a: 1 }, { b: 1 })).toBe(false);
    expect(covers({}, {})).toBe(true);
    expect(merged({ a: 3, b: 1 }, { b: 2, c: 1 })).toEqual({
      a: 3,
      b: 2,
      c: 1,
    });
  });
});

describe("decide", () => {
  const me = "me";
  it("does nothing when every other save is behind this one", () => {
    const saves = [save("pc", { pc: 2 }), save(me, { pc: 2, me: 5 })];
    expect(decide(saves, me, { pc: 2, me: 5 }, true, false).kind).toBe("none");
  });
  it("ignores this device's own slot", () => {
    expect(
      decide([save(me, { me: 9 })], me, { me: 3 }, false, false).kind,
    ).toBe("none");
  });
  it("loads a save ahead of this one when nothing changed here", () => {
    const d = decide(
      [save("pc", { pc: 3, me: 1 })],
      me,
      { pc: 2, me: 1 },
      false,
      false,
    );
    expect(d).toMatchObject({ kind: "load", save: { device: "pc" } });
  });
  it("asks when this device changed too", () => {
    expect(
      decide([save("pc", { pc: 3 })], me, { pc: 2 }, true, false).kind,
    ).toBe("conflict");
  });
  it("asks when the other save lacks this device's uploads", () => {
    expect(
      decide([save("pc", { pc: 3 })], me, { pc: 2, me: 1 }, false, false).kind,
    ).toBe("conflict");
  });
  it("loads straight away on a fresh device, the newest save", () => {
    const d = decide(
      [save("pc", { pc: 1 }, 100), save("phone", { phone: 1 }, 200)],
      me,
      {},
      false,
      true,
    );
    expect(d).toMatchObject({ kind: "load", save: { device: "phone" } });
  });
  it("asks on a used device that never synced", () => {
    expect(decide([save("pc", { pc: 1 })], me, {}, true, false).kind).toBe(
      "conflict",
    );
  });
});

describe("fingerprint", () => {
  it("leaves out what every device changes by itself", () => {
    const config = rich_config();
    const before = fingerprint(config);
    config.active_profile_index = 1;
    config.last_seen_version = "9.9.9";
    config.profiles[0].choice_tab = "Shop";
    config.market_roster = "another";
    config.latest_market_data = { nae: [1, {}] } as any;
    const key = Object.keys(config.mats_prices.nae.values)[0];
    config.mats_prices.nae.values[key] = "123";
    for (const s of config.snapshots) (s as any).sent = !(s as any).sent;
    expect(fingerprint(config)).toBe(before);
  });
  it("counts typed prices, and every other edit", () => {
    const config = rich_config();
    const key = Object.keys(config.mats_prices.nae.values)[0];
    config.manual_prices.nae = { [key]: 1 };
    const before = fingerprint(config);
    config.mats_prices.nae.values[key] = "123";
    expect(fingerprint(config)).not.toBe(before);
    const again = fingerprint(config);
    config.profiles[0].char_name = "Someone";
    expect(fingerprint(config)).not.toBe(again);
  });
  it("is the same after a save is written and read back", () => {
    const config = import_config(export_config(rich_config()));
    expect(fingerprint(import_config(export_config(config)))).toBe(
      fingerprint(config),
    );
  });
  it.skipIf(!fs.existsSync("tests/v13 config.json"))(
    "is the same after a real save is written and read back",
    () => {
      const config = import_config(
        fs.readFileSync("tests/v13 config.json", "utf8"),
      );
      expect(fingerprint(import_config(export_config(config)))).toBe(
        fingerprint(config),
      );
    },
  );
});
