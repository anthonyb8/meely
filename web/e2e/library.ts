import { deflateSync, crc32 } from "node:zlib";
import type { Page, Request, Route } from "@playwright/test";
import { Ingredients } from "./catalogue";
import { Plans } from "./plans";
import type { Goals } from "../src/lib/goals";
import type { Import, Review, WaitingRecipe } from "../src/lib/imports";
import type { Stock } from "../src/lib/pantry";
import type { Recipe, RecipeDraft, RecipeSummary } from "../src/lib/api";

/**
 * Stands in for meely serve in a journey: it keeps recipes and photos for the
 * test's one page and answers the app's API the way meely serve does. Its
 * cleaning is only what the screens rely on; meely serve's own rules are
 * tested in Rust.
 */
export class Library {
  readonly recipes = new Map<number, Recipe>();
  readonly ingredients = new Ingredients(this.recipes);
  readonly photos = new Map<string, Buffer>();
  goals: Goals = { calories: null, protein_g: null, meals_per_day: 2 };
  /** What is at home, by ingredient. */
  readonly pantry = new Map<number, Stock>();
  readonly plans = new Plans(this);
  imports: Import[] = [];
  /** The page each waiting recipe was read from, by the recipe's id; the rest
   *  are in the library. */
  readonly waiting = new Map<number, { page: number; text: string; duplicateOf: string | null }>();
  /** How many photo uploads to answer with an error before taking one. */
  failPhotos = 0;
  private next = 1;

  /** A recipe kept before the journey starts, made up from `change`. */
  seed(change: Partial<RecipeDraft>): Recipe {
    return this.keep(this.next++, { ...made(), ...change });
  }

  async serve(page: Page) {
    await page.route(
      (url) => url.pathname.startsWith("/api/") || url.pathname.startsWith("/photos/"),
      (route) => this.answer(route),
    );
  }

  private async answer(route: Route) {
    const request = route.request();
    const path = new URL(request.url()).pathname;
    const method = request.method();
    const one = /^\/api\/recipes\/(\d+)(\/photos)?$/.exec(path);
    const recipe = one ? this.recipes.get(Number(one[1])) : undefined;

    if (path.startsWith("/api/ingredients")) {
      return this.ingredients.answer(route, path.slice("/api/ingredients".length), method);
    }
    if (path === "/api/goals") {
      if (method === "PUT") this.goals = request.postDataJSON() as Goals;
      return route.fulfill({ json: this.goals });
    }
    if (path.startsWith("/api/pantry")) {
      const id = Number(path.split("/")[3]);
      if (method === "PUT") this.pantry.set(id, request.postDataJSON() as Stock);
      if (method === "DELETE") this.pantry.delete(id);
      return route.fulfill({ json: [...this.pantry].map(([ingredient_id, stock]) => ({ ingredient_id, ...stock })) });
    }
    if (path.startsWith("/api/plans/")) return this.plans.answer(route, path.slice("/api/plans/".length), method);
    if (path === "/api/imports") return route.fulfill({ json: { imports: this.imports, waiting: this.queue() } });
    const waits = /^\/api\/imports\/waiting\/(\d+)(\/accept)?$/.exec(path);
    if (waits) {
      const id = Number(waits[1]);
      const from = this.waiting.get(id);
      const recipe = this.recipes.get(id);
      if (!from || !recipe) return refuse(route, 404, "That recipe is no longer waiting to be checked.");
      if (waits[2]) {
        this.waiting.delete(id);
        return route.fulfill({ json: this.keep(id, drafted(request), recipe) });
      }
      const review: Review = { recipe, book: "Made Up", page: from.page, page_text: from.text, duplicate_of: from.duplicateOf };
      return route.fulfill({ json: review });
    }
    if (path.startsWith("/photos/")) {
      const bytes = this.photos.get(path.slice("/photos/".length));
      if (!bytes) return refuse(route, 404, "There is no such photo.");
      return route.fulfill({ body: bytes, contentType: "image/jpeg" });
    }
    if (path === "/api/recipes" && method === "GET") {
      return route.fulfill({ json: this.list() });
    }
    if (path === "/api/recipes" && method === "POST") {
      const draft = drafted(request);
      if (!draft.title.trim()) return refuse(route, 400, "A recipe needs a title.", "title");
      return route.fulfill({ status: 201, json: this.keep(this.next++, draft) });
    }
    if (!one || !recipe) return refuse(route, 404, "There is no such recipe.");
    const id = recipe.id;
    if (one[2] && method === "POST") {
      if (this.failPhotos > 0) {
        this.failPhotos--;
        return refuse(route, 500, "meely could not keep that photo.");
      }
      const bytes = request.postDataBuffer() ?? Buffer.alloc(0);
      const file = `${"0".repeat(60)}${String(this.photos.size).padStart(4, "0")}.jpg`;
      this.photos.set(file, bytes);
      recipe.photo = { file, width: 0, height: 0 };
      return route.fulfill({ json: recipe });
    }
    if (method === "GET") return route.fulfill({ json: { ...recipe, is_high_protein: this.isHighProtein(recipe), weeks_planned: this.plans.weeksOf(id) } });
    if (method === "PUT") {
      const draft = drafted(request);
      if (!draft.title.trim()) return refuse(route, 400, "A recipe needs a title.", "title");
      return route.fulfill({ json: this.keep(id, draft, recipe) });
    }
    if (method === "DELETE") {
      this.recipes.delete(id);
      return route.fulfill({ status: 204 });
    }
    return refuse(route, 405, "That can't be done to a recipe.");
  }

