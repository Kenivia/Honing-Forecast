// Cloud saves between two devices (two browser contexts), against an in-memory stand-in for the Worker's /user
// routes (cloudflare/users.js), saves overwritten by conflict included; lostark.bible is stubbed too.
import { expect, test } from "@playwright/test";
import type { Browser, Page } from "@playwright/test";
import * as hf from "./helpers.ts";
import * as bh from "./bible_helpers.ts";
import * as ch from "./cloud_helpers.ts";

const CORS = {
  "access-control-allow-origin": "*",
  "access-control-allow-methods": "GET, POST, PUT, DELETE, OPTIONS",
  "access-control-allow-headers": "authorization, content-type, x-save-meta",
};

// the Worker's saves and overwritten tables for one user
class CloudStub {
  saves = new Map<string, any>();
  overwritten: any[] = [];
  on = true;
  // the Worker knows the token: it exchanged the code itself
  issued = true;
  next_n = 1;
  next_id = 1;
  clock = 1_000;
  puts: { device: string; meta: any }[] = [];
  list() {
    return [...this.saves.values()]
      .sort((a, b) => a.n - b.n)
      .map(({ body: _, ...rest }) => rest);
  }
  kept() {
    return this.overwritten.map(({ body: _, ...rest }) => rest);
  }
}

async function stub_cloud(page: Page, cloud: CloudStub) {
  await page.route(hf.worker_route("/user/"), (route) => {
    const req = route.request();
    const url = new URL(req.url());
    const method = req.method();
    if (method === "OPTIONS")
      return route.fulfill({ status: 204, headers: CORS });
    const [, , kind, key] = url.pathname.split("/");
    const ok = () => route.fulfill({ status: 200, headers: CORS, body: "ok" });
    const json = (data: any) => route.fulfill({ json: data, headers: CORS });
    const body = (data: Buffer | undefined) =>
      data
        ? route.fulfill({ status: 200, body: data, headers: CORS })
        : route.fulfill({ status: 404, headers: CORS });
    const meta = () => JSON.parse(req.headers()["x-save-meta"]);
    const now = () => (cloud.clock += 1_000);
    if (kind === "session" && method === "POST") {
      cloud.issued = true;
      return json({
        access_token: "uwo_t",
        token_type: "Bearer",
        expires_in: 7776000,
      });
    }
    if (kind === "session") return ok();
    if (!cloud.issued) return route.fulfill({ status: 401, headers: CORS });
    if (kind === "account") {
      cloud.on = req.postData() === "on";
      return ok();
    }
    if (kind === "overwritten") {
      if (method === "GET" && !key) return json(cloud.kept());
      const o = cloud.overwritten.find((x) => x.id === Number(key));
      if (method === "GET") return body(o?.body);
      if (method === "DELETE") {
        cloud.overwritten = cloud.overwritten.filter((x) => x !== o);
        return ok();
      }
      const m = meta();
      const from = cloud.saves.get(m.from);
      cloud.overwritten.unshift({
        id: cloud.next_id++,
        at: now(),
        from_device: m.from,
        from_n: from?.n ?? null,
        by_device: m.by,
        by_n: cloud.saves.get(m.by)?.n ?? null,
        restore: !!m.restore,
        version: m.copy ? from.version : m.version,
        summary: m.copy ? from.summary : m.summary,
        body: m.copy ? from.body : req.postDataBuffer(),
      });
      cloud.overwritten = cloud.overwritten.slice(0, 6);
      return ok();
    }
    if (method === "GET" && !key)
      return json({ on: cloud.on, saves: cloud.list() });
    const save = key && cloud.saves.get(key);
    if (method === "GET") return body(save?.body);
    if (method === "PUT") {
      if (!cloud.on) return route.fulfill({ status: 409, headers: CORS });
      const m = meta();
      cloud.puts.push({ device: key, meta: m });
      const row = {
        device: key,
        n: save?.n ?? cloud.next_n++,
        version: m.version,
        counters: m.counters,
        summary: m.summary,
        saved_at: now(),
        body: req.postDataBuffer(),
      };
      cloud.saves.set(key, row);
      return json({ n: row.n, saved_at: row.saved_at });
    }
    if (method === "DELETE") {
      cloud.on = false;
      cloud.saves.clear();
      cloud.overwritten = [];
      return ok();
    }
    return route.fulfill({ status: 404, headers: CORS });
  });
}

// a device signed in against the stub
const device = (browser: Browser, cloud: CloudStub, path?: string) =>
  ch.device(
    browser,
    async (page) => {
      await bh.stub_bible(page, []);
      await stub_cloud(page, cloud);
      await bh.sign_in_as(page);
    },
    path,
  );
const { add_roster, roster_labels, sync } = ch;

