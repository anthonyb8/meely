import type { Route } from "@playwright/test";
import type { Link } from "../src/lib/catalogue";
import type { Batch, Cooked, Day, Plan, Use } from "../src/lib/plan.svelte";
import { refuse, type Library } from "./library";

/** The Wednesday the planning journeys happen on; its week starts on the 21st. */
export const TODAY = new Date("2026-12-23T12:00:00");
export const WEEK = "2026-12-21";

/** The weekly plans of a `Library`, answered as meely serve does. */
export class Plans {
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
    if (action === "cooked") return route.fulfill({ json: this.cook(week) });
    if (method === "PUT") {
      this.weeks.set(week, (route.request().postDataJSON() as { batches: Batch[] }).batches);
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
