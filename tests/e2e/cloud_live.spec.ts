// Cloud saves against the remote dev Worker (`pnpm cloudflare-dev`, localhost:8787) and the real lostark.bible, with
// the author's token: BIBLE_TOKEN in .env.local (see bible_live.spec.ts). Remote dev binds USERS to test-hf-users
// (wrangler.toml), so this only ever empties and fills that database, never the real saves. lostark.bible answers only
// Workers it lets through, which a plain local `wrangler dev` is not (403). One project: both would share the data.
import { expect, test } from "@playwright/test";
import type { APIRequestContext, Page } from "@playwright/test";
import { execSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import zlib from "node:zlib";
import * as hf from "./helpers.ts";
import * as ch from "./cloud_helpers.ts";

// CLOUD_LIVE_URL when 8787 is taken and wrangler picked another port
const LIVE = process.env.CLOUD_LIVE_URL ?? "http://localhost:8787";
const ENV = new URL("../../.env.local", import.meta.url);
const TOKEN = fs.existsSync(ENV)
  ? fs
      .readFileSync(ENV, "utf8")
      .match(/^BIBLE_TOKEN=(.+)$/m)?.[1]
      .trim()
  : undefined;
const AUTH = { Authorization: `Bearer ${TOKEN}` };
const D1 = "11111111-1111-4111-8111-111111111111";
const D2 = "22222222-2222-4222-8222-222222222222";

test.skip(!TOKEN, "needs BIBLE_TOKEN in .env.local");
test.describe.configure({ mode: "serial" });

test.beforeAll(async ({ request, browserName }) => {
  test.skip(browserName !== "chromium", "one project: the runs share data");
  const up = await request.get(`${LIVE}/user/saves`).catch(() => null);
  test.skip(!up, "needs the remote dev Worker: pnpm cloudflare-dev");

  // BIBLE_TOKEN is valid on lostark.bible but not issued through the Worker: refused
  await request.delete(`${LIVE}/user/session`, { headers: AUTH });
  const refused = await request.get(`${LIVE}/user/saves`, { headers: AUTH });
  expect(refused.status()).toBe(401);
  // then entered as if it had been, long ago, so its first use is checked with lostark.bible
  const user = await request.get("https://lostark.bible/api/oauth/user", {
    headers: AUTH,
  });
  const { id } = await user.json();
  const hash = crypto.createHash("sha256").update(TOKEN).digest("hex");
  execSync(
    `pnpm exec wrangler d1 execute test-hf-users --remote --env test --config cloudflare/wrangler.toml --command "INSERT INTO tokens VALUES ('${hash}', ${Number(id)}, 0)"`,
  );
});
test.afterAll(({ request }) =>
  request.delete(`${LIVE}/user/session`, { headers: AUTH }),
);
const set_account = (request: APIRequestContext, data: "on" | "off") =>
  request.put(`${LIVE}/user/account`, { headers: AUTH, data });
// every test starts and ends with no saves, and syncing on (deleting turns it off)
const clear = async (request: APIRequestContext) => {
  await request.delete(`${LIVE}/user/saves`, { headers: AUTH });
  await set_account(request, "on");
};
test.beforeEach(({ request }) => clear(request));
test.afterEach(({ request }) => clear(request));

const put = (
  request: APIRequestContext,
  device: string,
  body: object,
  meta: object,
) =>
  request.put(`${LIVE}/user/saves/${device}`, {
    headers: {
      ...AUTH,
      "X-Save-Meta": JSON.stringify({
        version: 14,
        summary: { rosters: 1, chars: 1 },
        ...meta,
      }),
    },
    data: zlib.gzipSync(JSON.stringify(body)),
  });
// path under /user/
const read = async (request: APIRequestContext, path: string) => {
  const r = await request.get(`${LIVE}/user/${path}`, { headers: AUTH });
  expect(r.status()).toBe(200);
  return JSON.parse(zlib.gunzipSync(await r.body()).toString());
};
const list = async (request: APIRequestContext, what = "saves") => {
  const r = await request.get(`${LIVE}/user/${what}`, { headers: AUTH });
  return what === "saves" ? (await r.json()).saves : r.json();
};
// a save overwritten by conflict: the body sent, or with copy `from`'s cloud save
const keep = (
  request: APIRequestContext,
  from: string,
  by: string,
  body: object | null,
  restore = false,
) =>
  request.post(`${LIVE}/user/overwritten`, {
    headers: {
      ...AUTH,
      "X-Save-Meta": JSON.stringify({
        from,
        by,
        restore,
        copy: body === null,
        version: 14,
        summary: { rosters: 9, chars: 9 },
      }),
    },
    data: body === null ? undefined : zlib.gzipSync(JSON.stringify(body)),
  });

test("the Worker accepts only tokens and codes of its own sign-in", async ({
  request,
}) => {
  expect((await request.get(`${LIVE}/user/saves`)).status()).toBe(401);
  const bad = await request.get(`${LIVE}/user/saves`, {
    headers: { Authorization: "Bearer uwo_not_a_token" },
  });
  expect(bad.status()).toBe(401);
  // 400 is lostark.bible's answer to a made-up code: the Worker reaches its token endpoint
  const code = await request.post(`${LIVE}/user/session`, {
    data: JSON.stringify({
      code: "made_up",
      verifier: "v".repeat(43),
      redirect_uri: "http://localhost:5173/auth/callback",
    }),
  });
  expect(await code.text()).toBe("lostark.bible 400");
  expect(await list(request)).toEqual([]);
});

test("the Worker numbers devices and keeps overwritten saves", async ({
  request,
}) => {
  const n = async (r: Promise<any>) => (await (await r).json()).n;
  expect(await n(put(request, D1, { a: 1 }, { counters: { x: 1 } }))).toBe(1);
  expect(await n(put(request, D2, { b: 1 }, { counters: { y: 1 } }))).toBe(2);
  await put(request, D1, { a: 2 }, { counters: { x: 2 } });
  expect(await read(request, `saves/${D1}`)).toEqual({ a: 2 });
  expect(await list(request)).toMatchObject([
    { device: D1, n: 1, counters: { x: 2 } },
    { device: D2, n: 2, counters: { y: 1 } },
  ]);

  // a conflict lost by this device (body sent), then one won by it (copied from the other's cloud save)
  expect((await keep(request, D1, D2, { mine: 1 })).status()).toBe(200);
  expect((await keep(request, D2, D1, null)).status()).toBe(200);
  const [won, lost] = await list(request, "overwritten");
  expect(lost).toMatchObject({
    from_device: D1,
    from_n: 1,
    by_n: 2,
    restore: false,
    summary: { rosters: 9 },
  });
  expect(won).toMatchObject({ from_n: 2, by_n: 1, summary: { rosters: 1 } });
  expect(await read(request, `overwritten/${lost.id}`)).toEqual({ mine: 1 });
  expect(await read(request, `overwritten/${won.id}`)).toEqual({ b: 1 });

  // the newest six are kept
  for (let i = 0; i < 5; i++) await keep(request, D1, D2, { i }, i === 4);
  const kept = await list(request, "overwritten");
  expect(kept).toHaveLength(6);
  expect(kept[0]).toMatchObject({ restore: true });
  expect(kept.some((o: any) => o.id === lost.id)).toBe(false);
  await request.delete(`${LIVE}/user/overwritten/${kept[0].id}`, {
    headers: AUTH,
  });
  expect(await list(request, "overwritten")).toHaveLength(5);

  // deleting everything clears both and turns the account off, and numbering starts again
  await request.delete(`${LIVE}/user/saves`, { headers: AUTH });
  expect(await list(request)).toEqual([]);
  expect(await list(request, "overwritten")).toEqual([]);
  const refused = await put(request, D2, { b: 2 }, { counters: { y: 2 } });
  expect(refused.status()).toBe(409);
  await set_account(request, "on");
  expect(await n(put(request, D2, { b: 2 }, { counters: { y: 2 } }))).toBe(1);
});

// a device whose /user/ requests go to the remote dev Worker, signed in with the real token
async function live_device(browser: any) {
  return ch.device(browser, async (page: Page) => {
    await page.route(hf.worker_route("/user/"), async (route) => {
      const url = new URL(route.request().url());
      const response = await route.fetch({
        url: LIVE + url.pathname + url.search,
      });
      await route.fulfill({ response });
    });
    // signing out never revokes the real token
    await page.route(/lostark\.bible\/oauth\/revoke/, (route) =>
      route.fulfill({
        status: 200,
        headers: { "access-control-allow-origin": "*" },
      }),
    );
    await page.addInitScript((token) => {
      if (sessionStorage.getItem("test_signed_in")) return;
      sessionStorage.setItem("test_signed_in", "1");
      localStorage.setItem(
        "bible_auth",
        JSON.stringify({
          token,
          expires_at: Date.now() + 86_400_000,
          name: "Live",
        }),
      );
    }, TOKEN);
  });
}

test("two devices sync through the remote Worker", async ({ browser }) => {
  const pc = await live_device(browser);
  await ch.add_roster(pc.page, "Main");
  await ch.sync(pc.page);

  const phone = await live_device(browser);
  await expect(phone.page.getByText("Loaded Device 1's save")).toBeVisible();
  expect(await ch.roster_labels(phone.page)).toEqual(["Roster 1", "Main"]);

  // both change: the phone keeps its own, then the pc follows it
  await ch.add_roster(pc.page, "Pc");
  await ch.sync(pc.page);
  await ch.add_roster(phone.page, "Phone");
  await ch.sync(phone.page);
  const popup = phone.page.getByRole("dialog", { name: "Choose a save" });
  await popup.getByRole("button", { name: "Load this device's save" }).click();
  await expect(popup).toBeHidden();
  // the popup closes before the phone's save is up
  await expect
    .poll(() => ch.with_cloud(phone.page, (m) => m.cloud.busy))
    .toBe(false);
  await ch.sync(pc.page);
  await expect(pc.page.getByText("Loaded Device 2's save")).toBeVisible();
  expect(await ch.roster_labels(pc.page)).toEqual([
    "Roster 1",
    "Main",
    "Phone",
  ]);

  // the pc's save the phone won over is kept
  await phone.page.getByRole("link", { name: "Cloud Sync" }).click();
  await expect(
    phone.page.getByRole("group", { name: "Overwritten save from Device 1" }),
  ).toBeVisible();
  expect(pc.errors).toEqual([]);
  expect(phone.errors).toEqual([]);
  await pc.close();
  await phone.close();
});
