// ANB-192: a recipe added on the phone, with a photo taken on it, is kept and
// shows on its own page and in the Library; the Library narrows by a word or a
// tag; an edit or a favourite shows wherever the recipe does; a delete asks
// first; and a save or photo that fails says why and loses nothing typed.
import { expect, test, type Page } from "@playwright/test";
import { shot } from "./fixtures";
import { ingredient, Library, png } from "./library";

function cards(page: Page) {
  return page.getByRole("list").getByRole("link");
}

function cover(page: Page) {
  // The cover is decoration (alt=""), so it has no role to find it by.
  return page.locator('img[src^="/photos/"]').first();
}

async function addPhoto(page: Page) {
  await page.locator('input[type="file"]').setInputFiles({
    name: "IMG_0001.png",
    mimeType: "image/png",
    buffer: png(2400, 1800),
  });
  await expect(page.getByText("Change the photo")).toBeVisible();
}

test("a recipe added with a photo shows on its page and in the Library", async ({ page }, info) => {
  const library = new Library();
  await library.serve(page);
  await page.goto("/");
  await expect(page.getByText("No recipes yet")).toBeVisible();

  await page.getByRole("link", { name: "Add" }).click();
  await expect(page).toHaveURL("/recipes/new");
  await expect(page.getByRole("heading", { name: "New recipe" })).toBeVisible();
  await addPhoto(page);
  await page.getByLabel("Servings").fill("4");
  await page.getByLabel("Tags, separated by commas").fill("Beef, quick");
  await page.getByLabel("Quantity").fill("500");
  await page.getByLabel("Unit").fill("g");
  await page.getByLabel("Ingredient", { exact: true }).fill("beef mince");
  await page.getByRole("textbox", { name: "Step 1" }).fill("Brown the mince.");

  // Saved with no title: refused, said why, and nothing kept.
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByRole("alert")).toHaveText("A recipe needs a title. Nothing was saved.");
  expect(library.recipes.size).toBe(0);
  await shot(page, info.outputPath("form-refused.png"));

  await page.getByLabel("Title").fill("Beef chilli bowls");
  await shot(page, info.outputPath("form-filled.png"), { fullPage: true });
  await page.getByRole("button", { name: "Save", exact: true }).click();

  await expect(page).toHaveURL(/\/recipes\/\d+$/);
  await expect(page.getByRole("heading", { name: "Beef chilli bowls" })).toBeVisible();
  await expect(page.getByText("beef mince")).toBeVisible();
  await expect(page.getByText("Brown the mince.")).toBeVisible();
  await expect(page.getByRole("alert")).toHaveCount(0);
  // The form slides away once the recipe is saved, rather than staying over it.
  await expect(page.getByRole("heading", { name: "New recipe" })).toHaveCount(0);
  // The 2400 by 1800 photo arrives shrunk to 1600 on its longest side.
  await expect(cover(page)).toHaveJSProperty("naturalWidth", 1600);
  await expect(cover(page)).toHaveJSProperty("naturalHeight", 1200);
  await shot(page, info.outputPath("recipe.png"));

  await page.getByRole("link", { name: "Back to Library" }).click();
  await expect(page).toHaveURL("/");
  await expect(cards(page)).toHaveCount(1);
  await expect(cards(page).first()).toContainText("Beef chilli bowls");
  await expect(cards(page).first()).toContainText("4 servings");
  await expect(cards(page).first().locator('img[src^="/photos/"]')).toHaveJSProperty("naturalWidth", 1600);
  await shot(page, info.outputPath("library-one.png"));
});

test("a word or a tag narrows the Library, with favourites first", async ({ page }, info) => {
  const library = new Library();
  library.seed({ title: "Turkey meatballs", tags: ["turkey"], groups: [{ name: "", ingredients: [ingredient(500, "g", "turkey mince")] }] });
  library.seed({ title: "Lemon chicken rice", favourite: true });
  library.seed({ title: "Chicken burrito bowls", tags: ["chicken", "spicy"], protein_g: null });
  await library.serve(page);
  await page.goto("/");

  await expect(cards(page)).toHaveCount(3);
  await expect(cards(page).nth(0)).toContainText("Lemon chicken rice");
  await expect(cards(page).nth(0).getByRole("img", { name: "Favourite" })).toBeVisible();
  await expect(cards(page).nth(1)).toContainText("Chicken burrito bowls");
  await expect(cards(page).nth(2)).toContainText("Turkey meatballs");
  await shot(page, info.outputPath("library.png"));

  const search = page.getByRole("searchbox", { name: "Search recipes" });
  // An ingredient finds a recipe whose title does not name it.
  await search.fill("basmati");
  await expect(cards(page)).toHaveCount(2);
  await search.fill("MINCE");
  await expect(cards(page)).toHaveCount(1);
  await expect(cards(page).first()).toContainText("Turkey meatballs");
  await search.fill("");

  const tags = page.getByRole("group", { name: "Tags" });
  await tags.getByRole("button", { name: "spicy" }).click();
  await expect(tags.getByRole("button", { name: "spicy" })).toHaveAttribute("aria-pressed", "true");
  await expect(cards(page)).toHaveCount(1);
  await expect(cards(page).first()).toContainText("Chicken burrito bowls");

  // A word and a tag together that match nothing say so.
  await search.fill("turkey");
  await expect(cards(page)).toHaveCount(0);
  await expect(page.getByText("No recipes match. Try another word or tag.")).toBeVisible();
  await shot(page, info.outputPath("library-no-match.png"));

  await tags.getByRole("button", { name: "spicy" }).click();
  await expect(cards(page)).toHaveCount(1);
  await expect(cards(page).first()).toContainText("Turkey meatballs");
});

