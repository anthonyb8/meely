// ANB-194: the Import screen follows an import as it reads and lists what it
// found; a found recipe is checked beside its page's text, its unlinked
// lines linked or created first, then accepted into the library or discarded.
import { expect, test } from "@playwright/test";
import type { Import } from "../src/lib/imports";
import { shot } from "./fixtures";
import { ingredient, Library, png } from "./library";

const PAGE = "Harissa Traybake\nServes 4\n560 kcal 48g P\n\nIngredients\nz\n500g chicken breasts\nz\n1 tbsp harissa paste\n\nBake for 25 minutes.";

function reading(change: Partial<Import> = {}): Import {
  return {
    id: 1,
    file_name: "Made Up.pdf",
    status: "reading",
    failure: null,
    pages_done: 64,
    pages_total: 104,
    input_tokens: 182_400,
    output_tokens: 41_900,
    pages_missed: [],
    ...change,
  };
}

function kitchen(): Library {
  const library = new Library();
  library.photos.set("tray.jpg", png(400, 300));
  library.ingredients.seed({ name: "Chicken Breast", section_id: 1, aliases: ["chicken breasts"] });
  library.imports = [reading()];
  library.seed({ title: "Bean bowls" });
  const tray = library.seed({
    title: "Harissa traybake",
    groups: [{ name: "", ingredients: [ingredient(500, "g", "chicken breasts"), ingredient(1, "tbsp", "harissa paste")] }],
  });
  tray.photo = { file: "tray.jpg", width: 400, height: 300 };
  library.waiting.set(tray.id, { page: 18, text: PAGE, duplicateOf: null });
  const bowls = library.seed({ title: "Bean bowl", groups: [{ name: "", ingredients: [ingredient(500, "g", "chicken breasts")] }] });
  library.waiting.set(bowls.id, { page: 22, text: "Bean bowl", duplicateOf: "Bean bowls" });
  return library;
}