test("a fresh device loads the save of another", async ({ browser }) => {
  const cloud = new CloudStub();
  const pc = await device(browser, cloud);
  await add_roster(pc.page, "Main");
  await sync(pc.page);
  expect(cloud.puts).toHaveLength(1);
  expect(cloud.list()[0].summary).toEqual({ rosters: 2, chars: 2 });

  const phone = await device(browser, cloud);
  await expect(phone.page.getByText("Loaded Device 1's save")).toBeVisible();
  expect(await roster_labels(phone.page)).toEqual(["Roster 1", "Main"]);
  // nothing changed since: no upload
  await sync(phone.page);
  expect(cloud.puts).toHaveLength(1);

  // the phone's change reaches the pc, which changed nothing meanwhile
  await add_roster(phone.page, "Alts");
  await sync(phone.page);
  await sync(pc.page);
  await expect(pc.page.getByText("Loaded Device 2's save")).toBeVisible();
  expect(await roster_labels(pc.page)).toEqual(["Roster 1", "Main", "Alts"]);
  expect(pc.errors).toEqual([]);
  expect(phone.errors).toEqual([]);
  await pc.close();
  await phone.close();
});

test("changes on both devices ask which to keep", async ({ browser }) => {
  const cloud = new CloudStub();
  const pc = await device(browser, cloud);
  await add_roster(pc.page, "Main");
  await sync(pc.page);
  const phone = await device(browser, cloud);
  await expect(phone.page.getByText("Loaded Device 1's save")).toBeVisible();

  await add_roster(pc.page, "Pc");
  await sync(pc.page);
  await add_roster(phone.page, "Phone");
  await sync(phone.page);
  const popup = phone.page.getByRole("dialog", { name: "Choose a save" });
  await expect(popup).toContainText("Device 1 conflicts with this device");

  // keeping the phone's puts it ahead of both: the pc loads it by itself
  await popup.getByRole("button", { name: "Load this device's save" }).click();
  await expect(popup).toBeHidden();
  await sync(pc.page);
  await expect(pc.page.getByText("Loaded Device 2's save")).toBeVisible();
  expect(await roster_labels(pc.page)).toEqual(["Roster 1", "Main", "Phone"]);

  // the phone's discarded nothing; the pc's save is kept as overwritten
  expect(cloud.kept()).toMatchObject([
    { from_n: 1, by_n: 2, restore: false, summary: { rosters: 3 } },
  ]);

  // now the other way: the pc's save is taken and the phone's kept
  await add_roster(pc.page, "Pc2");
  await sync(pc.page);
  await add_roster(phone.page, "Phone2");
  await sync(phone.page);
  await popup.getByRole("button", { name: "Load Device 1's save" }).click();
  await expect(phone.page.getByText("Loaded Device 1's save")).toBeVisible();
  expect(await roster_labels(phone.page)).toEqual([
    "Roster 1",
    "Main",
    "Phone",
    "Pc2",
  ]);
  expect(cloud.kept()[0]).toMatchObject({
    from_n: 2,
    by_n: 1,
    summary: { rosters: 4 },
  });
  // the pc sees the phone took its save: nothing to ask
  await sync(pc.page);
  await expect(pc.page.getByRole("dialog")).toBeHidden();
  expect(pc.errors).toEqual([]);
  expect(phone.errors).toEqual([]);
  await pc.close();
  await phone.close();
});

test("the Cloud Sync tab restores, downloads and deletes overwritten saves", async ({
  browser,
}) => {
  const cloud = new CloudStub();
  const pc = await device(browser, cloud);
  await add_roster(pc.page, "Main");
  await sync(pc.page);
  const phone = await device(browser, cloud);
  await expect(phone.page.getByText("Loaded Device 1's save")).toBeVisible();
  await add_roster(pc.page, "Pc");
  await sync(pc.page);
  await add_roster(phone.page, "Phone");
  await sync(phone.page);
  await phone.page
    .getByRole("dialog", { name: "Choose a save" })
    .getByRole("button", { name: "Load this device's save" })
    .click();
  await pc.close();

  await phone.page.getByRole("link", { name: "Cloud Sync" }).click();
  const row = phone.page.getByRole("group", {
    name: "Overwritten save from Device 1",
  });
  await expect(row).toContainText("Device 1");
  await expect(row).toContainText("3 rosters, 3 characters");

  const download = phone.page.waitForEvent("download");
  await row.getByRole("button", { name: "Export" }).click();
  expect((await download).suggestedFilename()).toMatch(
    /^honing-forecast-device-1-overwritten-/,
  );

  // restoring keeps the phone's current save in the list
  await row.getByRole("button", { name: "Load", exact: true }).click();
  const confirm = phone.page.getByRole("dialog", { name: "Confirm load" });
  await confirm.getByRole("button", { name: "Load", exact: true }).click();
  await expect(phone.page.getByText("Restored Device 1's save")).toBeVisible();
  expect(await roster_labels(phone.page)).toEqual(["Roster 1", "Main", "Pc"]);
  const restored = phone.page.getByRole("group", {
    name: "Overwritten save from Device 2",
  });
  await expect(restored).toContainText("3 rosters");

  await restored.getByRole("button", { name: "Delete" }).click();
  const del = phone.page.getByRole("dialog", { name: "Confirm delete" });
  await expect(del).toContainText("can't be undone");
  await del.getByRole("button", { name: "Delete" }).click();
  await expect(restored).toHaveCount(0);
  expect(cloud.overwritten).toHaveLength(1);

  await phone.page
    .getByRole("button", { name: "Delete all cloud saves" })
    .click();
  await del.getByRole("button", { name: "Delete" }).click();
  await expect(
    phone.page.getByText("No conflicts have occurred."),
  ).toBeVisible();
  expect(cloud.saves.size).toBe(0);
  // which also stops syncing the account, until ticked again; the device's own setting stays
  const account = phone.page.getByRole("checkbox", {
    name: "Sync this account",
  });
  const own = phone.page.getByRole("checkbox", { name: "Sync this device" });
  await expect(account).not.toBeChecked();
  await expect(own).toBeChecked();
  await expect(own).toBeDisabled();
  await expect(phone.page.getByText("All cloud saves deleted")).toBeVisible();
  await account.check();
  await expect.poll(() => cloud.saves.size).toBe(1);
  expect(phone.errors).toEqual([]);
  await phone.close();
});

