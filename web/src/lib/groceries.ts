// A week's shopping list.
import { call } from "./api";
import { amountText, type BaseUnit } from "./catalogue";
import type { Use } from "./plan.svelte";

/** So many of one package, or an amount as it is when none is known. */
export interface Pick {
  label: string | null;
  count: number;
  base_amount: number;
}

export interface GroceryItem {
  key: string;
  ingredient_id: number;
  name: string;
  section_id: number;
  base_unit: BaseUnit;
  uses: Use[];
  in_pantry: number;
  buy: Pick[];
  /** What is left of it once the week is cooked. */
  left: number;
  ticked: boolean;
}

/** A line with no amount to work out, as its recipes write it. */
export interface WrittenLine {
  key: string;
  text: string;
  uses: Use[];
  ticked: boolean;
}

export interface Groceries {
  week: string;
  is_cooked: boolean;
  is_planned: boolean;
  items: GroceryItem[];
  written: WrittenLine[];
}

export const fetchGroceries = (week: string): Promise<Groceries> => call("GET", `/api/plans/${week}/groceries`);

export const tickLine = (week: string, key: string, ticked: boolean): Promise<Groceries> =>
  call("PUT", `/api/plans/${week}/groceries`, JSON.stringify({ key, ticked }));

/** Adds what the ticked ingredients come to to the pantry. */
export const putAway = (week: string): Promise<Groceries> => call("POST", `/api/plans/${week}/groceries/put-away`);

/** "1 × 2 lb bag", or "800 g" of what has no package. */
export function buyText(item: GroceryItem): string {
  return item.buy
    .map((p) => (p.label === null ? amountText(p.base_amount, item.base_unit) : `${p.count} × ${p.label}`))
    .join(" + ");
}
