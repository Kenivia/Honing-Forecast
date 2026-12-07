// Devices and CloudSync access for cloud.spec.ts (stubbed Worker) and cloud_live.spec.ts (remote Worker).
import type { Browser, Page } from "@playwright/test";
import * as hf from "./helpers.ts";
import * as bh from "./bible_helpers.ts";

// a browser of its own (one device) on `path`; setup routes and signs it in first
export async function device(
  browser: Browser,
  setup: (page: Page) => Promise<void>,
  path = "/roster-setup",
) {
  const context = await browser.newContext();
  const page = await context.newPage();
  const errors = hf.watch_errors(page);
  // dev builds sync only with this set (Utils/CloudSync.ts, cloud_allowed)
  await page.addInitScript(() => ((window as any).hf_cloud_test = true));
  await hf.stub_market(page);
  await bh.stub_character(page, {});
  await setup(page);
  await hf.open(page, path);
  return { page, errors, close: () => context.close() };
}

// runs fn against the page's CloudSync module
export async function with_cloud<T>(page: Page, fn: (m: any) => T): Promise<T> {
  return page.evaluate(async (src) => {
    const url = performance
      .getEntriesByType("resource")
      .map((e) => e.name)
      .find((n) => n.includes("Utils/CloudSync.ts"));
    const m = await import(url);
    return new Function("m", `return (${src})(m)`)(m);
  }, fn.toString());
}

// a second roster named `name`: no longer an untouched save
export const add_roster = (page: Page, name: string) =>
  bh.with_store(
    page,
    (s, n: string) => {
      s.add_roster();
      s.rename_roster(s.roster_ids[s.roster_ids.length - 1], n);
    },
    name,
  );
export const roster_labels = (page: Page) =>
  bh.with_store(page, (s) =>
    s.roster_ids.map((id: string) => s.roster_label(id)),
  );
// a sync that loads a save reloads the page, which ends the evaluate
export const sync = (page: Page) =>
  with_cloud(page, (m) => m.cloud_sync()).catch((e) => {
    if (!/context was destroyed/.test(e.message)) throw e;
  });
