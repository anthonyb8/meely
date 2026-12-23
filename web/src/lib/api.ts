// Every call the app makes to `meely serve`, and the one shape its failures
// take, so each screen shows a failure the same way.

export interface Ingredient {
  /** Null for "to taste" and the like. */
  quantity: number | null;
  /** The top of a range, such as the 2 of "1-2 tbsp". */
  quantity_max: number | null;
  unit: string;
  name: string;
  preparation: string;
  note: string;
  optional: boolean;
  /** The line as the book or the user wrote it; the server writes it from
   *  the fields when it is sent empty. */
  source_text: string;
}

/** Ingredients under one heading; a group with no name has none. */
export interface IngredientGroup {
  name: string;
  ingredients: Ingredient[];
}

export type TipKind = "tip" | "cooking_note";

export interface Tip {
  kind: TipKind;
  text: string;
}

export type Platform = "youtube" | "tiktok" | "instagram";

export interface Video {
  platform: Platform;
  url: string;
}

export interface Photo {
  /** Served at `/photos/{file}`. */
  file: string;
  width: number;
  height: number;
}

/** One serving's macros, each null until known. */
export interface Macros {
  calories: number | null;
  protein_g: number | null;
  carbs_g: number | null;
  fat_g: number | null;
}

/** A recipe as the form sends it; the server works out each video's platform. */
export interface RecipeDraft extends Macros {
  title: string;
  description: string;
  servings: number | null;
  servings_max: number | null;
  /** What a serving is counted as, such as "burritos". */
  serving_label: string | null;
  favourite: boolean;
  tags: string[];
  groups: IngredientGroup[];
  steps: string[];
  tips: Tip[];
  videos: { url: string }[];
}

/** A kept recipe, as the recipe page shows it. */
export interface Recipe extends RecipeDraft {
  id: number;
  servings: number;
  videos: Video[];
  /** Whether a portion gives its share of the day's protein goal. */
  is_high_protein: boolean;
  /** How many weeks it is planned in. */
  weeks_planned: number;
  photo: Photo | null;
  /** Unix seconds. */
  created_at: number;
  updated_at: number;
}

/** A recipe as the Library lists it, with its ingredients' names to search. */
export interface RecipeSummary {
  id: number;
  title: string;
  servings: number;
  servings_max: number | null;
  serving_label: string | null;
  protein_g: number | null;
  is_high_protein: boolean;
  favourite: boolean;
  tags: string[];
  /** The cover photo's file, if it has one. */
  photo: string | null;
  ingredients: string[];
}

/** A call the server turned down, or one that never reached it; the message
 *  is written for the person using the app. `field` names the form field a
 *  refused recipe is wrong in, when the server says. */
export class ApiError extends Error {
  constructor(
    message: string,
    readonly field: string | null = null,
  ) {
    super(message);
  }
}

export async function call<T>(method: string, path: string, body?: BodyInit): Promise<T> {
  let response: Response;
  try {
    response = await fetch(path, { method, body, cache: "no-store" });
  } catch {
    throw new ApiError("Can't reach meely. Is meely serve running?");
  }
  if (!response.ok) {
    const answer = (await response.json().catch(() => null)) as { error?: string; field?: string } | null;
    throw new ApiError(answer?.error ?? `meely answered ${response.status}.`, answer?.field ?? null);
  }
  if (response.status === 204) return undefined as T;
  return (await response.json()) as T;
}

export function fetchRecipes(): Promise<RecipeSummary[]> {
  return call("GET", "/api/recipes");
}

export function fetchRecipe(id: number): Promise<Recipe> {
  return call("GET", `/api/recipes/${id}`);
}

export function createRecipe(draft: RecipeDraft): Promise<Recipe> {
  return call("POST", "/api/recipes", JSON.stringify(draft));
}

/** Replaces all of recipe `id` with `draft`; its photo stays. */
export function saveRecipe(id: number, draft: RecipeDraft): Promise<Recipe> {
  return call("PUT", `/api/recipes/${id}`, JSON.stringify(draft));
}

export function deleteRecipe(id: number): Promise<void> {
  return call("DELETE", `/api/recipes/${id}`);
}

/** Makes `photo` recipe `id`'s photo, in place of any it had. */
export function uploadPhoto(id: number, photo: Blob): Promise<Recipe> {
  return call("POST", `/api/recipes/${id}/photos`, photo);
}
