// The rough daily goals recipes and weeks are held against.
import { call } from "./api";

export interface Goals {
  /** Null until set. */
  calories: number | null;
  protein_g: number | null;
  /** How many of a day's meals are prepped. */
  meals_per_day: number;
}

export const fetchGoals = (): Promise<Goals> => call("GET", "/api/goals");

export const saveGoals = (goals: Goals): Promise<Goals> => call("PUT", "/api/goals", JSON.stringify(goals));
