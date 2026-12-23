// The ingredient catalogue: every recipe line points at one of its
// ingredients, found by any of its names.
import { ApiError, call } from "./api";

export type BaseUnit = "g" | "ml" | "each";

export interface Section {
  id: number;
  name: string;
}

export interface Conversion {
  unit: string;
  base_amount: number | null;
}

export interface Package {
  label: string;
  base_amount: number | null;
}

export interface IngredientDraft {
  name: string;
  section_id: number;
  base_unit: BaseUnit;
  aliases: string[];
  /** What one `unit` is in the base unit, such as 1 clove = 5 g. */
  conversions: Conversion[];
  /** The sizes it is sold in. */
  packages: Package[];
}

export interface CatalogueIngredient extends IngredientDraft {
  id: number;
  /** How many recipes use it. */
  recipes: number;
}

export interface Catalogue {
  sections: Section[];
  /** In store order, then by name. */
  ingredients: CatalogueIngredient[];
}

/** What a recipe line is matched by. */
export interface Line {
  name: string;
  unit: string;
  quantity: number | null;
  quantity_max: number | null;
}

export interface Link {
  ingredient_id: number;
  name: string;
  base_unit: BaseUnit;
  /** Null when the line has no amount, or its unit cannot be converted. */
  base_amount: number | null;
}

export const fetchCatalogue = (): Promise<Catalogue> => call("GET", "/api/ingredients");

export const createIngredient = (draft: IngredientDraft): Promise<CatalogueIngredient> =>
  call("POST", "/api/ingredients", JSON.stringify(draft));

export const saveIngredient = (id: number, draft: IngredientDraft): Promise<CatalogueIngredient> =>
  call("PUT", `/api/ingredients/${id}`, JSON.stringify(draft));

export const deleteIngredient = (id: number): Promise<void> => call("DELETE", `/api/ingredients/${id}`);

export const mergeIngredient = (id: number, into: number): Promise<CatalogueIngredient> =>
  call("POST", `/api/ingredients/${id}/merge`, JSON.stringify({ into }));

/** What each line would link to if it were saved as it is, in order. */
export const matchLines = (lines: Line[]): Promise<(Link | null)[]> =>
  call("POST", "/api/ingredients/match", JSON.stringify(lines));

/** The ingredients any of whose names holds `words`. */
export function named(ingredients: CatalogueIngredient[], words: string): CatalogueIngredient[] {
  const wanted = words.trim().toLowerCase();
  return ingredients.filter((i) => [i.name, ...i.aliases].some((name) => name.toLowerCase().includes(wanted)));
}

/** The ingredients gathered under their store sections, empty ones left out. */
export function bySection<T extends { section_id: number }>(sections: Section[], items: T[]) {
  return sections
    .map((section) => ({ section, items: items.filter((i) => i.section_id === section.id) }))
    .filter((part) => part.items.length > 0);
}

/** An amount in a base unit as a shopper reads it: "185 g", "1.5 kg", "3". */
export function amountText(amount: number, unit: BaseUnit): string {
  const round = (n: number, places: number) => String(Number(n.toFixed(places)));
  if (unit === "each") return round(amount, 1);
  if (amount >= 1000) return `${round(amount / 1000, 2)} ${unit === "g" ? "kg" : "l"}`;
  return `${round(amount, amount < 10 ? 1 : 0)} ${unit}`;
}

/** Why a call failed, in words for the person. */
export function why(err: unknown, doing: string): string {
  return err instanceof ApiError ? err.message : `Something went wrong ${doing}.`;
}
