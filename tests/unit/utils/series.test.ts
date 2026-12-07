import { gzipSync } from "node:zlib";
import { DecompressionStream } from "node:stream/web";
import { afterEach, describe, expect, it, vi } from "vitest";
import { decode, load_series, MATERIAL } from "@/Utils/Series";

// records as the Worker stores them: int32 [time, tag, ...16 material fields x10], -1 missing
const rec = (time: number, tag: number, lowest: number) => {
  const r = new Array(18).fill(-1);
  r[0] = time;
  r[1] = tag;
  r[2 + MATERIAL.depth] = lowest * 10;
  return r;
};
const bytes = (recs: number[][]) => new Uint8Array(new Int32Array(recs.flat()).buffer);

// jsdom has no compression streams
const gzip = (b: Uint8Array) => new Uint8Array(gzipSync(b));
const reply = (flag: number, body: Uint8Array) => new Response(new Uint8Array([flag, ...body]));

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

describe("series", () => {
  it("sorts records, keeps the last of a time and source, NaN for missing", () => {
    const s = decode([bytes([rec(200, 0, 5), rec(100, 1, 4)]), bytes([rec(200, 0, 6), rec(100, 256 | 2, 3)])], 18);
    expect(Array.from(s.time)).toEqual([100, 100, 200]);
    expect(s.source).toEqual(["loa-buddy", "kr", "scanner"]);
    expect(s.day).toEqual([false, true, false]);
    expect(Array.from(s.fields[MATERIAL.depth])).toEqual([4, 3, 6]);
    expect(s.fields[MATERIAL.recent].every(Number.isNaN)).toBe(true);
  });

  it("loads every month from the first, packed and open", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(new Date("2026-12-15T00:00:00Z"));
    vi.stubGlobal("DecompressionStream", DecompressionStream);
    const nov = gzip(bytes([rec(Date.parse("2026-11-03T00:00:00Z") / 1000, 0, 10)]));
    const urls: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (url: string) => {
        urls.push(url.replace(/^.*?\/series/, "/series"));
        if (url.endsWith("/series")) return Response.json({ nae: { "material/x": "2026-11" } });
        if (url.includes("2026-11")) return reply(1, nov);
        return reply(0, bytes([rec(Date.parse("2026-12-02T00:00:00Z") / 1000, 1, 12)]));
      }),
    );
    const s = await load_series("nae", "material/x");
    expect(urls).toEqual(["/series", "/series/nae/2026-11/material/x", "/series/nae/2026-12/material/x"]);
    expect(Array.from(s.fields[MATERIAL.depth])).toEqual([10, 12]);
    expect(s.source).toEqual(["scanner", "loa-buddy"]);
  });
});
