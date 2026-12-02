// Market data on the 5-minute cron, into D1 hf-market (binding MARKET): loa-buddy (NAE, EUC), the Korean
// official API and lostark.bible's population stats. Jobs resume across runs; failures go to Discord.
import { UWUOWO_HEADERS } from "./worker.js";

const KR_URL = "https://developer-lostark.game.onstove.com";
const LOA_URL = "https://marketdata-api.yrzhao1068589.workers.dev/v1/prices";
const BIBLE_STATS = "https://lostark.bible/stats/generic";
const LOA_HEADERS = {
  Accept: "*/*",
  "Accept-Language": "en-US,en;q=0.9",
  Referer: "https://loa-buddy.pages.dev/",
  Origin: "https://loa-buddy.pages.dev",
};
// external fetches per run, of the free plan's 50; Discord posts take from the rest
const FETCHES = 40;
// the free plan's simultaneous connections
const PARALLEL = 6;
// a job failing this long is posted, then again every REMIND while it lasts
const ALERT_AFTER = 15 * 60_000;
const REMIND = 6 * 3600_000;
const DAY_MS = 24 * 3600_000;
const KST_MS = 9 * 3600_000;
// every market category but avatars
const KR_CATEGORIES = [40000, 50000, 60000, 70000, 90000, 100000, 110000, 140000, 160000, 170000, 220000];
const GEM_TYPES = {
  4: { 겁화: "doomfire", 작열: "blazing" },
  3: { 멸화: "annihilation", 홍염: "crimson-flame" },
};
const GEMS = Object.entries(GEM_TYPES).flatMap(([tier, types]) =>
  Object.keys(types).flatMap((type) =>
    Array.from({ length: 10 }, (_, i) => `${tier}/${i + 1}레벨 ${type}의 보석`),
  ),
);
const LOA_ITEMS = `adrenaline,all-out-attack,ambush-master,awakening,barricade,broken-bone,contender,crisis-evasion,crushing-fist,cursed-doll,disrespect,divine-protection,drops-of-ether,emergency-rescue,enhanced-shield,ether-predator,expert,explosive-expert,fortitude,grudge,heavy-armor,hit-master,keen-blunt-weapon,lightning-fury,magick-stream,mass-increase,master-brawler,master-of-escape,masters-tenacity,max-mp-increase,mp-efficiency-increase,necromancy,precise-dagger,preemptive-strike,propulsion,raid-captain,shield-piercing,sight-focus,spirit-absorption,stabilized-status,strong-will,super-charge,vital-point-hit,guardian-stone-fragment,destruction-stone-fragment,destruction-stone,guardian-stone,crystallized-guardian-stone,crystallized-destruction-stone,protection-stone,obliteration-stone,refined-protection-stone,refined-obliteration-stone,destiny-guardian-stone,destiny-destruction-stone,harmony-shard-pouch-s,harmony-shard-pouch-m,harmony-shard-pouch-l,honor-shard-pouch-s,honor-shard-pouch-m,honor-shard-pouch-l,destiny-shard-pouch-s,destiny-shard-pouch-m,destiny-shard-pouch-l,harmony-leapstone,life-leapstone,honor-leapstone,great-honor-leapstone,marvelous-honor-leapstone,radiant-honor-leapstone,destiny-leapstone,oreha-fusion-material,superior-oreha-fusion-material,prime-oreha-fusion-material,abidos-fusion-material,solar-grace,solar-blessing,solar-protection,glaciers-breath,lavas-breath,artisans-metallurgy-level-1,artisans-tailoring-level-1,artisans-metallurgy-level-2,artisans-tailoring-level-2,metallurgy-decay-16-19,tailoring-decay-16-19,metallurgy-hellfire-11-14,tailoring-hellfire-11-14,metallurgy-hellfire-15-18,tailoring-hellfire-15-18,metallurgy-hellfire-19-20,tailoring-hellfire-19-20,sidereal-energy,hp-potion,major-hp-potion,elemental-hp-potion,splendid-elemental-hp-potion,corrosive-bomb,splendid-corrosive-bomb,dark-grenade,splendid-dark-grenade,destruction-bomb,splendid-destruction-bomb,electric-grenade,splendid-electric-grenade,flame-grenade,splendid-flame-grenade,flash-grenade,splendid-flash-grenade,frost-grenade,splendid-frost-grenade,sacred-bomb,splendid-sacred-bomb,sleep-bomb,splendid-sleep-bomb,clay-grenade,splendid-clay-grenade,thunder-potion,splendid-thunder-potion,whirlwind-grenade,splendid-whirlwind-grenade,camouflage-robe,splendid-camouflage-robe,campfire,splendid-campfire,flare,splendid-flare,panacea,splendid-panacea,sacred-charm,splendid-sacred-charm,stealth-robe,splendid-stealth-robe,luteras-horn,repair-shop-portal-scroll,taunting-scarecrow,splendid-taunting-scarecrow,pheromone-essence,time-stop-potion,marching-flag,splendid-marching-flag,protective-potion,splendid-protective-potion,sprinters-robe,splendid-sprinters-robe,stimulant,atropine-potion,artisans-garlic-steak,artisans-omelet,artisans-spicy-stew,artisans-steak,artisans-stew,expert-butter-steak,masters-chewy-grilled,masters-herb-steak,masters-moist-omelet,specialist-beef,specialist-traditional-omelet,virtuoso-special-stew,virtuoso-striploin,wild-flower,shy-wild-flower,bright-wild-flower,abidos-wild-flower,timber,tender-timber,sturdy-timber,abidos-timber,iron-ore,heavy-iron-ore,strong-iron-ore,abidos-iron-ore,treated-meat,thick-raw-meat,oreha-thick-meat,abidos-thick-raw-meat,exotic-leather,crystallized-hunting-bauble,fish,redflesh-fish,oreha-solar-carp,abidos-solar-carp,crystallized-fishing-bauble,ancient-relic,rare-relic,oreha-relic,abidos-relic,crystallized-excavating-bauble,exotic-relic,apprentice-craft-kit,adept-craft-kit,expert-craft-kit,master-craft-kit,tool-crafting-part,superior-abidos-fusion-material,destiny-crystallized-destruction-stone,destiny-crystallized-guardian-stone,great-destiny-leapstone,artisans-metallurgy-level-3,artisans-tailoring-level-3,artisans-metallurgy-level-4,artisans-tailoring-level-4,metallurgy-tremor-12-15,tailoring-tremor-12-15,metallurgy-tremor-16-19,tailoring-tremor-16-19`.split(
  ",",
);

