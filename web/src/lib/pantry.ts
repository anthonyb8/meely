// What is at home, in each ingredient's base unit.
import { call } from "./api";
import type { BaseUnit, CatalogueIngredient } from "./catalogue";

export interface Stock {
  base_amount: number;
  /** Always in the house, so its amount is never counted. */
  staple: boolean;
}

export interface PantryItem extends Stock {
  ingredient_id: number;
}

export const fetchPantry = (): Promise<PantryItem[]> => call("GET", "/api/pantry");

export const saveStock = (id: number, stock: Stock): Promise<PantryItem[]> =>
  call("PUT", `/api/pantry/${id}`, JSON.stringify(stock));

export const removeStock = (id: number): Promise<PantryItem[]> => call("DELETE", `/api/pantry/${id}`);

/** A unit an amount can be given in, and what one of it is in the base unit. */
export interface Measure {
  name: string;
  size: number;
}

const STANDARD: Record<BaseUnit, Measure[]> = {
  g: [{ name: "g", size: 1 }, { name: "kg", size: 1000 }],
  ml: [{ name: "ml", size: 1 }, { name: "l", size: 1000 }],
  each: [{ name: "each", size: 1 }],
};

/** What an ingredient at home can be counted in: its base unit, the units it
 *  converts, and the packages it is sold in. */
export function measures(i: CatalogueIngredient): Measure[] {
  const own = [
    ...i.conversions.map((c) => ({ name: c.unit, size: c.base_amount ?? 0 })),
    ...i.packages.map((p) => ({ name: p.label, size: p.base_amount ?? 0 })),
  ];
  const all = [...STANDARD[i.base_unit], ...own];
  return all.filter((m, n) => m.size > 0 && all.findIndex((other) => other.name === m.name) === n);
}
