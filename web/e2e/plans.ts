import type { Route } from "@playwright/test";
import type { Link } from "../src/lib/catalogue";
import type { Groceries, GroceryItem, WrittenLine } from "../src/lib/groceries";
import type { Batch, Cooked, Day, Plan, Suggestion, Use, Wish } from "../src/lib/plan.svelte";
import { refuse, type Library } from "./library";

/** The Wednesday the planning journeys happen on; its week starts on the 21st. */
export const TODAY = new Date("2026-12-23T12:00:00");
export const WEEK = "2026-12-21";

/** The weekly plans of a `Library`, answered as meely serve does. */
export class Plans {
  /** What each suggestion was asked for with. */
  readonly wishes: Wish[] = [];
  readonly ticks = new Set<string>();
  readonly cooked = new Map<string, number>();
  /** How long a plan takes to read, in ms, as on a slow connection. */
  slow = 0;
  readonly weeks = new Map<string, Batch[]>();

  constructor(private readonly library: Library) {}

  weeksOf(recipe: number): number {
    return [...this.weeks.values()].filter((batches) => batches.some((b) => b.recipe_id === recipe)).length;
  }

  async answer(route: Route, path: string, method: string) {
    const [week = "", action] = path.split("/");
    if (action === "groceries") return route.fulfill({ json: this.shop(week, route, path, method) });
    if (action === "suggest") return route.fulfill({ json: this.suggest(week, route.request().postDataJSON() as Wish) });
    if (action === "cooked") return route.fulfill({ json: this.cook(week) });
    if (method === "PUT") {
      this.weeks.set(week, (route.request().postDataJSON() as { batches: Batch[] }).batches);
      this.ticks.clear();
    } else if (action === "copy") {
      const { from } = route.request().postDataJSON() as { from: string };
      const batches = [...(this.weeks.get(week) ?? [])];
      for (const b of this.weeks.get(from) ?? []) {
        const at = batches.findIndex((other) => other.recipe_id === b.recipe_id);
        const was = batches[at];
        if (was) batches[at] = { ...was, multiplier: was.multiplier + b.multiplier };
        else batches.push(b);
      }
      this.weeks.set(week, batches);
    } else if (method !== "GET") {
      return refuse(route, 404, "There is no such API.");
    }
    const plan = this.plan(week);
    if (method === "GET") await new Promise((done) => setTimeout(done, this.slow));
    return route.fulfill({ json: plan });
  }

  private uses(week: string): (Use & { link: Link | null })[] {
    return (this.weeks.get(week) ?? []).flatMap(({ recipe_id, multiplier }) => {
      const recipe = this.library.recipes.get(recipe_id);
      return (recipe?.groups ?? []).flatMap((g) => g.ingredients).map((line) => {
        const link = this.library.ingredients.link(line);
        const text = [line.quantity, line.unit, line.name].filter(Boolean).join(" ");
        const each = link?.base_amount ?? null;
        const base_amount = each === null ? null : each * multiplier;
        return { recipe_id, recipe: recipe?.title ?? "", multiplier, text, base_amount, link };
      });
    });
  }

  private shop(week: string, route: Route, path: string, method: string): Groceries {
    if (method === "PUT") {
      const { key, ticked } = route.request().postDataJSON() as { key: string; ticked: boolean };
      if (ticked) this.ticks.add(key);
      else this.ticks.delete(key);
    }
    if (path.endsWith("/put-away")) {
      for (const item of this.groceries(week).items.filter((i) => i.ticked)) {
        const bought = item.buy.reduce((sum, p) => sum + p.count * p.base_amount, 0);
        this.library.pantry.set(item.ingredient_id, { base_amount: item.in_pantry + bought, staple: false });
        this.ticks.delete(item.key);
      }
    }
    return this.groceries(week);
  }