// [name, "hour" | "day", units for a new slot (null: not ready, try next run), work on one unit]
// A unit's work gives cells [table, source, region, grp, period, key, index, value], more units, catalog entries.
const JOBS = [
  ["loa-latest", "hour", async () => ["nae", "euc"], loaLatest],
  ["kr-market", "hour", async () => KR_CATEGORIES.map((c) => `${c}/1`), krMarket],
  ["kr-gems", "hour", async () => GEMS, krGem],
  ["bible-stats", "day", async () => ["generic"], bibleStats],
  ["loa-history", "day", loaHistoryUnits, loaHistory],
  ["kr-history", "day", krHistoryUnits, krHistory],
];

const iso = (ms) => new Date(ms).toISOString();
const addDays = (day, n) => iso(Date.parse(day) + n * DAY_MS).slice(0, 10);
const hourCell = (slot, source, region, grp, key, value) => ["hourly", source, region, grp, slot.slice(0, 10), key, +slot.slice(11, 13), value];
const dayCell = (day, source, region, grp, key, value) => ["daily", source, region, grp, day.slice(0, 7), key, +day.slice(8, 10) - 1, value];
const num = (v) => (typeof v === "number" && Number.isFinite(v) ? v : null);

async function loaLatest(env, region, slot) {
  const res = await fetch(`${LOA_URL}/latest`, {
    method: "POST",
    headers: { ...LOA_HEADERS, "Content-Type": "application/json" },
    body: JSON.stringify({ region_slug: region, item_slugs: LOA_ITEMS }),
  });
  if (!res.ok) throw new Error(`loa-buddy ${res.status}`);
  const rows = await res.json();
  if (!Array.isArray(rows) || rows.length < 100) throw new Error(`loa-buddy sent ${rows?.length} rows`);
  return { cells: rows.map((r) => hourCell(slot, "loa", region, "all", r.item_slug, num(r.price))) };
}

// the days since the last run's, overlapping by two: loa-buddy fills a day in late
async function loaHistoryUnits(env, job, now) {
  const end = addDays(iso(now).slice(0, 10), -1);
  const start = addDays(job.done ? addDays(job.done, -1) : end, -2);
  return ["nae", "euc"].flatMap((r) => LOA_ITEMS.map((s) => `${r}/${s}/${start}/${end}`));
}

async function loaHistory(env, unit) {
  const [region, item, start, end] = unit.split("/");
  const res = await fetch(`${LOA_URL}/historical/${region}/${item}?start_date=${start}&end_date=${end}`, { headers: LOA_HEADERS });
  if (!res.ok) throw new Error(`loa-buddy ${res.status}`);
  const days = await res.json();
  if (!Array.isArray(days)) throw new Error("loa-buddy history not a list");
  return {
    cells: days.flatMap((d) =>
      ["min", "max", "avg"].map((m) => dayCell(d.day, "loa", region, "all", `${item}/${m}`, num(d[`${m}_price`]))),
    ),
  };
}

