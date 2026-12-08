// Market data on the 5-minute cron, into D1 hf-market (binding MARKET): loa-buddy (NAE, EUC), the Korean
// official API and lostark.bible's population stats, as series records (series.js) appended to today rows; the rollup
// job moves finished days into series, the close job packs finished months. Jobs resume across runs; failures go to Discord.
import { kr, KR_SLUGS } from "./kr.js";
import {
  appendSeries,
  DAY,
  GEM,
  gzip,
  itemIds,
  join,
  KR,
  LOA,
  MATERIAL,
  monthOf,
  packToday,
  record,
  tidy,
  todayWrites,
  unhex,
  unpackToday,
  utcDay,
  width,
} from "./series.js";
import { UWUOWO_HEADERS } from "./http.js";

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
// KR's weekly maintenance starts Wednesday 06:00 KST: a KR 503 from 05:30 to 09:30 KST (minutes of the day) enters it
const KR_MAINT = [330, 570];
const krMaintWindow = (now) => {
  const d = new Date(now + KST_MS);
  const m = d.getUTCHours() * 60 + d.getUTCMinutes();
  return d.getUTCDay() === 3 && m >= KR_MAINT[0] && m < KR_MAINT[1];
};
const is503 = (e) => /KR API 503/.test(e ?? "");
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

// [name, "hour" | "day", units for a new slot (null: not ready, try next run), work on one unit, units per run]
// Without a units-per-run cap a job takes from the run's external fetches. A unit's work gives records {region: [{key, rec}]}
// (series.js), more units, catalog entries, statements to batch, newest prices {region: {slug: [price, at]}}.
const JOBS = [
  ["loa-latest", "hour", async () => ["nae", "euc"], loaLatest],
  ["kr-market", "hour", async () => KR_CATEGORIES.map((c) => `${c}/1`), krMarket],
  ["kr-gems", "hour", async () => GEMS, krGem],
  ["bible-stats", "day", async () => ["generic"], bibleStats],
  ["loa-history", "day", loaHistoryUnits, loaHistory],
  ["kr-history", "day", krHistoryUnits, krHistory],
  ["rollup", "day", rollupUnits, rollup, 1],
  ["close", "day", closeUnits, close, 2],
];
// series appends per rollup unit: with the run's other statements, under the free plan's 50 queries an invocation
const ROLLUP_WRITES = 20;
// a month is packed this long after it ends: loa-buddy and the KR API fill days in late
const CLOSE_AFTER = 15 * DAY_MS;

const iso = (ms) => new Date(ms).toISOString();
const addDays = (day, n) => iso(Date.parse(day) + n * DAY_MS).slice(0, 10);
const num = (v) => (typeof v === "number" && Number.isFinite(v) ? v : null);
const krKey = (id) => `material/${KR_SLUGS[id] ?? `kr-${id}`}`;
// a KR date (KST) as the time its day starts
const krDay = (date) => Date.parse(`${date.slice(0, 10)}T00:00:00+09:00`) / 1000;

async function loaLatest(env, region, slot, now) {
  const res = await fetch(`${LOA_URL}/latest`, {
    method: "POST",
    headers: { ...LOA_HEADERS, "Content-Type": "application/json" },
    body: JSON.stringify({ region_slug: region, item_slugs: LOA_ITEMS }),
  });
  if (!res.ok) throw new Error(`loa-buddy ${res.status}`);
  const rows = await res.json();
  if (!Array.isArray(rows) || rows.length < 100) throw new Error(`loa-buddy sent ${rows?.length} rows`);
  const at = (r) => (typeof r.timestamp === "number" ? r.timestamp : now / 1000);
  return { records: { [region]: rows.map((r) => record(`material/${r.item_slug}`, at(r), LOA, { [MATERIAL.depth]: num(r.price) })) } };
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
  const set = (d) => ({ [MATERIAL.min]: num(d.min_price), [MATERIAL.max]: num(d.max_price), [MATERIAL.avg]: num(d.avg_price) });
  return { records: { [region]: days.map((d) => record(`material/${item}`, Date.parse(d.day) / 1000, LOA | DAY, set(d))) } };
}

// one page of a category; the first adds the rest
async function krMarket(env, unit, slot, now) {
  const [cat, page] = unit.split("/").map(Number);
  const res = await kr(env, "/markets/items", { CategoryCode: cat, PageNo: page, Sort: "GRADE", SortCondition: "ASC" });
  if (!Array.isArray(res?.Items)) throw new Error("KR market page has no items");
  const pages = Math.ceil(res.TotalCount / res.PageSize);
  const records = [];
  const prices = {};
  const catalog = {};
  for (const it of res.Items) {
    records.push(record(krKey(it.Id), now / 1000, KR, { [MATERIAL.depth]: num(it.CurrentMinPrice), [MATERIAL.recent]: num(it.RecentPrice) }));
    if (KR_SLUGS[it.Id] && num(it.CurrentMinPrice) !== null) prices[KR_SLUGS[it.Id]] = [it.CurrentMinPrice, iso(now)];
    catalog[it.Id] = { name: it.Name, grade: it.Grade, bundle: it.BundleCount, cat };
  }
  const more = page === 1 ? Array.from({ length: Math.max(0, pages - 1) }, (_, i) => `${cat}/${i + 2}`) : [];
  return { records: { kr: records }, prices: { kr: prices }, more, catalog: { kr: catalog } };
}

