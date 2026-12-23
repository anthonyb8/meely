import type { Route } from "@playwright/test";
import type { Catalogue, CatalogueIngredient, IngredientDraft, Line, Link } from "../src/lib/catalogue";
import type { Recipe } from "../src/lib/api";

const SECTIONS = ["Meats", "Dairy", "Produce", "Spices & Seasonings", "Pantry", "Noodles & Pasta", "Other"];

/** Stands in for meely serve's catalogue in a journey. Matching here is only
 *  by name, any case, and by units written the same; meely's own rules are
 *  tested in Rust. */
export class Ingredients {
  readonly kept = new Map<number, IngredientDraft>();
  private next = 1;

  constructor(private readonly recipes: Map<number, Recipe>) {}

  seed(change: Partial<IngredientDraft> & { name: string }): number {
    const id = this.next++;
    this.kept.set(id, { section_id: 3, base_unit: "g", aliases: [], conversions: [], packages: [], ...change });
    return id;
  }

  link(line: Line): Link | null {
    const wanted = line.name.trim().toLowerCase();
    for (const [id, i] of this.kept) {
      if (![i.name, ...i.aliases].some((name) => name.trim().toLowerCase() === wanted)) continue;
      const each = line.unit === i.base_unit ? 1 : i.conversions.find((c) => c.unit === line.unit)?.base_amount;
      const amount = line.quantity !== null && each ? line.quantity * each : null;
      return { ingredient_id: id, name: i.name, base_unit: i.base_unit, base_amount: amount };
    }
    return null;
  }

  private entry(id: number): CatalogueIngredient {
    const draft = this.kept.get(id);
    if (!draft) throw new Error(`no ingredient ${id}`);
    const uses = [...this.recipes.values()].filter((r) =>
      r.groups.some((g) => g.ingredients.some((line) => this.link(line)?.ingredient_id === id)),
    );
    return { ...draft, id, recipes: uses.length };
  }

  async answer(route: Route, path: string, method: string) {
    if (path === "/match") {
      const lines = route.request().postDataJSON() as Line[];
      return route.fulfill({ json: lines.map((line) => this.link(line)) });
    }
    if (path === "" && method === "GET") {
      const catalogue: Catalogue = {
        sections: SECTIONS.map((name, n) => ({ id: n + 1, name })),
        ingredients: [...this.kept.keys()].map((id) => this.entry(id)).sort((a, b) => a.name.localeCompare(b.name)),
      };
      return route.fulfill({ json: catalogue });
    }
    if (path === "") return route.fulfill({ status: 201, json: this.entry(this.seed(route.request().postDataJSON())) });

    const [, first, tail] = path.split("/");
    const id = Number(first);
    const was = this.kept.get(id);
    if (!was) return route.fulfill({ status: 404, json: { error: "That ingredient is gone; it may have been merged." } });
    if (tail === "merge") {
      const { into } = route.request().postDataJSON() as { into: number };
      this.kept.get(into)?.aliases.push(was.name, ...was.aliases);
      this.kept.delete(id);
      return route.fulfill({ json: this.entry(into) });
    }
    if (method === "DELETE") {
      this.kept.delete(id);
      return route.fulfill({ status: 204 });
    }
    this.kept.set(id, route.request().postDataJSON() as IngredientDraft);
    return route.fulfill({ json: this.entry(id) });
  }
}
