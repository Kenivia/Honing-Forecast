import { WorkerEntrypoint } from "cloudflare:workers";
import { alert, collect } from "./collect.js";
import { followUp, handleMove, handleSnapshots } from "./analytics.js";
import { handleBible, handleCharacterProxy, handleKrCharacter, handleRuCharacter } from "./character.js";
import { corsResponse, reply } from "./http.js";
import { handleGems, handleMari, handlePrices, handleScan, handleSeries, handleSeriesIndex, handleShop } from "./market.js";
import { handleUser } from "./users.js";

// The site's API (api.honing-forecast.com): routes and per-IP limits here, the handlers in character.js, market.js,
// analytics.js and users.js (cloud saves); the 5-minute cron runs the market collector (collect.js) and the follow-ups.

// per-IP limits: [method (null: any), path pattern, binding]; the numbers are the [[ratelimits]] in wrangler.toml
const ROUTE_LIMITS = [
  ["GET", /^\/(character|bible)\//, "LIMIT_BIBLE"],
  ["GET", /^\/(prices|shop|latest)\/|^\/mari$/, "LIMIT_MARKET"],
  ["GET", /^\/series(\/|$)/, "LIMIT_SERIES"],
  ["POST", /^\/snapshots$/, "LIMIT_SNAPSHOTS"],
  ["POST", /^\/moves$/, "LIMIT_MOVES"],
  [null, /^\/user\//, "LIMIT_USER"],
];

// Our own market passes, over a service binding: nothing on the internet reaches this
export class Scans extends WorkerEntrypoint {
  store(scan) {
    return handleScan(scan, this.env);
  }
}

export default {
  async fetch(request, env, ctx) {
    try {
      const url = new URL(request.url);

      if (request.method === "OPTIONS") {
        return corsResponse(null, 204);
      }

      // the loopback calls (uploads, follow-ups) carry no client IP and are not limited
      const ip = request.headers.get("CF-Connecting-IP");
      const limit = ROUTE_LIMITS.find(
        ([method, path]) =>
          (method === null || request.method === method) && path.test(url.pathname),
      );
      if (ip && limit && !(await env[limit[2]].limit({ key: ip })).success) {
        return reply("Too many requests", 429);
      }

      if (url.pathname.startsWith("/user/")) {
        const user = await handleUser(request, env, url.pathname);
        if (user) return user;
      }

      if (request.method === "GET") {
        const character = url.pathname.match(
          /^\/character\/([^/]+)\/([^/]+)(?:\/([^/]*))?$/,
        );
        if (character) {
          const [, region, char_name, suffix = ""] = character;
          if (region === "KR") {
            return await handleKrCharacter(decodeURIComponent(char_name), suffix, env);
          }
          if (region === "RU") {
            return await handleRuCharacter(decodeURIComponent(char_name), suffix, env);
          }
          return await handleCharacterProxy(region, char_name, suffix, env);
        }
        const prices = url.pathname.match(/^\/prices\/([a-z]+)$/);
        if (prices) {
          return await handlePrices(
            prices[1],
            url.searchParams.get("items") ?? "",
            env,
          );
        }
        const gems = url.pathname.match(/^\/latest\/gems\/([a-z]+)$/);
        if (gems) return await handleGems(gems[1], env);
        if (url.pathname === "/series") return await handleSeriesIndex(env);
        const series = url.pathname.match(/^\/series\/([a-z]+)\/(\d{4}-\d{2})\/(.+)$/);
        if (series) {
          const [, region, month, key] = series;
          return await handleSeries(region, month, decodeURIComponent(key), env);
        }
        if (url.pathname === "/mari") return await handleMari(env);
        const shop = url.pathname.match(/^\/shop\/([a-z]+)$/);
        if (shop) return await handleShop(shop[1], env);
        const bible = url.pathname.match(/^\/bible\/([^/]+)\/([^/]+)$/);
        if (bible) {
          return await handleBible(bible[1], decodeURIComponent(bible[2]), env);
        }
      }

      if (request.method === "POST" && url.pathname === "/snapshots") {
        // awaited so a failure gets the catch's CORS headers
        return await handleSnapshots(request, env, ctx);
      }

      if (request.method === "POST" && url.pathname === "/moves") {
        return await handleMove(request, env);
      }

      return reply("Not Found", 404);
    } catch (e) {
      return reply(`Worker error: ${e.message}`, 500);
    }
  },

  // every 5 minutes: the hour's first run does the lostark.bible follow-ups (their loopback calls would
  // eat the collector's fetches), the others collect market data
  async scheduled(controller, env, ctx) {
    const now = controller.scheduledTime;
    if (new Date(now).getUTCMinutes() < 5) return await followUp(env, ctx);
    try {
      console.log(JSON.stringify(await collect(env, now)));
    } catch (e) {
      // at most one a run; D1 itself may be what failed, so nothing is kept
      await alert(env, [`run failed: ${e.message}`]);
    }
  },
};
