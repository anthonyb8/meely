// Changes to waiting recipes that the browser's back left before they could
// be saved, held until their recipe is opened again.
import { SvelteMap } from "svelte/reactivity";
import type { RecipeDraft } from "./api";

export interface Unkept {
  /** The recipe's title as the queue has it. */
  title: string;
  draft: RecipeDraft;
  photo: Blob | null;
  why: string;
}

/** By the recipe's id. */
export const unkept = new SvelteMap<number, Unkept>();