// every item in the catalog, once a market pass has filled it, with the first day wanted: two before the last done
async function krHistoryUnits(env, job) {
  const [market, row] = await env.MARKET.batch([
    env.MARKET.prepare("SELECT done FROM jobs WHERE name = 'kr-market'"),
    env.MARKET.prepare("SELECT body FROM catalog WHERE source = 'kr'"),
  ]).then((r) => r.map((x) => x.results[0]));
  if (!market?.done || !row) return null;
  const since = job.done ? addDays(job.done, -2) : "";
  return Object.entries(JSON.parse(row.body)).map(([id, it]) => `${it.cat}/${id}/${since}`);
}

// up to 14 days of daily average and trades, today's (KST, partial) left out
async function krHistory(env, unit, slot, now) {
  const [, id, since = ""] = unit.split("/");
  const res = await kr(env, `/markets/items/${id}`);
  if (res === null) return {};
  if (!Array.isArray(res)) throw new Error("KR history not a list");
  const entry = res.find((e) => e.TradeRemainCount == null) ?? res[0];
  const today = iso(now + KST_MS).slice(0, 10);
  const records = (entry?.Stats ?? [])
    .filter((s) => s.Date < today && s.Date >= since)
    .map((s) => record(krKey(id), krDay(s.Date), KR | DAY, { [MATERIAL.avg]: num(s.AvgPrice), [MATERIAL.trades]: num(s.TradeCount) }));
  return { records: { kr: records } };
}

// the lowest buy-now of one gem and how many are listed
async function krGem(env, unit, slot, now) {
  const [tier, name] = unit.split("/");
  const res = await kr(env, "/auctions/items", { CategoryCode: 210000, ItemTier: +tier, ItemName: name, Sort: "BUY_PRICE", SortCondition: "ASC", PageNo: 1 });
  if (!res || !("TotalCount" in res)) throw new Error("KR auction answer has no count");
  const [, level, type] = name.match(/^(\d+)레벨 (.+)의 보석$/);
  const prices = (res.Items ?? []).filter((it) => it.Name === name && it.AuctionInfo?.BuyPrice > 0).map((it) => it.AuctionInfo.BuyPrice);
  const low = prices.length ? Math.min(...prices) : null;
  const key = `gem/lv-${level}-${GEM_TYPES[tier][type]}`;
  const set = { [GEM.rows]: low, [GEM.listings]: num(res.TotalCount) };
  // T4 also into latest prices for /latest/gems/kr (null drops one no longer listed)
  const latest = tier === "4" ? { kr: { [key]: low === null ? null : [low, iso(now)] } } : {};
  return { records: { kr: [record(key, now / 1000, KR, set)] }, prices: latest };
}

// the today rows of days over, each moved into series a few items at a time
async function rollupUnits(env, job, now) {
  const { results } = await env.MARKET.prepare("SELECT job, region, day FROM today WHERE day < ?").bind(utcDay(now)).all();
  return results.map((r) => `${r.job}|${r.region}|${r.day}`);
}

// One today row: its first items' records appended to their months, the rest written back (the same unit again) or the
// row deleted, in the run's one batch.
async function rollup(env, unit, slot, now) {
  const db = env.MARKET;
  const [job, region, day] = unit.split("|");
  const key = [job, region, day];
  const row = await db.prepare("SELECT hex(body) AS h FROM today WHERE job = ? AND region = ? AND day = ?").bind(...key).first();
  if (!row) return {};
  const writes = [];
  const left = [];
  for (const [id, recs] of Object.entries(unpackToday(unhex(row.h)))) {
    const months = Object.groupBy(recs, (r) => monthOf(r[0]));
    if (writes.length + Object.keys(months).length > ROLLUP_WRITES) {
      left.push(...recs.map((r) => [+id, r]));
      continue;
    }
    for (const [month, rs] of Object.entries(months)) writes.push(appendSeries(db, region, +id, month, join(rs), now));
  }
  writes.push(
    left.length
      ? db.prepare("UPDATE today SET body = ? WHERE job = ? AND region = ? AND day = ?").bind(packToday(left), ...key)
      : db.prepare("DELETE FROM today WHERE job = ? AND region = ? AND day = ?").bind(...key),
  );
  return { writes, more: left.length ? [unit] : [] };
}

async function closeUnits(env, job, now) {
  const { results } = await env.MARKET.prepare(
    "SELECT s.region, s.item, s.month, i.key FROM series s JOIN items i ON i.id = s.item WHERE s.packed = 0 AND s.month < ?",
  )
    .bind(monthOf((now - CLOSE_AFTER) / 1000))
    .all();
  return results.map((r) => `${r.region}|${r.item}|${r.month}|${r.key}`);
}

