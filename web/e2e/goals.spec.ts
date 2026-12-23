// ANB-195: rough daily goals set once are kept, and a recipe whose portion
// gives its share of the day's protein is marked wherever it shows.
import { expect, test } from "@playwright/test";
import { shot } from "./fixtures";
import { Library } from "./library";

test("goals are kept, and mark the recipes that reach their share", async ({ page }, info) => {
  const library = new Library();
  library.seed({ title: "Big beef bowls", protein_g: 75 });
  library.seed({ title: "Chicken rice", protein_g: 74 });
  library.seed({ title: "Mystery stew", protein_g: null });
  await library.serve(page);
  await page.goto("/");
  await expect(page.getByRole("list").getByRole("link")).toHaveCount(3);
  await expect(page.getByText("high protein")).toHaveCount(0);

  await page.getByRole("button", { name: "More" }).click();
  await page.getByRole("link", { name: "Settings" }).click();
  await page.getByLabel("Calories a day, about").fill("2200");
  await page.getByLabel("Protein a day, about (g)").fill("150");
  await expect(page.getByText("A portion with 75 g protein or more")).toBeVisible();
  await page.getByRole("button", { name: "One more" }).click();
  await expect(page.getByText("A portion with 50 g protein or more")).toBeVisible();
  await page.getByRole("button", { name: "One fewer" }).click();
  await shot(page, info.outputPath("settings.png"));
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page).toHaveURL("/");
  expect(library.goals).toEqual({ calories: 2200, protein_g: 150, meals_per_day: 2 });

  const card = page.getByRole("link", { name: "Big beef bowls" });
  await expect(card).toContainText("high protein");
  await expect(page.getByRole("link", { name: "Chicken rice" })).not.toContainText("high protein");
  await expect(page.getByRole("heading", { name: "Settings" })).toHaveCount(0);
  await shot(page, info.outputPath("library-marked.png"));
  await page.getByRole("button", { name: "high protein" }).click();
  await expect(page.getByRole("list").getByRole("link")).toHaveCount(1);
  await card.click();
  await expect(page.getByRole("region", { name: "Per serving" })).toContainText("high protein");
  await shot(page, info.outputPath("recipe-marked.png"));

  await page.goto("/settings");
  await expect(page.getByLabel("Protein a day, about (g)")).toHaveValue("150");
});
