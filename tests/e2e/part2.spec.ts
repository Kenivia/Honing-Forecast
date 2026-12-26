import { expect, test } from "@playwright/test";
import * as hf from "./helpers";

test("previewing Part 2 costs and going back changes nothing", async ({
  page,
}) => {
  const errors = hf.watch_errors(page);
  await hf.stub_market(page);
  await hf.open(page);
  await page.getByRole("button", { name: "Convert to T4.5 Serca" }).click();
  await hf.cell(page, "normal", "Weapon", 13).click();
  await hf.wait_for_optimizer(page);
  const before = await hf.read_gold(page);

  await page.getByRole("button", { name: "Preview Part 2" }).click();
  await expect(page.getByText("Normal Honing (Part 2 preview)")).toBeVisible();
  // Serca +11 is slot level 11, and what was wanted still is
  expect(await hf.cell_status(page, "normal", "Weapon", 11)).toBe("Done");
  expect(await hf.cell_status(page, "normal", "Weapon", 13)).toBe("Want");
  await hf.wait_for_optimizer(page);
  const weapon = await hf.read_gold(page);
  await hf.cell(page, "normal", "Belt", 10).click();
  await hf.wait_for_optimizer(page);
  expect(await hf.read_gold(page)).toBeGreaterThan(weapon);
  await expect(page.getByRole("group", { name: "Life Red" })).toBeVisible();
  const disabled = page.getByText("Progress update disabled for part 2");
  await expect(disabled.first()).toBeVisible();
  const rows = page.locator(".instruction-row");
  await expect(rows.getByRole("slider")).toHaveCount(0);
  await expect(
    page.getByRole("link", { name: "Scanner", exact: true }),
  ).toHaveCount(0);

  // six Serca +11 pieces give epic gear of 1730 everywhere
  const ilevel = page.getByText("Ilevel after the transfer: 1730.00");
  await expect(ilevel).toBeVisible();
  const icon = page.getByRole("img", { name: "Belt" }).first();
  await expect(icon).toHaveAttribute("style", /epic/);
  await icon.hover();
  await expect(
    page.getByText("Epic gear, Refine Lv. 1, item level 1730"),
  ).toBeVisible();
  const chests = page.locator(".card-shell", {
    hasText: "Chest opening advice",
  });
  await chests.locator(".question-mark").hover();
  await expect(page.getByText("as if they're opened")).toBeVisible();
  const honing = page.locator(".card-shell", {
    hasText: "honing level will no longer contribute item level.",
  });
  await honing.locator(".question-mark").hover();
  await expect(page.getByText("Rarity and polish level")).toBeVisible();
  await expect(page.getByText("starts at +0")).toBeVisible();
  await page.getByLabel("Material prices").hover();
  await expect(page.getByText("5 Serca Red", { exact: true })).toBeVisible();
  await page.mouse.move(0, 0);
  await page.waitForTimeout(1000); // the debounced save
  await page.reload();
  await expect(hf.cell(page, "normal", "Belt", 10)).toHaveText("+10");
  expect(await hf.cell_status(page, "normal", "Belt", 10)).toBe("Want");
  await expect(ilevel).toBeVisible();

  await page.getByRole("button", { name: "Back to Serca" }).click();
  // polled: the preview's gold stays up until the new result is in
  await expect
    .poll(
      async () => Math.abs((await hf.read_gold(page)) / before - 1) < 0.01,
      { timeout: 30_000 },
    )
    .toBe(true);
  await expect(
    page.getByRole("link", { name: "Scanner", exact: true }),
  ).toBeVisible();
  expect(errors).toEqual([]);
});