// a month over: sorted, deduped and gzipped once
async function close(env, unit, slot, now) {
  const db = env.MARKET;
  const [region, item, month, key] = unit.split("|");
  const row = await db.prepare("SELECT hex(body) AS h FROM series WHERE region = ? AND item = ? AND month = ? AND packed = 0").bind(region, +item, month).first();
  if (!row) return {};
  const body = await gzip(tidy(unhex(row.h), width(key)));
  return {
    writes: [
      db.prepare("UPDATE series SET packed = 1, updated = ?, body = ? WHERE region = ? AND item = ? AND month = ? AND packed = 0").bind(now, body, region, +item, month),
    ],
  };
}

async function bibleStats(env) {
  const res = await fetch(BIBLE_STATS, { headers: UWUOWO_HEADERS });
  if (!res.ok) throw new Error(`lostark.bible ${res.status}`);
  const { day, values } = parseBible(await res.text());
  return {
    writes: [env.MARKET.prepare("INSERT INTO stats (day, body) VALUES (?, ?) ON CONFLICT (day) DO UPDATE SET body = excluded.body").bind(day, JSON.stringify(values))],
  };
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
  // KR maintenance: one alert on entry, one when the API answers again; its 503s alert nothing in between
  const maint = await getMeta(db, "kr-maintenance");
  const maintSince = maint.since;
  let budget = FETCHES;
  // per job {region: [{key, rec}]}
  const records = {};
  const prices = {};
  const catalogs = {};
  const unitWrites = [];
  const jobs = [];
  for (const [name, every, units, work, cap] of JOBS) {
    const slot = every === "hour" ? iso(now).slice(0, 13) : iso(now).slice(0, 10);
    const job = state[name] ?? { name };
    if (job.done === slot) continue;
    let todo = JSON.parse(job.units ?? "[]");
    let error = null;
    const isKr = name.startsWith("kr-");
    if (job.slot !== slot) {
      const fresh = await units(env, job, now);
      if (!fresh) continue;
      // a gap in the data: posted at once
      if (job.slot && todo.length && !(isKr && (maint.since || maintSince) && is503(job.error))) alerts.push(`${name}: ${job.slot} ended with ${todo.length} units undone (${job.error ?? "no error"})`);
      todo = fresh;
      job.slot = slot;
    }
    const take = todo.splice(0, cap ?? budget);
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
        for (const [region, recs] of Object.entries(r.value.records ?? {})) ((records[name] ??= {})[region] ??= []).push(...recs);
        for (const [region, p] of Object.entries(r.value.prices ?? {})) Object.assign((prices[region] ??= {}), p);
        unitWrites.push(...(r.value.writes ?? []));
        todo.push(...(r.value.more ?? []));
        for (const [source, entries] of Object.entries(r.value.catalog ?? {})) Object.assign((catalogs[source] ??= {}), entries);
      });
    }
    if (!cap) budget -= used;
    todo.unshift(...failed);
    if (todo.length === 0) job.done = job.slot;
    if (isKr && is503(error) && !maint.since && krMaintWindow(now)) {
      maint.since = now;
      alerts.push(`KR API in maintenance (503) since ${iso(now).slice(11, 16)} UTC: KR collection paused until it answers`);
    }
    if (error && isKr && maint.since && is503(error)) {
      job.error = error.slice(0, 500);
      job.failing_since = null;
    } else if (error) {
      job.failing_since ??= now;
      job.error = error.slice(0, 500);
    } else if (take.length) {
      if (isKr && maint.since) {
        const min = Math.round((now - maint.since) / 60_000);
        alerts.push(`KR API back after maintenance (${Math.floor(min / 60)}h ${min % 60}m)`);
        maint.since = null;
      }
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

  const keys = Object.values(records).flatMap((by) => Object.values(by).flatMap((recs) => recs.map((r) => r.key)));
  const ids = keys.length ? await itemIds(db, keys) : {};
  const writes = [...Object.entries(records).flatMap(([job, by]) => todayWrites(db, job, by, ids, now)), ...unitWrites];
  for (const [region, p] of Object.entries(prices)) {
    writes.push(
      db
        .prepare(
          `INSERT INTO latest (region, kind, at, body) VALUES (?, 'prices', ?, ?)
           ON CONFLICT (region, kind) DO UPDATE SET at = excluded.at, body = json_patch(latest.body, excluded.body)`,
        )
        .bind(region, iso(now), JSON.stringify(p)),
    );
  }
  for (const [source, entries] of Object.entries(catalogs)) {
    writes.push(
      db
        .prepare("INSERT INTO catalog (source, body) VALUES (?, ?) ON CONFLICT (source) DO UPDATE SET body = json_patch(catalog.body, excluded.body)")
        .bind(source, JSON.stringify(entries)),
    );
  }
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
  if (maint.since !== maintSince) writes.push(putMeta(db, "kr-maintenance", { since: maint.since ?? null }));
  writes.push(putMeta(db, "run", { ...run, started: now, finished: Date.now(), unfinished: 0 }));
  await db.batch(writes);
  await alert(env, alerts);
  return { jobs: jobs.map((j) => [j.name, JSON.parse(j.units).length, j.error]), records: keys.length, fetches: FETCHES - budget };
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
