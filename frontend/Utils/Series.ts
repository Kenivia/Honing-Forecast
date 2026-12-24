import { WORKER_URL } from "./Constants";

// The Worker's market price series (format: cloudflare/series.js): every month of one item in one region, fetched once
// and kept for the session, so a chart can show all of it and zoom without fetching again.

export const SOURCES = ["scanner", "loa-buddy", "kr", "lostark.pro", "loachart"] as const;
// field indices per kind, as series.js
export const MATERIAL = {
  depth: 0,
  available: 10,
  recent: 11,
  avg: 12,
  min: 13,
  max: 14,
  trades: 15,
};
export const GEM = { rows: 0, listings: 30 };
export const EXCHANGE = { purchase: 0, royal: 10, recent: 20 };
const FIELDS: Record<string, number> = { material: 16, gem: 31, exchange: 36 };
const DAY = 256;

export type Series = {
  // seconds; a whole day's record is at the day's start in its source's timezone (KR: KST)
  time: Float64Array;
  source: (typeof SOURCES)[number][];
  day: boolean[];
  // one column per field, as the price shows (gold), NaN where the source had none
  fields: Float64Array[];
};

// {region: {key: first month}}
let index: Promise<Record<string, Record<string, string>>> | null = null;
const loaded = new Map<string, Promise<Series>>();

export function series_index() {
  index ??= fetch(`${WORKER_URL}/series`).then((r) => {
    if (!r.ok) throw new Error(`series index ${r.status}`);
    return r.json();
  });
  return index;
}

// key as the Worker names items: "material/<loa-buddy slug>", "gem/lv-<level>-<type>", "exchange/crystal"
export function load_series(region: string, key: string) {
  const id = `${region}|${key}`;
  if (!loaded.has(id)) {
    const p = fetch_series(region, key);
    p.catch(() => loaded.delete(id));
    loaded.set(id, p);
  }
  return loaded.get(id)!;
}

const this_month = () => new Date().toISOString().slice(0, 7);

function months_from(first: string) {
  const out = [];
  let [y, m] = first.split("-").map(Number);
  for (
    let s = first;
    s <= this_month();
    s = `${y}-${String(m).padStart(2, "0")}`
  ) {
    out.push(s);
    if (++m > 12) [y, m] = [y + 1, 1];
  }
  return out;
}

async function gunzip(bytes: Uint8Array<ArrayBuffer>) {
  const s = new Response(bytes).body!.pipeThrough(
    new DecompressionStream("gzip"),
  );
  return new Uint8Array(await new Response(s).arrayBuffer());
}

// each reply: a byte 1 then gzip of a packed month, else a byte 0 then raw records
async function fetch_month(region: string, month: string, key: string) {
  const r = await fetch(`${WORKER_URL}/series/${region}/${month}/${key}`);
  if (!r.ok) throw new Error(`series ${month} ${r.status}`);
  const b = new Uint8Array(await r.arrayBuffer());
  return b[0] ? gunzip(b.subarray(1)) : b.slice(1);
}

async function fetch_series(region: string, key: string) {
  const first = (await series_index())[region]?.[key] ?? this_month();
  const parts = await Promise.all(
    months_from(first).map((m) => fetch_month(region, m, key)),
  );
  return decode(parts, 2 + FIELDS[key.slice(0, key.indexOf("/"))]);
}

// records sorted by time, a later one of the same time and source replacing an earlier one (today's are not yet deduped)
export function decode(parts: Uint8Array[], width: number): Series {
  const last = new Map<string, Int32Array>();
  for (const p of parts) {
    const v = new Int32Array(p.buffer, p.byteOffset, p.byteLength >> 2);
    for (let o = 0; o < v.length; o += width)
      last.set(`${v[o]}|${v[o + 1]}`, v.subarray(o, o + width));
  }
  const recs = [...last.values()].sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const fields = Array.from(
    { length: width - 2 },
    () => new Float64Array(recs.length),
  );
  recs.forEach((r, i) => {
    for (let f = 0; f < width - 2; f++)
      fields[f][i] = r[2 + f] === -1 ? NaN : r[2 + f] / 10;
  });
  return {
    time: Float64Array.from(recs, (r) => r[0]),
    source: recs.map((r) => SOURCES[r[1] & 255]),
    day: recs.map((r) => (r[1] & DAY) !== 0),
    fields,
  };
}
