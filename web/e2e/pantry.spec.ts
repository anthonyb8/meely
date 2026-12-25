// ANB-197: what is at home is kept in units a person would use, staples are
// marked, and marking a week cooked takes what it used out of the pantry,
// once, and says what to check.
import { expect, test } from "@playwright/test";
import { shot } from "./fixtures";
import { ingredient, Library } from "./library";
import { TODAY, WEEK } from "./plans";

function kitchen(): Library {
  const library = new Library();
  const rice = { unit: "cup", base_amount: 185 };
  library.ingredients.seed({ name: "Basmati Rice", section_id: 5, conversions: [rice], packages: [{ label: "2 lb bag", base_amount: 907 }] });
  library.ingredients.seed({ name: "Garlic", section_id: 3 });
  library.ingredients.seed({ name: "Salt", section_id: 4 });
  return library;
}

test("rice is kept by the kilo and salt as a staple", async ({ page }, info) => {
  const library = kitchen();
  await library.serve(page);
  await page.goto("/pantry");
  await expect(page.getByText("Pantry is empty")).toBeVisible();

  await page.getByRole("button", { name: "Add" }).click();
  await page.getByRole("searchbox", { name: "Search names" }).fill("rice");
  await page.getByRole("button", { name: "Basmati Rice" }).click();
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("alert")).toHaveText("Say how much Basmati Rice there is.");
  await page.getByLabel("I have").fill("1");
  await expect(page.getByLabel("Unit").locator("option")).toHaveText(["g", "kg", "cup", "2 lb bag"]);
  await page.getByLabel("Unit").selectOption("kg");
  await page.waitForTimeout(300);
  await shot(page, info.outputPath("pantry-edit.png"));
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("button", { name: "Basmati Rice" })).toContainText("1 kg");

  await page.getByRole("button", { name: "Add" }).click();
  await page.getByRole("button", { name: "Salt" }).click();
  await page.getByRole("switch", { name: "Staple" }).check();
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("button", { name: "Salt" })).toContainText("staple");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await shot(page, info.outputPath("pantry.png"));
  expect([...library.pantry]).toEqual([
    [1, { base_amount: 1000, staple: false }],
    [3, { base_amount: 0, staple: true }],
  ]);

  await page.reload();
  await page.getByRole("button", { name: "Basmati Rice" }).click();
  await expect(page.getByLabel("I have")).toHaveValue("1");
  await expect(page.getByLabel("Unit")).toHaveValue("kg");
  await page.getByRole("button", { name: "Take out of the pantry" }).click();
  await expect(page.getByRole("button", { name: "Basmati Rice" })).toHaveCount(0);
});

test("a cooked week comes off the pantry and says what to check", async ({ page }, info) => {
  const library = kitchen();
  const bowls = library.seed({
    title: "Rice bowls",
    groups: [{ name: "", ingredients: [ingredient(300, "g", "basmati rice"), ingredient(20, "g", "garlic"), ingredient(1, "handful", "sorrel")] }],
  });
  library.pantry.set(1, { base_amount: 1000, staple: false });
  library.pantry.set(2, { base_amount: 15, staple: false });
  library.plans.weeks.set(WEEK, [{ recipe_id: bowls.id, multiplier: 2 }]);
  await page.clock.setFixedTime(TODAY);
  await library.serve(page);
  await page.goto("/plan");
  await page.getByRole("button", { name: "Mark week cooked" }).click();
  await expect(page.getByText("This cannot be undone.")).toBeVisible();
  await page.getByRole("button", { name: "Mark cooked" }).click();

  await expect(page.getByText("Cooked today. The pantry is updated.")).toBeVisible();
  await expect(page.getByRole("listitem").filter({ hasText: "Garlic" })).toContainText("short by 25 g");
  await expect(page.getByRole("listitem").filter({ hasText: "1 handful sorrel" })).toContainText("×2");
  // A cooked week is neither changed nor cooked again.
  for (const name of ["Mark week cooked", "Add", "One more"]) {
    await expect(page.getByRole("button", { name })).toHaveCount(0);
  }
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await shot(page, info.outputPath("cooked.png"));

  await page.getByRole("link", { name: "Open the pantry" }).click();
  await expect(page.getByRole("button", { name: "Basmati Rice" })).toContainText("400 g");
  await expect(page.getByRole("button", { name: "Garlic" })).toContainText("0 g");
});
