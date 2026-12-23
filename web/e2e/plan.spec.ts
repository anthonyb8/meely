// ANB-196: recipes are added to the week from the Library, their own page or
// the Plan screen, and scaled there; the week says how many meals are covered
// and how an average day sits against the goals; a past week can be viewed
// and copied into this one.
import { expect, test, type Page } from "@playwright/test";
import { shot } from "./fixtures";
import { Library } from "./library";
import { TODAY, WEEK } from "./plans";

async function kitchen(page: Page): Promise<Library> {
  const library = new Library();
  library.goals = { calories: 2200, protein_g: 150, meals_per_day: 2 };
  library.seed({ title: "Beef rice bowls", protein_g: 82, calories: 900 });
  library.seed({ title: "Lemon pasta", protein_g: 80, calories: 1000 });
  library.seed({ title: "Turkey chilli", protein_g: 85, calories: 1000, servings: 2 });
  await page.clock.setFixedTime(TODAY);
  await library.serve(page);
  return library;
}

test("a week is filled and scaled until its meals are covered", async ({ page }, info) => {
  const library = await kitchen(page);
  await page.goto("/");
  const planned = page.getByRole("button", { name: "Beef rice bowls in this week" });
  await planned.click();
  await expect(planned).toHaveAttribute("aria-pressed", "true");
  await shot(page, info.outputPath("library-planned.png"));

  await page.getByRole("link", { name: "Lemon pasta" }).click();
  await page.getByRole("button", { name: "Add to this week" }).click();
  await expect(page.getByRole("button", { name: "In this week", exact: true })).toBeVisible();
  await page.waitForTimeout(300);
  await shot(page, info.outputPath("recipe-planned.png"));
  await page.getByRole("link", { name: "Back to Library" }).click();
  await page.getByRole("link", { name: "Plan", exact: true }).click();

  await expect(page.getByText("Mon 21 to Sun 27 Dec")).toBeVisible();
  await expect(page.getByText("8 of 14 meals covered")).toBeVisible();
  await page.getByRole("button", { name: "Add" }).click();
  await page.getByRole("searchbox", { name: "Search recipes" }).fill("chil");
  await page.getByRole("button", { name: "Plan Turkey chilli" }).click();
  await expect(page.getByRole("button", { name: "Plan Turkey chilli" })).toHaveAttribute("aria-pressed", "true");
  await page.waitForTimeout(300);
  await shot(page, info.outputPath("plan-add.png"));
  await page.getByRole("button", { name: "Done" }).click();

  const chilli = page.getByRole("group", { name: "Batches of Turkey chilli" });
  await chilli.getByRole("button", { name: "One more" }).click();
  await expect(page.getByText("12 of 14 meals covered")).toBeVisible();
  await expect(page.getByText("2 servings, makes 4")).toBeVisible();
  await expect(page.getByText("2 to go")).toBeVisible();
  // (4 x 82 + 4 x 80 + 4 x 85) / 7 = 141 g, and 11,600 / 7 = 1,657 kcal.
  const protein = page.getByRole("group", { name: "Protein" });
  await expect(protein).toContainText("141 g");
  await expect(protein).toContainText("Within 10% of your goal");
  await expect(page.getByRole("group", { name: "Calories" })).toContainText("25% under your goal");
  await shot(page, info.outputPath("plan.png"));

  // Quick taps all count, and one fewer than one takes the recipe out.
  library.plans.slow = 80;
  const more = chilli.getByRole("button", { name: "One more" });
  await more.click();
  await more.click();
  await expect(chilli).toContainText("×4");
  library.plans.slow = 0;
  const pasta = page.getByRole("group", { name: "Batches of Lemon pasta" });
  await pasta.getByRole("button", { name: "One fewer" }).click();
  await expect(pasta).toHaveCount(0);
  expect(library.plans.weeks.get(WEEK)).toEqual([
    { recipe_id: 1, multiplier: 1 },
    { recipe_id: 3, multiplier: 4 },
  ]);

  // A recipe opened from the plan goes back to the plan.
  await page.getByRole("link", { name: "Beef rice bowls" }).click();
  await page.getByRole("button", { name: "Delete recipe" }).click();
  await expect(page.getByText("from the week it is planned in")).toBeVisible();
  await page.getByRole("button", { name: "Keep it" }).click();
  await page.getByRole("link", { name: "Back to Library" }).click();
  await expect(page.getByText("12 of 14 meals covered")).toBeVisible();
});

test("last week stays to be seen, and is copied into this one", async ({ page }, info) => {
  const library = await kitchen(page);
  library.plans.weeks.set("2026-12-14", [
    { recipe_id: 1, multiplier: 1 },
    { recipe_id: 3, multiplier: 5 },
  ]);
  await page.goto("/plan");
  await expect(page.getByText("Nothing planned")).toBeVisible();
  await shot(page, info.outputPath("plan-empty.png"));
  await page.getByRole("button", { name: "Week before" }).click();
  await expect(page.getByRole("heading", { name: "Last week" })).toBeVisible();
  await expect(page.getByText("14 of 14 meals covered")).toBeVisible();
  await expect(page.getByText("2 servings ×5, makes 10")).toBeVisible();
  await expect(page.getByRole("button", { name: "One more" })).toHaveCount(0);
  await shot(page, info.outputPath("plan-past.png"));

  await page.getByRole("button", { name: "Copy into this week" }).click();
  await expect(page.getByRole("heading", { name: "This week" })).toBeVisible();
  await expect(page.getByRole("group", { name: "Batches of Turkey chilli" })).toContainText("×5");

  await page.getByRole("button", { name: "Week after" }).click();
  await expect(page.getByText("Mon 28 Dec to Sun 3 Jan")).toBeVisible();
  await page.getByRole("button", { name: "Copy this week" }).click();
  await expect(page.getByText("14 of 14 meals covered")).toBeVisible();
});

test("a screen left alone reads its week once", async ({ page }) => {
  const library = await kitchen(page);
  library.plans.weeks.set(WEEK, [{ recipe_id: 1, multiplier: 1 }]);
  for (const [path, shown] of [
    ["/plan", "4 of 14 meals covered"],
    ["/groceries", "600 g chicken thighs"],
  ] as const) {
    await page.goto(path);
    await expect(page.getByText(shown)).toBeVisible();
    let reads = 0;
    page.on("request", (request) => (reads += Number(request.url().includes("/api/"))));
    await page.waitForTimeout(500);
    expect(reads, path).toBe(0);
  }
});

test("a day just past 10% off its goal does not read as within it", async ({ page }) => {
  const library = await kitchen(page);
  // 4 servings of 235.2 g are 134.4 g a day, 10.4% short of 150.
  library.seed({ title: "Protein pots", protein_g: 235.2, calories: 0 });
  library.plans.weeks.set(WEEK, [{ recipe_id: 4, multiplier: 1 }]);
  await page.goto("/plan");
  await expect(page.getByRole("group", { name: "Protein", exact: true })).toContainText("10% under your goal");
});
