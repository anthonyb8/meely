// ANB-198: the week's shopping is one list in store order, less what is at
// home and in packages the store sells; lines tick off and stay ticked, each
// says where it comes from, and putting them away fills the pantry.
import { expect, test } from "@playwright/test";
import { shot } from "./fixtures";
import { ingredient, Library } from "./library";
import { TODAY, WEEK } from "./plans";

test("a week's shopping is ticked off, kept over a reload and put away", async ({ page }, info) => {
  const library = new Library();
  const { ingredients } = library;
  ingredients.seed({
    name: "Basmati Rice",
    section_id: 5,
    conversions: [{ unit: "cup", base_amount: 185 }],
    packages: [{ label: "2 lb bag", base_amount: 907 }],
  });
  ingredients.seed({ name: "Beef Strips, Lean", section_id: 1, packages: [{ label: "500 g pack", base_amount: 500 }] });
  ingredients.seed({ name: "Salt", section_id: 4 });
  library.pantry.set(1, { base_amount: 200, staple: false });
  library.pantry.set(3, { base_amount: 0, staple: true });
  library.seed({
    title: "Beef rice bowls",
    groups: [{ name: "", ingredients: [ingredient(300, "g", "basmati rice"), ingredient(450, "g", "beef strips, lean"), ingredient(5, "g", "salt")] }],
  });
  library.seed({
    title: "Smoky turkey chilli",
    groups: [{ name: "", ingredients: [ingredient(1, "cup", "basmati rice"), ingredient(1, "tbsp", "harissa paste")] }],
  });
  library.plans.weeks.set(WEEK, [
    { recipe_id: 1, multiplier: 1 },
    { recipe_id: 2, multiplier: 1 },
  ]);
  await page.clock.setFixedTime(TODAY);
  await library.serve(page);
  await page.goto("/groceries");

  await expect(page.getByRole("heading", { level: 2 })).toHaveText(["This week", "Meats", "Pantry", "Not linked or no amount"]);
  await expect(page.getByText("Salt")).toHaveCount(0);
  const rice = page.getByRole("listitem").filter({ hasText: "Basmati Rice" });
  await expect(rice).toContainText("1 × 2 lb bag");
  await rice.getByRole("button", { name: "Where Basmati Rice is used" }).click();
  for (const words of ["Beef rice bowls", "300 g", "Smoky turkey chilli", "185 g", "In the pantry", "622 g"]) {
    await expect(rice).toContainText(words);
  }

  const beef = page.getByRole("checkbox", { name: "Beef Strips, Lean" });
  await page.getByText("Beef Strips, Lean").click();
  await expect(beef).toBeChecked();
  await page.getByText("1 tbsp harissa paste").click();
  await expect(page.getByRole("button", { name: "Put away 1 ticked item" })).toBeVisible();
  await page.waitForTimeout(200);
  await shot(page, info.outputPath("groceries.png"));
  await page.reload();
  await expect(beef).toBeChecked();
  await expect(rice.getByRole("checkbox")).not.toBeChecked();

  await rice.getByRole("checkbox").check();
  await page.getByRole("button", { name: "Put away 2 ticked items" }).click();
  await expect(rice).toHaveCount(0);
  await expect(page.getByText("1 tbsp harissa paste")).toBeVisible();
  await page.getByRole("link", { name: "Pantry", exact: true }).click();
  await expect(page.getByRole("button", { name: "Basmati Rice" })).toContainText("1.11 kg");
  await expect(page.getByRole("button", { name: "Beef Strips, Lean" })).toContainText("500 g");
});

test("a tick that could not be kept comes off again", async ({ page }) => {
  const library = new Library();
  library.seed({});
  library.plans.weeks.set(WEEK, [{ recipe_id: 1, multiplier: 1 }]);
  await page.clock.setFixedTime(TODAY);
  await library.serve(page);
  await page.goto("/groceries");
  await page.route("**/groceries", (route) => route.abort());
  await page.getByText("1 lemon").click();
  await expect(page.getByRole("alert")).toHaveText("Can't reach meely. Is meely serve running?");
  await expect(page.getByRole("checkbox", { name: "1 lemon" })).not.toBeChecked();
});
