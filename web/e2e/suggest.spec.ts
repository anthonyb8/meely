// ANB-199: a suggested week keeps what is planned or locked, says why it
// chose the rest, brings others when asked again, and changes the plan only
// when it is used.
import { expect, test } from "@playwright/test";
import { shot } from "./fixtures";
import { Library } from "./library";
import { TODAY, WEEK } from "./plans";

test("a week is suggested around what is locked, and kept only when used", async ({ page }, info) => {
  const library = new Library();
  library.goals = { calories: null, protein_g: 150, meals_per_day: 2 };
  for (const title of ["Beef rice bowls", "Lemon pasta", "Turkey chilli", "Cilantro chicken", "Garlic noodles", "Miso salmon"]) {
    library.seed({ title, protein_g: 80 });
  }
  const planned = [{ recipe_id: 1, multiplier: 2 }];
  library.plans.weeks.set(WEEK, planned);
  await page.clock.setFixedTime(TODAY);
  await library.serve(page);
  await page.goto("/plan");
  await page.getByRole("link", { name: "Suggest" }).click();

  const batches = page.getByRole("list", { name: "Suggested batches" }).getByRole("listitem");
  await expect(batches).toHaveCount(3);
  await expect(batches.nth(0)).toContainText("4 servings ×2, makes 8");
  await expect(batches.nth(0)).toContainText("Locked: it stays");
  await expect(batches.nth(1)).toContainText("Uses the rest of the lemon");
  await expect(page.getByText("16 of 14 meals")).toBeVisible();
  await expect(page.getByText("about 640 g")).toBeVisible();
  const lock = page.getByRole("button", { name: "Lock Turkey chilli" });
  await lock.click();
  await expect(lock).toHaveCSS("background-color", "rgb(169, 182, 101)");
  await expect(batches.nth(2)).toContainText("Locked: it stays");
  await page.waitForTimeout(300);
  await shot(page, info.outputPath("suggest.png"));

  await page.getByRole("button", { name: "Try again" }).click();
  await expect(batches.nth(2)).toContainText("Cilantro chicken");
  await expect(batches).toHaveCount(3);
  await expect(page.getByText("Lemon pasta")).toHaveCount(0);
  expect(library.plans.wishes.at(-1)).toEqual({
    locked: [{ recipe_id: 1, multiplier: 2 }, { recipe_id: 3, multiplier: 1 }],
    prefer_favourites: false,
    turned_down: [2],
  });
  await page.getByRole("button", { name: "Prefer favourites" }).click();
  await expect.poll(() => library.plans.wishes.at(-1)?.prefer_favourites).toBe(true);
  expect(library.plans.weeks.get(WEEK)).toEqual(planned);

  await page.getByRole("button", { name: "Use this week" }).click();
  await expect(page).toHaveURL("/plan");
  await expect(page.getByText("16 of 14 meals covered")).toBeVisible();
  await expect(page.getByRole("group", { name: "Batches of Turkey chilli" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Suggested week" })).toHaveCount(0);
  await shot(page, info.outputPath("plan-used.png"));
});
