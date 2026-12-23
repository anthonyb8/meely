// Imports from cookbooks, and the recipes they found that wait to be checked.
import { call, type Recipe, type RecipeDraft } from "./api";

export interface Import {
  id: number;
  file_name: string;
  status: "reading" | "stopped" | "done";
  /** Why it stopped. */
  failure: string | null;
  pages_done: number;
  pages_total: number;
  input_tokens: number;
  output_tokens: number;
  /** Pages with a recipe Claude could not read. */
  pages_missed: number[];
}

export interface WaitingRecipe {
  id: number;
  title: string;
  photo: string | null;
  book: string;
  page: number;
  /** How many of its lines link to nothing in the catalogue. */
  unlinked: number;
  /** The title of a recipe it looks the same as. */
  duplicate_of: string | null;
}

export interface Imports {
  imports: Import[];
  waiting: WaitingRecipe[];
}

export interface Review {
  recipe: Recipe;
  book: string;
  page: number;
  page_text: string;
  duplicate_of: string | null;
}

export const fetchImports = (): Promise<Imports> => call("GET", "/api/imports");

export const fetchReview = (id: number): Promise<Review> => call("GET", `/api/imports/waiting/${id}`);

/** Puts a waiting recipe in the library as `draft` has it. */
export const acceptRecipe = (id: number, draft: RecipeDraft): Promise<Recipe> =>
  call("POST", `/api/imports/waiting/${id}/accept`, JSON.stringify(draft));