  /** Each ingredient is bought in its first package alone. */
  private groceries(week: string): Groceries {
    const { pantry, ingredients } = this.library;
    const items = new Map<number, GroceryItem>();
    const written: WrittenLine[] = [];
    for (const { link, ...use } of this.uses(week)) {
      const had = link ? pantry.get(link.ingredient_id) : undefined;
      if (had?.staple) continue;
      if (!link || use.base_amount === null) {
        const key = `line:${use.text}`;
        written.push({ key, text: use.text, uses: [use], ticked: this.ticks.has(key) });
        continue;
      }
      const key = `ingredient:${link.ingredient_id}`;
      const { name, base_unit, ingredient_id } = link;
      const item = items.get(ingredient_id) ?? {
        key, ingredient_id, name, base_unit, section_id: ingredients.kept.get(ingredient_id)?.section_id ?? 7,
        uses: [], in_pantry: had?.base_amount ?? 0, buy: [], left: 0, ticked: this.ticks.has(key),
      };
      item.uses.push(use);
      items.set(ingredient_id, item);
    }
    for (const item of items.values()) {
      const need = item.uses.reduce((sum, u) => sum + (u.base_amount ?? 0), 0) - item.in_pantry;
      const sold = ingredients.kept.get(item.ingredient_id)?.packages[0];
      const size = sold?.base_amount ?? need;
      const count = Math.ceil(need / size);
      if (need > 0) item.buy = [{ label: sold?.label ?? null, count, base_amount: size }];
      item.left = count * size - need;
    }
    return {
      week,
      is_cooked: this.cooked.has(week),
      is_planned: (this.weeks.get(week) ?? []).length > 0,
      items: [...items.values()].filter((i) => i.buy.length > 0),
      written,
    };
  }

  /** Fills the week in the library's own order; meely's choice is tested in
   *  Rust. */
  private suggest(week: string, wish: Wish): Suggestion {
    this.wishes.push(wish);
    const was = this.weeks.get(week) ?? [];
    const batches = [...wish.locked];
    const reasons: Suggestion["reasons"] = [];
    for (const { id, title } of this.library.recipes.values()) {
      if (batches.some((b) => b.recipe_id === id) || wish.turned_down.includes(id)) continue;
      this.weeks.set(week, batches);
      const { meals_covered, meals_needed } = this.plan(week);
      if (meals_covered >= meals_needed) break;
      batches.push({ recipe_id: id, multiplier: 1 });
      reasons.push({ recipe_id: id, text: `Uses the rest of the ${title.split(" ")[0]?.toLowerCase()}` });
    }
    this.weeks.set(week, batches);
    const plan = this.plan(week);
    this.weeks.set(week, was);
    return { plan, reasons, left_g: 640 };
  }

  private cook(week: string): Cooked {
    const { pantry } = this.library;
    const cooked: Cooked = { short: [], uncounted: [] };
    for (const { link, ...use } of this.uses(week)) {
      const had = link ? pantry.get(link.ingredient_id) : undefined;
      if (had?.staple) continue;
      if (!link || use.base_amount === null) {
        cooked.uncounted.push(use);
        continue;
      }
      const left = (had?.base_amount ?? 0) - use.base_amount;
      if (left < 0) cooked.short.push({ name: link.name, base_unit: link.base_unit, by: -left });
      if (had) pantry.set(link.ingredient_id, { base_amount: Math.max(left, 0), staple: false });
    }
    this.cooked.set(week, TODAY.getTime() / 1000);
    return cooked;
  }

  plan(week: string): Plan {
    const { goals, recipes } = this.library;
    const planned = (this.weeks.get(week) ?? []).flatMap((batch) => {
      const recipe = recipes.get(batch.recipe_id);
      return recipe ? [{ batch, recipe, makes: recipe.servings * batch.multiplier }] : [];
    });
    const total = (of: "calories" | "protein_g") => planned.reduce((sum, p) => sum + p.makes * (p.recipe[of] ?? 0), 0);
    const day = (of: "calories" | "protein_g"): Day => {
      const amount = total(of) / 7;
      const goal = goals[of];
      if (goal === null) return { amount, goal, fit: null };
      const missed = of === "calories" ? Math.abs(amount - goal) / goal : (goal - amount) / goal;
      return { amount, goal, fit: missed <= 0.1 ? "good" : missed <= 0.25 ? "near" : "off" };
    };
    return {
      week,
      cooked_at: this.cooked.get(week) ?? null,
      batches: planned.map(({ batch, recipe, makes }) => ({
        ...batch,
        title: recipe.title,
        photo: recipe.photo?.file ?? null,
        servings: recipe.servings,
        servings_max: recipe.servings_max,
        serving_label: recipe.serving_label,
        makes,
      })),
      meals_covered: planned.reduce((sum, p) => sum + p.makes, 0),
      meals_needed: goals.meals_per_day * 7,
      calories: day("calories"),
      protein_g: day("protein_g"),
      uncounted: planned
        .filter((p) => p.recipe.calories === null || p.recipe.protein_g === null)
        .map((p) => p.recipe.title),
    };
  }
}