test("column buttons take the vambrace and belt in the preview only, and wants are shared", async ({
  page,
}) => {
  await hf.stub_market(page);
  await hf.open(page);
  await page.getByRole("button", { name: "Convert to T4.5 Serca" }).click();
  const column = page
    .getByRole("group", { name: "Normal honing" })
    .getByRole("button", { name: "+15", exact: true });
  const statuses = () =>
    Promise.all(
      ["Helmet", "Weapon", "Vambrace"].map((piece) =>
        hf.cell_status(page, "normal", piece, 15),
      ),
    );
  await column.click();
  expect(await statuses()).toEqual(["Want", "Want", "NotYet"]);
  await column.click();
  await column.click();
  expect(await statuses()).toEqual(["NotYet", "NotYet", "NotYet"]);

  await page.getByRole("button", { name: "Preview Part 2" }).click();
  await column.click();
  expect(await statuses()).toEqual(["Want", "Want", "Want"]);
  expect(await hf.cell_status(page, "normal", "Belt", 15)).toBe("Want");

  // what is wanted is shared with the real gear, both ways
  await page.getByRole("button", { name: "Back to Serca" }).click();
  expect(await statuses()).toEqual(["Want", "Want", "Want"]);
  await hf.cell(page, "normal", "Helmet", 17).click();
  await page.getByRole("button", { name: "Preview Part 2" }).click();
  expect(await hf.cell_status(page, "normal", "Helmet", 17)).toBe("Want");
  expect(await hf.cell_status(page, "normal", "Belt", 15)).toBe("Want");
});

test("KR is always in Part 2, with only the new materials at their prices", async ({
  page,
}) => {
  await page.route(hf.worker_route("/prices/"), (route) =>
    route.fulfill({
      json: route.request().url().includes("/prices/kr")
        ? [
            {
              item_slug: "kr-66420013",
              price: 618,
              timestamp: Date.now() / 1000,
              source: "kr",
            },
          ]
        : [],
    }),
  );
  await hf.open(page, "/market-mats/materials");
  await page.locator("select.selector").first().selectOption("kr");
  const ember = page.getByRole("group", { name: "Great Ember" });
  await expect(ember.getByLabel("Market price")).toHaveValue("618");
  await expect(
    page.getByRole("group", { name: "Red", exact: true }),
  ).toHaveCount(0);

  // always in Part 2 there
  await page.getByRole("link", { name: "Characters", exact: true }).click();
  await expect(page.getByText("Normal Honing", { exact: true })).toBeVisible();
  await expect(
    page.getByRole("button", { name: /Preview Part 2|^Back to/ }),
  ).toHaveCount(0);
  await hf.cell(page, "normal", "Weapon", 3).click();
  await expect(
    page.locator(".instruction-row").getByRole("slider").first(),
  ).toBeVisible();
  await expect(page.getByText("Progress update disabled")).toHaveCount(0);
  await page.getByLabel("Material prices").hover();
  await expect(page.getByText("actual KR market prices")).toBeVisible();
  await expect(page.getByText("618", { exact: true })).toBeVisible();
  await expect(page.getByText("Made from")).toHaveCount(0);
});

test("the preview advises how to spend Growth Coins", async ({ page }) => {
  const errors = hf.watch_errors(page);
  await hf.stub_market(page);
  await hf.open(page);
  await page.getByRole("button", { name: "Convert to T4.5 Serca" }).click();
  await hf.cell(page, "normal", "Weapon", 13).click();
  const leaps = page.getByRole("group", { name: "Serca Leaps", exact: true });
  await leaps.getByRole("textbox").first().fill("1000");
  await leaps.getByRole("textbox").first().blur();
  await page.getByRole("button", { name: "Preview Part 2" }).click();
  await hf.wait_for_optimizer(page);
  const chests = page.getByRole("group", { name: "Chest opening advice" });
  await expect(chests.getByText(/Spend [\d,]+ coins on/)).toBeVisible();
  const before = await hf.read_gold(page);

  await page.getByLabel("Edit chests").check();
  await expect(page.getByText("+ 1,000 Growth Coins from old")).toBeVisible();
  await page.getByLabel("Growth Coins count").first().fill("5000");
  await page.getByLabel("Growth Coins count").first().blur();
  await hf.wait_for_optimizer(page);
  expect(await hf.read_gold(page)).toBeLessThan(before);
  await page.getByLabel("Edit chests").uncheck();
  await page
    .locator(".card-shell", { hasText: "Chest opening advice" })
    .locator(".question-mark")
    .hover();
  await expect(page.getByText("Your Growth Coins come from:")).toBeVisible();
  await expect(page.getByText("6,000", { exact: true })).toBeVisible();
  expect(errors).toEqual([]);
});