async function kr(env, path, body) {
  const res = await fetch(KR_URL + path, {
    method: body ? "POST" : "GET",
    headers: { accept: "application/json", authorization: `bearer ${env.LOSTARK_KR_KEY}`, "content-type": "application/json" },
    body: body && JSON.stringify(body),
  });
  if (!res.ok) throw new Error(`KR API ${res.status}`);
  return res.json();
}

// one page of a category; the first adds the rest
async function krMarket(env, unit, slot) {
  const [cat, page] = unit.split("/").map(Number);
  const res = await kr(env, "/markets/items", { CategoryCode: cat, PageNo: page, Sort: "GRADE", SortCondition: "ASC" });
  if (!Array.isArray(res?.Items)) throw new Error("KR market page has no items");
  const pages = Math.ceil(res.TotalCount / res.PageSize);
  const cells = [];
  const catalog = {};
  for (const it of res.Items) {
    cells.push(hourCell(slot, "kr", "kr", String(cat), `${it.Id}/min`, num(it.CurrentMinPrice)));
    cells.push(hourCell(slot, "kr", "kr", String(cat), `${it.Id}/recent`, num(it.RecentPrice)));
    catalog[it.Id] = { name: it.Name, grade: it.Grade, bundle: it.BundleCount, cat };
  }
  const more = page === 1 ? Array.from({ length: Math.max(0, pages - 1) }, (_, i) => `${cat}/${i + 2}`) : [];
  return { cells, more, catalog: { kr: catalog } };
}

// every item in the catalog, once a market pass has filled it
async function krHistoryUnits(env) {
  const [market, row] = await env.MARKET.batch([
    env.MARKET.prepare("SELECT done FROM jobs WHERE name = 'kr-market'"),
    env.MARKET.prepare("SELECT body FROM catalog WHERE source = 'kr'"),
  ]).then((r) => r.map((x) => x.results[0]));
  if (!market?.done || !row) return null;
  return Object.entries(JSON.parse(row.body)).map(([id, it]) => `${it.cat}/${id}`);
}

// 14 days of daily average and trades, today's (KST, partial) left out
async function krHistory(env, unit, slot, now) {
  const [cat, id] = unit.split("/");
  const res = await kr(env, `/markets/items/${id}`);
  if (res === null) return {};
  if (!Array.isArray(res)) throw new Error("KR history not a list");
  const entry = res.find((e) => e.TradeRemainCount == null) ?? res[0];
  const today = iso(now + KST_MS).slice(0, 10);
  const cells = [];
  for (const s of entry?.Stats ?? []) {
    if (s.Date >= today) continue;
    cells.push(dayCell(s.Date, "kr", "kr", cat, `${id}/avg`, num(s.AvgPrice)));
    cells.push(dayCell(s.Date, "kr", "kr", cat, `${id}/count`, num(s.TradeCount)));
  }
  return { cells };
}

// the lowest buy-now of one gem and how many are listed
async function krGem(env, unit, slot) {
  const [tier, name] = unit.split("/");
  const res = await kr(env, "/auctions/items", { CategoryCode: 210000, ItemTier: +tier, ItemName: name, Sort: "BUY_PRICE", SortCondition: "ASC", PageNo: 1 });
  if (!res || !("TotalCount" in res)) throw new Error("KR auction answer has no count");
  const [, level, type] = name.match(/^(\d+)레벨 (.+)의 보석$/);
  const key = `gem/lv-${level}-${GEM_TYPES[tier][type]}`;
  const prices = (res.Items ?? []).filter((it) => it.Name === name && it.AuctionInfo?.BuyPrice > 0).map((it) => it.AuctionInfo.BuyPrice);
  return {
    cells: [
      hourCell(slot, "kr", "kr", "gems", `${key}/lowest`, prices.length ? Math.min(...prices) : null),
      hourCell(slot, "kr", "kr", "gems", `${key}/listings`, num(res.TotalCount)),
    ],
  };
}

async function bibleStats(env) {
  const res = await fetch(BIBLE_STATS, { headers: UWUOWO_HEADERS });
  if (!res.ok) throw new Error(`lostark.bible ${res.status}`);
  const { day, values } = parseBible(await res.text());
  return { cells: Object.entries(values).map(([k, v]) => dayCell(day, "bible", "na+ce", "stats", k, v)) };
}

