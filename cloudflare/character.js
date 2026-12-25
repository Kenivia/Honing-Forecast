import { unflatten } from "devalue";
import { kr, krCharacter, krRoster } from "./kr.js";
import { ruCharacter, ruPage, ruRoster } from "./ru.js";
import { allow, CACHE_S, reply, UWUOWO_HEADERS } from "./http.js";

// Characters: the site's import (lostark.bible pages proxied, KR through the official API, RU from the official armory) and, for analytics, each
// character's recent raids and gear from lostark.bible.

const BIBLE_URL = "https://lostark.bible";
export const BIBLE_REGIONS = { nae: "NA", euc: "CE" };
const HOUR_MS = 3600 * 1000;
const WEEK_MS = 7 * 24 * HOUR_MS;
// a weekly reset, Thursday 10:00 UTC
const RESET = Date.UTC(2026, 0, 1, 10);

export async function handleCharacterProxy(region, charName, suffix, env) {
  if (!(await allow(env, "bible"))) return reply("Rate limited", 429);
  const upstream = await fetch(
    `${BIBLE_URL}/character/${region}/${charName}` +
      (suffix ? `/${suffix}` : ""),
    { headers: UWUOWO_HEADERS },
  );
  const data = await upstream.text();
  if (!upstream.ok) {
    return reply(`Upstream error: ${upstream.status}, response: ${data}`, 502);
  }
  if (data == "") return reply(`Empty response: ${upstream.status}`, 502);
  return reply(data, 200, "text/html");
}

// A KR character cut down to what an import needs (krCharacter), or with suffix "roster" its server's names; null when
// there is no such character.
export async function handleKrCharacter(name, suffix, env) {
  if (!["", "roster"].includes(suffix)) return reply("Not Found", 404);
  if (!(await allow(env, "kr"))) return reply("Rate limited", 429);
  const found = suffix
    ? krRoster(await kr(env, `/characters/${encodeURIComponent(name)}/siblings`), name)
    : krCharacter(await kr(env, `/armories/characters/${encodeURIComponent(name)}?filters=profiles+equipment`));
  return reply(JSON.stringify(found), 200, "application/json");
}

// The same for RU, from the official armory's page
export async function handleRuCharacter(name, suffix, env) {
  if (!["", "roster"].includes(suffix)) return reply("Not Found", 404);
  if (!(await allow(env, "ru"))) return reply("Rate limited", 429);
  const page = await ruPage(name);
  return reply(JSON.stringify(suffix ? ruRoster(page) : ruCharacter(page)), 200, "application/json");
}

// A character's raids and gear, for uploads through the cache. Passing failures are not cached.
export async function handleBible(region, name, env) {
  const [raids, gear] = await Promise.all([
    fetchRaids(region, name, env),
    fetchGear(region, name, env),
  ]);
  const cache = [raids, gear].every(
    (v) => typeof v !== "string" || v === "private" || v === "not found",
  );
  return reply(JSON.stringify({ raids, gear }), 200, "application/json", cache ? CACHE_S : 0);
}

// Each character's raids and gear, or why there are none, through a loopback call each, so
// Workers Cache serves a character looked up within the minute and each has its own subrequests.
export async function lookUp(ctx, region, names) {
  const raids = {};
  const gear = {};
  const bible_region = BIBLE_REGIONS[region];
  await Promise.all(
    Object.entries(names).map(async ([id, name]) => {
      if (!bible_region) return (raids[id] = gear[id] = "no region");
      if (!valid_name(name)) return (raids[id] = gear[id] = "no name");
      const res = await ctx.exports.default
        .fetch(
          `https://loopback/bible/${bible_region}/${encodeURIComponent(name)}`,
        )
        .then((res) => res.json())
        .catch((e) => ({
          raids: `error ${e.message}`,
          gear: `error ${e.message}`,
        }));
      raids[id] = res.raids;
      gear[id] = res.gear;
    }),
  );
  return { raids, gear };
}

export const valid_name = (name) => !!name && !/^Newchar\d*$/.test(name);

// The character's recent logs, reduced to what does not identify it, or why there are none.
async function fetchRaids(region, name, env) {
  try {
    if (!(await allow(env, "bible"))) return "rate limited";
    const upstream = await fetch(
      `${BIBLE_URL}/character/${region}/${encodeURIComponent(name)}/logs/__data.json`,
      { headers: UWUOWO_HEADERS },
    );
    if (!upstream.ok) return `error ${upstream.status}`;
    const page = (await upstream.json()).nodes
      .map((node) => (node?.type === "data" ? unflatten(node.data) : null))
      .find((data) => data && "logs" in data);
    if (!page) return "not found";
    if (!page.logsEnabled || !page.isPublic) return "private";
    return page.logs.map((log) => ({
      boss: log.boss,
      difficulty: log.difficulty,
      isBus: log.isBus,
      gearScore: Math.floor(log.gearScore),
      class: log.class,
      week: RESET + Math.floor((log.timestamp - RESET) / WEEK_MS) * WEEK_MS,
    }));
  } catch (e) {
    return `error ${e.message}`;
  }
}

// The character's gear levels in each loadout lostark.bible keeps (one per kind of content last
// entered: raid, chaos dungeon), times to the hour, or why there are none.
async function fetchGear(region, name, env) {
  try {
    if (!(await allow(env, "bible"))) return "rate limited";
    const upstream = await fetch(
      `${BIBLE_URL}/character/${region}/${encodeURIComponent(name)}/__data.json`,
      { headers: UWUOWO_HEADERS },
    );
    if (!upstream.ok) return `error ${upstream.status}`;
    const nodes = (await upstream.json()).nodes.map((node) =>
      node?.type === "data" ? unflatten(node.data) : null,
    );
    const header = nodes.find((data) => data?.header)?.header;
    const loadouts = nodes.find((data) => data && "loadouts" in data)?.loadouts;
    if (!header || !loadouts?.length) return "not found";
    return {
      ilvl: header.ilvl,
      refreshed: to_hour(header.lastRefreshTime),
      loadouts: loadouts.map((loadout) => ({
        kind: loadout.classification,
        updated: to_hour(loadout.lastUpdated),
        ilvl: loadout.itemLevel,
        items: loadout.items
          .filter((item) => item.data && "honing" in item.data)
          .map((item) => ({
            slot: item.slot,
            id: item.id,
            honing: item.data.honing,
            adv: item.data.advancedHoning,
          })),
      })),
    };
  } catch (e) {
    return `error ${e.message}`;
  }
}

const to_hour = (ms) => Math.floor(ms / HOUR_MS) * HOUR_MS;