  private keep(id: number, draft: RecipeDraft, was?: Recipe): Recipe {
    const recipe: Recipe = {
      ...draft,
      id,
      title: draft.title.trim(),
      servings: draft.servings ?? 1,
      tags: [...new Set(draft.tags.map((t) => t.trim().toLowerCase()).filter(Boolean))],
      groups: draft.groups
        .map((g) => ({ ...g, ingredients: g.ingredients.filter((i) => i.name.trim()) }))
        .filter((g) => g.ingredients.length > 0),
      steps: draft.steps.map((s) => s.trim()).filter(Boolean),
      tips: draft.tips.filter((t) => t.text.trim()),
      videos: draft.videos.filter((v) => v.url.trim()).map((v) => ({ platform: "youtube", url: v.url.trim() })),
      is_high_protein: false,
      weeks_planned: 0,
      photo: was?.photo ?? null,
      created_at: was?.created_at ?? 1_765_700_000,
      updated_at: 1_765_700_000,
    };
    this.recipes.set(id, recipe);
    return recipe;
  }

  private isHighProtein(r: Recipe): boolean {
    const goal = this.goals.protein_g;
    return goal !== null && r.protein_g !== null && r.protein_g * this.goals.meals_per_day >= goal;
  }

  private queue(): WaitingRecipe[] {
    return [...this.waiting].flatMap(([id, from]) => {
      const recipe = this.recipes.get(id);
      if (!recipe) return [];
      const lines = recipe.groups.flatMap((g) => g.ingredients);
      return {
        id,
        title: recipe.title,
        photo: recipe.photo?.file ?? null,
        book: "Made Up",
        page: from.page,
        unlinked: lines.filter((line) => !this.ingredients.link(line)).length,
        duplicate_of: from.duplicateOf,
      };
    });
  }

  private list(): RecipeSummary[] {
    return [...this.recipes.values()]
      .filter((r) => !this.waiting.has(r.id))
      .sort((a, b) => Number(b.favourite) - Number(a.favourite) || a.title.localeCompare(b.title))
      .map((r) => ({
        id: r.id,
        title: r.title,
        servings: r.servings,
        servings_max: r.servings_max,
        serving_label: r.serving_label,
        protein_g: r.protein_g,
        is_high_protein: this.isHighProtein(r),
        favourite: r.favourite,
        tags: r.tags,
        photo: r.photo?.file ?? null,
        ingredients: r.groups.flatMap((g) => g.ingredients.map((i) => i.name)),
      }));
  }
}

function drafted(request: Request): RecipeDraft {
  return request.postDataJSON() as RecipeDraft;
}

export function refuse(route: Route, status: number, error: string, field?: string) {
  return route.fulfill({ status, json: { error, field } });
}

/** A made-up recipe, never one from a real cookbook. */
function made(): RecipeDraft {
  return {
    title: "Lemon chicken rice",
    description: "",
    servings: 4,
    servings_max: null,
    serving_label: null,
    calories: 540,
    protein_g: 42,
    carbs_g: 55,
    fat_g: 14,
    favourite: false,
    tags: ["chicken"],
    groups: [
      {
        name: "",
        ingredients: [
          ingredient(600, "g", "chicken thighs"),
          ingredient(300, "g", "basmati rice"),
          ingredient(1, "", "lemon"),
        ],
      },
    ],
    steps: ["Brown the chicken.", "Simmer with the rice and lemon."],
    tips: [],
    videos: [],
  };
}

export function ingredient(quantity: number | null, unit: string, name: string) {
  return { quantity, quantity_max: null, unit, name, preparation: "", note: "", optional: false, source_text: "" };
}

/** A PNG `width` by `height` pixels of one colour, as a phone's camera roll
 *  would hand the app a large photo. */
export function png(width: number, height: number): Buffer {
  const chunk = (type: string, data: Buffer) => {
    const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
    const out = Buffer.alloc(body.length + 8);
    out.writeUInt32BE(data.length, 0);
    body.copy(out, 4);
    out.writeUInt32BE(crc32(body), body.length + 4);
    return out;
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 2, 0, 0, 0], 8);
  const row = Buffer.alloc(1 + width * 3);
  for (let x = 0; x < width; x++) row.set([215, 153, 33], 1 + x * 3);
  const rows = Buffer.concat(Array.from({ length: height }, () => row));
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(rows)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}