// lostark.bible /stats/generic (NA + CE): characters and rosters per 10-ilvl bracket ("characters/1700"), each class at or
// above each step ("class/bard/1700"), on the day it was made
export function parseBible(s) {
  const at = s.match(/generic:\{lastUpdate:new Date\((\d+)\)/);
  const values = {};
  for (const [unit, key] of [["characters", "ilvlCounts"], ["rosters", "rosterIlvlCounts"]]) {
    const m = s.match(new RegExp(key + ":(\\[\\[.*?\\]\\])"));
    if (m) for (const [b, n] of JSON.parse(m[1])) values[`${unit}/${b}`] = n;
  }
  for (const [b, per] of Object.entries(jsObject(s, "classCounts") ?? {})) {
    for (const [c, n] of Object.entries(per)) values[`class/${c}/${b}`] = n;
  }
  if (!at || Object.keys(values).length < 50) throw new Error("lostark.bible stats page did not parse");
  return { day: iso(+at[1]).slice(0, 10), values };
}

// a JS object literal in SvelteKit's page data
function jsObject(s, key) {
  const c = s.indexOf(key + ":");
  if (c < 0) return null;
  const i = s.indexOf("{", c);
  let d = 0;
  let k = i;
  for (; k < s.length; k++) {
    if (s[k] === "{") d++;
    else if (s[k] === "}" && --d === 0) break;
  }
  return JSON.parse(s.slice(i, k + 1).replace(/([{,])([A-Za-z_]\w*):/g, '$1"$2":'));
}

const getMeta = async (db, key) => JSON.parse((await db.prepare("SELECT body FROM meta WHERE key = ?").bind(key).first())?.body ?? "{}");
const putMeta = (db, key, body) =>
  db.prepare("INSERT INTO meta (key, body) VALUES (?, ?) ON CONFLICT (key) DO UPDATE SET body = excluded.body").bind(key, JSON.stringify(body));

export async function collect(env, now) {
  const db = env.MARKET;
  const run = await getMeta(db, "run");
  // a run that never wrote its finish (CPU limit, crash) leaves started past finished
  const unfinished = run.started > (run.finished ?? 0) ? (run.unfinished ?? 0) + 1 : 0;
  const alerts = [];
  if (unfinished >= 3 && !(now - (run.alerted ?? 0) < REMIND)) {
    alerts.push(`the last ${unfinished} runs never finished (CPU limit or crash?)`);
    run.alerted = now;
  }
  await putMeta(db, "run", { ...run, started: now, unfinished }).run();

  const state = Object.fromEntries((await db.prepare("SELECT * FROM jobs").all()).results.map((r) => [r.name, r]));
  let budget = FETCHES;
  const cells = [];
  const catalogs = {};
  const jobs = [];
  for (const [name, every, units, work] of JOBS) {
    const slot = every === "hour" ? iso(now).slice(0, 13) : iso(now).slice(0, 10);
    const job = state[name] ?? { name };
    if (job.done === slot) continue;
    let todo = JSON.parse(job.units ?? "[]");
    let error = null;
    if (job.slot !== slot) {
      const fresh = await units(env, job, now);
      if (!fresh) continue;
      // a gap in the data: posted at once
      if (job.slot && todo.length) alerts.push(`${name}: ${job.slot} ended with ${todo.length} units undone (${job.error ?? "no error"})`);
      todo = fresh;
      job.slot = slot;
    }
    const take = todo.splice(0, budget);
    const failed = [];
    let used = 0;
    for (let i = 0; i < take.length; i += PARALLEL) {
      const chunk = take.slice(i, i + PARALLEL);
      // a source down or rate limiting fails a whole chunk: the rest wait for the next run
      if (i > 0 && failed.length === i) {
        failed.push(...take.slice(i));
        break;
      }
      used += chunk.length;
      const results = await Promise.allSettled(chunk.map((u) => work(env, u, job.slot, now)));
      results.forEach((r, k) => {
        if (r.status === "rejected") {
          failed.push(chunk[k]);
          error = `${chunk[k]}: ${r.reason?.message ?? r.reason}`;
          return;
        }
        cells.push(...(r.value.cells ?? []));
        todo.push(...(r.value.more ?? []));
        for (const [source, entries] of Object.entries(r.value.catalog ?? {})) Object.assign((catalogs[source] ??= {}), entries);
      });
    }
    budget -= used;
    todo.unshift(...failed);
    if (todo.length === 0) job.done = job.slot;
    if (error) {
      job.failing_since ??= now;
      job.error = error.slice(0, 500);
    } else if (take.length) {
      if (job.alerted) alerts.push(`${name} works again`);
      job.failing_since = job.alerted = job.error = null;
    }
    if (job.failing_since && now - job.failing_since >= ALERT_AFTER && !(now - (job.alerted ?? 0) < REMIND)) {
      alerts.push(`${name} failing since ${iso(job.failing_since).slice(0, 16)} UTC: ${job.error}`);
      job.alerted = now;
    }
    job.units = JSON.stringify(todo);
    jobs.push(job);
  }

  const writes = [...(await cellWrites(db, cells)), ...(await catalogWrites(db, catalogs))];
  for (const j of jobs) {
    writes.push(
      db
        .prepare(
          `INSERT INTO jobs (name, slot, units, done, failing_since, alerted, error) VALUES (?, ?, ?, ?, ?, ?, ?)
           ON CONFLICT (name) DO UPDATE SET slot = excluded.slot, units = excluded.units, done = excluded.done,
           failing_since = excluded.failing_since, alerted = excluded.alerted, error = excluded.error`,
        )
        .bind(j.name, j.slot ?? null, j.units, j.done ?? null, j.failing_since ?? null, j.alerted ?? null, j.error ?? null),
    );
  }
  writes.push(putMeta(db, "run", { ...run, started: now, finished: Date.now(), unfinished: 0 }));
  await db.batch(writes);
  await alert(env, alerts);
  return { jobs: jobs.map((j) => [j.name, JSON.parse(j.units).length, j.error]), cells: cells.length, fetches: FETCHES - budget };
}

// cells merged into their rows, one read and one write per row touched
async function cellWrites(db, cells) {
  const rows = new Map();
  for (const [table, source, region, grp, period, key, index, value] of cells) {
    if (value === null) continue;
    const id = [table, source, region, grp, period].join("|");
    if (!rows.has(id)) rows.set(id, { table, keys: [source, region, grp, period], set: {} });
    ((rows.get(id).set[key] ??= {})[index] = value);
  }
  return mergeRows(db, [...rows.values()], true);
}

// rows {table, keys: [source, region, grp, period], set: {key: {index: value}}} merged into D1; without overwrite only gaps are filled
export async function mergeRows(db, rows, overwrite) {
  if (!rows.length) return [];
  const col = (table) => (table === "hourly" ? "day" : "month");
  const old = await db.batch(
    rows.map((r) => db.prepare(`SELECT body FROM ${r.table} WHERE source = ? AND region = ? AND grp = ? AND ${col(r.table)} = ?`).bind(...r.keys)),
  );
  return rows.map((r, i) => {
    const body = JSON.parse(old[i].results[0]?.body ?? "{}");
    const len = r.table === "hourly" ? 24 : 31;
    for (const [key, values] of Object.entries(r.set)) {
      const arr = (body[key] ??= Array(len).fill(null));
      for (const [index, v] of Object.entries(values)) if (overwrite || arr[index] === null) arr[index] = v;
    }
    return db
      .prepare(
        `INSERT INTO ${r.table} (source, region, grp, ${col(r.table)}, body) VALUES (?, ?, ?, ?, ?)
         ON CONFLICT (source, region, grp, ${col(r.table)}) DO UPDATE SET body = excluded.body`,
      )
      .bind(...r.keys, JSON.stringify(body));
  });
}

async function catalogWrites(db, catalogs) {
  const writes = [];
  for (const [source, entries] of Object.entries(catalogs)) {
    const old = await db.prepare("SELECT body FROM catalog WHERE source = ?").bind(source).first();
    const body = { ...JSON.parse(old?.body ?? "{}"), ...entries };
    writes.push(
      db.prepare("INSERT INTO catalog (source, body) VALUES (?, ?) ON CONFLICT (source) DO UPDATE SET body = excluded.body").bind(source, JSON.stringify(body)),
    );
  }
  return writes;
}

// one Discord message through the relay's bot (cloudflare/relay); without its token, the log only
export async function alert(env, lines) {
  if (!lines.length) return;
  const content = ["**Market collector**", ...lines.map((l) => `- ${l}`)].join("\n").slice(0, 1900);
  console.log(content);
  if (!env.DISCORD_BOT_TOKEN) return;
  const api = env.DISCORD_API ?? "https://discord.com/api/v10";
  const res = await fetch(`${api}/channels/${env.DISCORD_CHANNEL_ID}/messages`, {
    method: "POST",
    headers: { "content-type": "application/json", authorization: `Bot ${env.DISCORD_BOT_TOKEN}` },
    body: JSON.stringify({ content, allowed_mentions: { parse: [] } }),
  }).catch((e) => ({ ok: false, status: e.message }));
  if (!res.ok) console.log("discord post failed", res.status);
}