test("turning the account off stops every device and keeps the saves", async ({
  browser,
}) => {
  const cloud = new CloudStub();
  const pc = await device(browser, cloud);
  await add_roster(pc.page, "Main");
  await sync(pc.page);
  const phone = await device(browser, cloud);
  await expect(phone.page.getByText("Loaded Device 1's save")).toBeVisible();

  const account = (page: Page) =>
    page.getByRole("checkbox", { name: "Sync this account" });
  await pc.page.getByRole("link", { name: "Cloud Sync" }).click();
  await account(pc.page).uncheck();
  await expect.poll(() => cloud.on).toBe(false);
  expect(cloud.saves.size).toBe(1);

  // the phone changes: nothing is uploaded, and its tab shows why
  await add_roster(phone.page, "Phone");
  await sync(phone.page);
  expect(cloud.puts).toHaveLength(1);
  await phone.page.getByRole("link", { name: "Cloud Sync" }).click();
  await expect(account(phone.page)).not.toBeChecked();

  // back on from the phone: its change goes up, and the pc loads it
  await account(phone.page).check();
  await expect.poll(() => cloud.puts.length).toBe(2);
  await sync(pc.page);
  await expect(pc.page.getByText("Loaded Device 2's save")).toBeVisible();
  await expect(account(pc.page)).toBeChecked();
  expect(pc.errors).toEqual([]);
  expect(phone.errors).toEqual([]);
  await pc.close();
  await phone.close();
});

test("a save of a newer version reloads once, then says so", async ({
  browser,
}) => {
  const cloud = new CloudStub();
  const pc = await device(browser, cloud);
  await add_roster(pc.page, "Main");
  await sync(pc.page);
  await pc.close();
  cloud.saves.values().next().value.version = 99;

  const phone = await device(browser, cloud, "/roster-setup/saves");
  await expect(
    phone.page.getByText("Updated to the latest version"),
  ).toBeVisible();
  await expect(
    phone.page.getByText("Device 1's save is from a newer version of the site"),
  ).toBeVisible();
  expect(await roster_labels(phone.page)).toEqual(["Roster 1"]);
  await phone.close();
});

test("a token the Worker refuses signs out; signing in from the header syncs", async ({
  browser,
}) => {
  const cloud = new CloudStub();
  cloud.issued = false;
  const pc = await device(browser, cloud, "/roster-setup/saves");
  const sign_in = pc.page
    .locator("header")
    .getByRole("button", { name: "Sign in" });
  await expect(sign_in).toBeVisible();
  expect(await bh.bible_auth(pc.page)).toBeNull();
  await add_roster(pc.page, "Main");
  expect(cloud.puts).toHaveLength(0);
  // saved before the sign-in leaves the page
  await pc.page.waitForTimeout(1000);
  await sign_in.click();
  await expect(pc.page.getByText(/Last synced/)).toBeVisible();
  await expect(pc.page).toHaveURL(/\/roster-setup\/saves$/);
  await expect.poll(() => cloud.puts.length).toBeGreaterThan(0);
  expect(await roster_labels(pc.page)).toContain("Main");
  await pc.close();
});

test("signed out, the tab offers the sign-in", async ({ page }) => {
  await page.addInitScript(() => ((window as any).hf_cloud_test = true));
  await hf.stub_market(page);
  await hf.open(page, "/roster-setup/saves");
  await expect(
    page.getByRole("button", { name: "Sign in with lostark.bible" }),
  ).toBeVisible();
});