test("an import's progress shows, and a found recipe is checked and accepted", async ({ page }, info) => {
  const library = kitchen();
  await library.serve(page);
  await page.goto("/");
  // What waits is not in the library yet.
  await expect(page.getByRole("list").getByRole("link")).toHaveCount(1);
  await page.getByRole("button", { name: "More" }).click();
  await expect(page.getByRole("link", { name: "Import" })).toContainText("2 to review");
  await page.getByRole("link", { name: "Import" }).click();

  await expect(page.getByText("Page 64 of 104 · 182,400 tokens in, 41,900 out")).toBeVisible();
  // It follows along without being touched.
  library.imports = [reading({ pages_done: 80 })];
  await expect(page.getByText("Page 80 of 104")).toBeVisible();
  await expect(page.getByRole("link", { name: "Bean bowl Page 22" })).toContainText("likely duplicate");
  await expect(page.getByRole("link", { name: "Harissa traybake" })).toContainText("1 not linked");
  await shot(page, info.outputPath("import.png"));

  await page.getByRole("link", { name: "Harissa traybake" }).click();
  await expect(page.getByRole("heading", { name: "Review 1 of 2" })).toBeVisible();
  const text = page.getByRole("region", { name: "The book's page" });
  await expect(text).toContainText("Made Up, page 18");
  await expect(text).toContainText("• 500g chicken breasts");
  const accept = page.getByRole("button", { name: "Accept" });
  await expect(page.getByText("Link or create 1 ingredient before accepting.")).toBeVisible();
  await expect(accept).toBeDisabled();
  await shot(page, info.outputPath("review.png"));

  await page.getByLabel("Title").fill("Harissa chicken traybake");
  await page.getByRole("button", { name: "Create harissa paste" }).click();
  await page.getByRole("dialog").getByLabel("Store section").selectOption("Pantry");
  await page.getByRole("dialog").getByRole("button", { name: "Create" }).click();
  await accept.click();

  // Accepting moves on to the next recipe that waits.
  await expect(page.getByRole("heading", { name: "Review 1 of 1" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Review 1 of 2" })).toHaveCount(0);
  await expect(page.getByText("It looks the same as Bean bowls.")).toBeVisible();
  await page.getByRole("button", { name: "Discard" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Discard" }).click();
  await expect(page).toHaveURL("/import");
  await expect(page.getByText("No recipes are waiting to be checked.")).toBeVisible();

  await page.goto("/");
  await expect(page.getByRole("list").getByRole("link")).toHaveCount(2);
  await expect(page.getByText("Harissa chicken traybake")).toBeVisible();
});

test("the page stays beside the form on a wide screen", async ({ page }, info) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  const library = kitchen();
  await library.serve(page);
  await page.goto("/import/2");
  const text = page.getByRole("region", { name: "The book's page" });
  await expect(page.getByText("Not linked")).toBeVisible();
  await page.waitForTimeout(400);
  await shot(page, info.outputPath("review-wide.png"));
  await page.getByRole("button", { name: "Accept" }).scrollIntoViewIfNeeded();
  await expect(text).toBeInViewport();
});

test("no imports, a stopped one and a page that could not be read each say what to do", async ({ page }, info) => {
  const library = new Library();
  await library.serve(page);
  await page.goto("/import");
  await expect(page.getByText("meely import cookbook.pdf")).toBeVisible();
  await shot(page, info.outputPath("import-empty.png"));

  library.imports = [
    reading({ status: "stopped", failure: "Claude could not be reached", pages_missed: [24] }),
  ];
  await page.reload();
  await expect(page.getByText("Claude could not be reached")).toBeVisible();
  await expect(page.getByText("Run the same command again to carry on from page 65.")).toBeVisible();
  await expect(page.getByText("Page 24 could not be read.")).toBeVisible();
  await shot(page, info.outputPath("import-stopped.png"));
});

test("what was changed on a waiting recipe is still there after leaving it", async ({ page }) => {
  const library = kitchen();
  await library.serve(page);
  const title = page.getByLabel("Title");
  await page.goto("/import");
  await page.getByRole("link", { name: "Harissa traybake" }).click();
  await title.fill("Changed, then Next");
  await page.getByRole("button", { name: "Next recipe" }).click();
  await expect(page.getByRole("heading", { name: "Review 1 of 2" })).toHaveCount(0);
  await expect(title).toHaveValue("Bean bowl");
  await title.fill("Changed, then Back");
  await page.getByRole("button", { name: "Back" }).last().click();
  await expect(page).toHaveURL("/import");
  await expect(title).toHaveCount(0);
  await page.getByRole("link", { name: "Changed, then Next" }).click();
  await title.fill("Changed, then the phone's own back");
  await page.goBack();
  await expect(page.getByRole("link", { name: "Changed, then Back" })).toBeVisible();
  await expect.poll(() => library.recipes.get(2)?.title).toBe("Changed, then the phone's own back");

  // A change that cannot be kept holds the recipe on screen and says why.
  await expect(title).toHaveCount(0);
  await page.getByRole("link", { name: "Changed, then Back" }).click();
  await title.fill("");
  await page.getByRole("button", { name: "Next recipe" }).click();
  await expect(page.getByRole("alert")).toHaveText("A recipe needs a title. Nothing was saved.");
  expect(library.waiting.size).toBe(2);

  // Accepting keeps the recipe once, in the library, and not again on the way out.
  await title.fill("Accepted bowl");
  let saves = 0;
  page.on("request", (request) => (saves += Number(request.method() === "PUT")));
  await page.getByRole("button", { name: "Accept" }).click();
  await expect(page.getByRole("heading", { name: "Review 1 of 1" })).toBeVisible();
  expect(library.recipes.get(3)?.title).toBe("Accepted bowl");
  expect(saves).toBe(0);
});

test("changes a back gesture could not keep are held, and said to be", async ({ page }) => {
  const library = kitchen();
  await library.serve(page);
  const title = page.getByLabel("Title");
  const alert = page.getByRole("alert");
  await page.goto("/import");

  // Refused by the server.
  await page.getByRole("link", { name: "Harissa traybake" }).click();
  await title.fill("");
  await page.getByLabel("Description").fill("Typed at length");
  await page.goBack();
  await expect(alert).toContainText("Your changes to Harissa traybake are not saved yet. A recipe needs a title.");
  await expect(title).toHaveCount(0);
  await page.getByRole("link", { name: "Harissa traybake" }).click();
  await expect(title).toHaveValue("");
  await expect(page.getByLabel("Description")).toHaveValue("Typed at length");
  await title.fill("Harissa tray");
  await page.getByRole("button", { name: "Back" }).last().click();
  await expect(page.getByRole("link", { name: "Harissa tray" })).toBeVisible();
  await expect(alert).toHaveCount(0);
  expect(library.recipes.get(2)?.description).toBe("Typed at length");

  // Never reached the server.
  await expect(title).toHaveCount(0);
  await page.getByRole("link", { name: "Bean bowl" }).click();
  await title.fill("Bean bowl, offline");
  await page.route("**/api/recipes/3", (route) => route.abort());
  await page.goBack();
  await expect(alert).toContainText("Your changes to Bean bowl are not saved yet. Can't reach meely.");
  await page.unroute("**/api/recipes/3");
  await expect(title).toHaveCount(0);
  await page.getByRole("link", { name: "Bean bowl" }).click();
  await expect(title).toHaveValue("Bean bowl, offline");
  await page.getByRole("button", { name: "Accept" }).click();
  await expect(page.getByRole("heading", { name: "Review 1 of 1" })).toBeVisible();
  expect(library.recipes.get(3)?.title).toBe("Bean bowl, offline");
  await page.getByRole("button", { name: "Back" }).last().click();
  await expect(alert).toHaveCount(0);
});

test("a photo that is refused does not say the words were", async ({ page }) => {
  const library = kitchen();
  library.failPhotos = 1;
  await library.serve(page);
  await page.goto("/import/2");
  await page.getByLabel("Title").fill("Harissa tray");
  await page.locator('input[type="file"]').setInputFiles({ name: "p.png", mimeType: "image/png", buffer: png(40, 30) });
  await expect(page.locator('img[src^="blob:"]')).toBeVisible();
  await page.getByRole("button", { name: "Next recipe" }).click();
  await expect(page.getByRole("alert")).toHaveText("meely could not keep that photo. The rest is saved.");
  expect(library.recipes.get(2)?.title).toBe("Harissa tray");
});

for (const way of ["the arrow", "the phone's own back"]) {
  test(`putting a held change back as it was lets go of it, leaving by ${way}`, async ({ page }) => {
    const library = kitchen();
    const recipe = library.recipes.get(2);
    if (recipe) recipe.tags = ["chicken", "rice"];
    await library.serve(page);
    const title = page.getByLabel("Title");
    const alert = page.getByRole("alert");
    await page.goto("/import");
    await page.getByRole("link", { name: "Harissa traybake" }).click();
    await title.fill("");
    await page.goBack();
    await expect(alert).toContainText("Your changes to Harissa traybake are not saved yet.");

    await expect(title).toHaveCount(0);
    await page.getByRole("link", { name: "Harissa traybake" }).click();
    await expect(title).toHaveValue("");
    await expect(page.getByLabel("Tags")).toHaveValue("chicken, rice");
    await title.fill("Harissa traybake");
    if (way === "the arrow") await page.getByRole("button", { name: "Back" }).last().click();
    else await page.goBack();
    await expect(title).toHaveCount(0);
    await expect(alert).toHaveCount(0);
    await page.getByRole("link", { name: "Harissa traybake" }).click();
    await expect(title).toHaveValue("Harissa traybake");
  });
}
