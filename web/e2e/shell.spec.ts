// ANB-191: opening meely on the phone shows the Library, empty until a recipe
// is added, with the four tabs one tap apart; a screen's own address opens
// that screen; and a server that cannot be reached says so, with a way to try
// again, rather than a blank page.
import { expect, test, type Page, type Route } from "@playwright/test";
import { shot } from "./fixtures";
import { Library } from "./library";

/** Answers the Library's list as meely serve does while it holds no recipes. */
async function noRecipes(route: Route) {
  await route.fulfill({ json: [] });
}

function tab(page: Page, name: string) {
  return page.getByRole("navigation", { name: "Screens" }).getByRole("link", { name });
}

test("the Library opens empty, and each tab shows its own empty screen", async ({ page }, info) => {
  await new Library().serve(page);
  await page.goto("/");

  await expect(page.getByRole("heading", { name: "Library" })).toBeVisible();
  await expect(page.getByText("No recipes yet")).toBeVisible();
  await expect(page.getByText("Recipes you add show here.")).toBeVisible();
  await expect(page.getByRole("link", { name: "Add" })).toBeVisible();
  for (const name of ["Library", "Plan", "Groceries", "Pantry"]) {
    await expect(tab(page, name)).toBeVisible();
  }
  await expect(tab(page, "Library")).toHaveAttribute("aria-current", "page");
  await shot(page, info.outputPath("library-empty.png"));

  for (const [name, path, empty] of [
    ["Plan", "/plan", "Nothing planned"],
    ["Groceries", "/groceries", "Nothing to buy yet"],
    ["Pantry", "/pantry", "Pantry is empty"],
  ] as const) {
    await tab(page, name).click();
    await expect(page).toHaveURL(path);
    await expect(page.getByRole("heading", { name })).toBeVisible();
    await expect(page.getByText(empty)).toBeVisible();
    await expect(tab(page, name)).toHaveAttribute("aria-current", "page");
    await shot(page, info.outputPath(`${name.toLowerCase()}-empty.png`));
  }

  // The phone's back gesture walks back through the tabs.
  await page.goBack();
  await expect(page.getByText("Nothing to buy yet")).toBeVisible();

  await tab(page, "Library").click();
  await page.getByRole("link", { name: "Add" }).click();
  await expect(page).toHaveURL("/recipes/new");
  await expect(page.getByRole("heading", { name: "New recipe" })).toBeVisible();
});

test("a screen's own address opens the app on it", async ({ page }, info) => {
  await page.route("**/api/recipes", noRecipes);

  await page.goto("/pantry");
  await expect(page.getByText("Pantry is empty")).toBeVisible();

  // An address the app does not know shows the Library rather than a blank page.
  await page.goto("/somewhere/else");
  await expect(page.getByText("No recipes yet")).toBeVisible();
  await expect(tab(page, "Library")).toBeVisible();
  await shot(page, info.outputPath("unknown-address.png"));
});

test("a server that cannot be reached says so, and Try again recovers", async ({ page }, info) => {
  await page.route("**/api/recipes", (route) => route.abort());
  await page.goto("/");

  await expect(page.getByRole("alert")).toHaveText("Can't reach meely. Is meely serve running?");
  await shot(page, info.outputPath("library-unreachable.png"));

  await page.unroute("**/api/recipes");
  await page.route("**/api/recipes", noRecipes);
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(page.getByText("No recipes yet")).toBeVisible();
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("a failure the server explains shows its own words", async ({ page }, info) => {
  await page.route("**/api/recipes", (route) =>
    route.fulfill({ status: 500, json: { error: "The recipe database could not be read." } }),
  );
  await page.goto("/");

  await expect(page.getByRole("alert")).toHaveText("The recipe database could not be read.");
  await expect(page.getByRole("button", { name: "Try again" })).toBeVisible();
  await shot(page, info.outputPath("library-server-error.png"));
});