test("an edit and a favourite show on the recipe and its card", async ({ page }, info) => {
  const library = new Library();
  const recipe = library.seed({});
  await library.serve(page);
  await page.goto("/");

  await cards(page).first().click();
  await expect(page).toHaveURL(`/recipes/${recipe.id}`);
  const star = page.getByRole("button", { name: "Favourite" });
  await expect(star).toHaveAttribute("aria-pressed", "false");
  await star.click();
  await expect(star).toHaveAttribute("aria-pressed", "true");
  expect(library.recipes.get(recipe.id)?.favourite).toBe(true);

  await page.getByRole("link", { name: "Edit" }).click();
  await expect(page.getByRole("heading", { name: "Edit recipe" })).toBeVisible();
  await expect(page.getByLabel("Title")).toHaveValue("Lemon chicken rice");
  await page.getByLabel("Title").fill("Lemon garlic chicken rice");
  await page.getByRole("button", { name: "+ Add ingredient" }).click();
  await page.getByLabel("Ingredient", { exact: true }).last().fill("garlic cloves");
  await page.getByLabel("Quantity").last().fill("3");
  await shot(page, info.outputPath("edit.png"), { fullPage: true });
  await page.getByRole("button", { name: "Save", exact: true }).click();

  await expect(page).toHaveURL(`/recipes/${recipe.id}`);
  await expect(page.getByRole("heading", { name: "Lemon garlic chicken rice" })).toBeVisible();
  await expect(page.getByText("garlic cloves")).toBeVisible();
  // The edit form has no star, and saving it keeps the favourite.
  await expect(star).toHaveAttribute("aria-pressed", "true");
  await shot(page, info.outputPath("recipe-edited.png"));

  await page.getByRole("link", { name: "Back to Library" }).click();
  await expect(cards(page).first()).toContainText("Lemon garlic chicken rice");
  await expect(cards(page).first().getByRole("img", { name: "Favourite" })).toBeVisible();
});

test("a delete asks first, and Keep it keeps the recipe", async ({ page }, info) => {
  const library = new Library();
  const recipe = library.seed({});
  await library.serve(page);
  await page.goto(`/recipes/${recipe.id}`);

  await page.getByRole("button", { name: "Delete recipe" }).click();
  const sheet = page.getByRole("dialog", { name: "Delete this recipe?" });
  await expect(sheet).toBeVisible();
  await expect(sheet.getByRole("button", { name: "Keep it" })).toBeFocused();
  await shot(page, info.outputPath("delete-sheet.png"));
  await sheet.getByRole("button", { name: "Keep it" }).click();
  await expect(sheet).toBeHidden();
  expect(library.recipes.has(recipe.id)).toBe(true);

  await page.getByRole("button", { name: "Delete recipe" }).click();
  await sheet.getByRole("button", { name: "Delete", exact: true }).click();
  await expect(page).toHaveURL("/");
  await expect(page.getByText("No recipes yet")).toBeVisible();
  expect(library.recipes.has(recipe.id)).toBe(false);
});

test("a photo that does not upload can be sent again from the saved recipe", async ({ page }, info) => {
  const library = new Library();
  library.failPhotos = 1;
  await library.serve(page);
  await page.goto("/recipes/new");

  await addPhoto(page);
  await page.getByLabel("Title").fill("Overnight oats");
  await page.getByLabel("Servings").fill("2");
  await page.getByLabel("Ingredient", { exact: true }).fill("rolled oats");
  await page.getByRole("button", { name: "Save", exact: true }).click();

  await expect(page.getByRole("heading", { name: "Overnight oats" })).toBeVisible();
  const alert = page.getByRole("alert");
  await expect(alert).toContainText(
    "The recipe is saved, but its photo did not upload: meely could not keep that photo.",
  );
  await expect(cover(page)).toHaveCount(0);
  await shot(page, info.outputPath("photo-failed.png"));

  await alert.getByRole("button", { name: "Try the photo again" }).click();
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect(cover(page)).toHaveJSProperty("naturalWidth", 1600);
  await shot(page, info.outputPath("photo-sent.png"));
});
