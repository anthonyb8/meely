// ANB-193: a recipe's line shows what it links to in the catalogue, and one
// that links to nothing is linked or created from the form; an ingredient's
// names, conversions and packages are kept; and merging two moves every
// recipe that used either to the one that stays.
import { expect, test } from "@playwright/test";
import { shot } from "./fixtures";
import { ingredient, Library } from "./library";

test("merging Coriander into Cilantro moves its recipes and keeps its name", async ({ page }, info) => {
  const library = new Library();
  library.seed({ title: "Green rice", groups: [{ name: "", ingredients: [ingredient(10, "g", "coriander")] }] });
  library.seed({ title: "Lime chicken", groups: [{ name: "", ingredients: [ingredient(5, "g", "cilantro")] }] });
  library.ingredients.seed({ name: "Cilantro", packages: [{ label: "1 bunch", base_amount: 30 }] });
  library.ingredients.seed({ name: "Coriander" });
  library.ingredients.seed({ name: "Chicken Breast", section_id: 1, aliases: ["Chicken Breasts"] });
  await library.serve(page);

  await page.goto("/");
  await page.getByRole("button", { name: "More" }).click();
  await shot(page, info.outputPath("more.png"));
  await page.getByRole("link", { name: "Catalogue" }).click();
  await expect(page.getByRole("heading", { name: "Meats" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Chicken Breast also chicken breasts" })).toBeVisible();
  await shot(page, info.outputPath("catalogue.png"));

  await page.getByRole("searchbox", { name: "Search names" }).fill("corian");
  await expect(page.getByRole("heading", { name: "Meats" })).toHaveCount(0);
  await page.getByRole("link", { name: "Coriander" }).click();
  await expect(page.getByText("Used in 1 recipe")).toBeVisible();
  await page.getByRole("button", { name: "Merge into another" }).click();

  const sheet = page.getByRole("dialog", { name: "Merge Coriander into" });
  await expect(sheet.getByRole("button", { name: "Merge" })).toBeDisabled();
  await sheet.getByRole("searchbox").fill("cil");
  await sheet.getByRole("button", { name: "Cilantro" }).click();
  await expect(sheet).toContainText("The recipe that uses Coriander will use Cilantro");
  await shot(page, info.outputPath("merge.png"));
  await sheet.getByRole("button", { name: "Merge" }).click();

  await expect(page).toHaveURL("/catalogue");
  await page.getByRole("searchbox", { name: "Search names" }).fill("");
  await page.getByRole("link", { name: "Cilantro also coriander · 1 bunch" }).click();
  await expect(page.getByText("Used in 2 recipes")).toBeVisible();
  await expect(page.getByRole("list", { name: "Other names" })).toContainText("Coriander");
});

test("an ingredient's names, conversions and packages are kept", async ({ page }, info) => {
  const library = new Library();
  const id = library.ingredients.seed({ name: "Basmati Rice", section_id: 5 });
  await library.serve(page);
  await page.goto(`/catalogue/${id}`);

  await page.getByRole("button", { name: "Add a name" }).click();
  await page.getByLabel("Another name").fill("white basmati");
  await page.keyboard.press("Enter");
  await page.getByRole("button", { name: "Add a conversion" }).click();
  await page.getByLabel("Unit 1").fill("g cooked");
  await page.getByLabel("Amount in one g cooked").fill("0.37");
  await page.getByRole("button", { name: "Add a package" }).click();
  await page.getByLabel("Package 1").fill("2 lb bag");
  await page.getByLabel("Amount in a 2 lb bag").fill("907");
  await shot(page, info.outputPath("ingredient.png"));
  await page.getByRole("button", { name: "Save" }).click();

  await expect(page).toHaveURL("/catalogue");
  expect(library.ingredients.kept.get(id)).toMatchObject({
    aliases: ["white basmati"],
    conversions: [{ unit: "g cooked", base_amount: 0.37 }],
    packages: [{ label: "2 lb bag", base_amount: 907 }],
  });
  await expect(page.getByRole("link", { name: "Basmati Rice also white basmati · 2 lb bag" })).toBeVisible();
});

test("a line that links to nothing is linked or created from the form", async ({ page }, info) => {
  const library = new Library();
  library.ingredients.seed({ name: "Garlic", conversions: [{ unit: "clove", base_amount: 5 }] });
  const recipe = library.seed({
    title: "Harissa beans",
    groups: [
      {
        name: "",
        ingredients: [
          ingredient(2, "clove", "garlic"),
          ingredient(1, "handful", "garlic"),
          ingredient(3, "clove", "fresh garlic"),
          ingredient(1, "tbsp", "harissa paste"),
        ],
      },
    ],
  });
  await library.serve(page);
  await page.goto(`/recipes/${recipe.id}/edit`);

  await expect(page.getByText("Garlic · 10 g")).toBeVisible();
  await expect(page.getByText('Garlic · no weight for "handful"')).toBeVisible();
  await expect(page.getByText("Not linked")).toHaveCount(2);
  await page.getByText("Not linked").first().scrollIntoViewIfNeeded();
  await shot(page, info.outputPath("form-links.png"));

  await page.getByRole("button", { name: "Link fresh garlic" }).click();
  const link = page.getByRole("dialog", { name: 'Link "fresh garlic" to' });
  await link.getByRole("button", { name: "Garlic" }).click();
  await link.getByRole("button", { name: "Link", exact: true }).click();
  await expect(page.getByText("Garlic · 15 g")).toBeVisible();

  await page.getByRole("button", { name: "Create harissa paste" }).click();
  const create = page.getByRole("dialog", { name: "New ingredient" });
  await expect(create.getByLabel("Name")).toHaveValue("Harissa paste");
  await create.getByLabel("Store section").selectOption("Pantry");
  await shot(page, info.outputPath("create.png"));
  await create.getByRole("button", { name: "Create" }).click();
  await expect(page.getByText('Harissa paste · no weight for "tbsp"')).toBeVisible();
  await expect(page.getByText("Not linked")).toHaveCount(0);

  // Escape closes a sheet and leaves the form as it was.
  await page.getByRole("textbox", { name: "Ingredient" }).last().fill("sumac");
  await page.getByRole("button", { name: "Link sumac" }).click();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByLabel("Title")).toHaveValue("Harissa beans");
});
