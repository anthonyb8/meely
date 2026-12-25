// The weekly plan. A week is named by the date of its Monday, "2026-12-21".
import { call } from "./api";
import type { BaseUnit } from "./catalogue";

export interface Batch {
  recipe_id: number;
  /** How many times over the recipe is cooked. */
  multiplier: number;
}

export interface PlannedBatch extends Batch {
  title: string;
  photo: string | null;
  servings: number;
  servings_max: number | null;
  serving_label: string | null;
  /** How many meals it covers; a range counts its lower number. */
  makes: number;
}

export type Fit = "good" | "near" | "off";

/** One macro of the week's average day. */
export interface Day {
  amount: number;
  /** Null until the goal is set. */
  goal: number | null;
  fit: Fit | null;
}

export interface Plan {
  week: string;
  /** Unix seconds; null until the week is marked cooked. */
  cooked_at: number | null;
  batches: PlannedBatch[];
  meals_covered: number;
  meals_needed: number;
  calories: Day;
  protein_g: Day;
  /** Planned recipes with no calories or no protein to count. */
  uncounted: string[];
}

export const fetchPlan = (week: string): Promise<Plan> => call("GET", `/api/plans/${week}`);

/** Adds what `from` cooked to `week`. */
export const copyWeek = (week: string, from: string): Promise<Plan> =>
  call("POST", `/api/plans/${week}/copy`, JSON.stringify({ from }));

/** A recipe line a week cooks. */
export interface Use {
  recipe_id: number;
  recipe: string;
  multiplier: number;
  /** The line as the recipe writes it, once. */
  text: string;
  /** What the whole week takes of it; null when that is not known. */
  base_amount: number | null;
}

/** What to look over after cooking a week. */
export interface Cooked {
  /** What the week needed more of than the pantry had. */
  short: { name: string; base_unit: BaseUnit; by: number }[];
  /** Lines that could not be taken off the pantry. */
  uncounted: Use[];
}

/** Marks `week` cooked and takes what it used out of the pantry. */
export const cookWeek = (week: string): Promise<Cooked> => call("POST", `/api/plans/${week}/cooked`);

export interface Wish {
  /** Batches that stay as they are. */
  locked: Batch[];
  prefer_favourites: boolean;
  /** Recipes suggested before and not wanted. */
  turned_down: number[];
}

export interface Suggestion {
  /** The week as it would be, the locked batches first. */
  plan: Plan;
  /** One for each batch that was not locked. */
  reasons: { recipe_id: number; text: string }[];
  /** About how many grams would be left of what the week uses. */
  left_g: number;
}

/** A week for `wish`, which nothing keeps until it is used. */
export const suggestWeek = (week: string, wish: Wish): Promise<Suggestion> =>
  call("POST", `/api/plans/${week}/suggest`, JSON.stringify(wish));

let last: Promise<unknown> = Promise.resolve();

/** Changes what `week` cooks. Changes run one after another, each on the plan
 *  the one before left, so quick taps all count. */
export function changeWeek(week: string, change: (batches: Batch[]) => Batch[]): Promise<Plan> {
  const next = last
    .catch(() => undefined)
    .then(async () => {
      const plan = await fetchPlan(week);
      const batches = change(plan.batches.map(({ recipe_id, multiplier }) => ({ recipe_id, multiplier })));
      return call<Plan>("PUT", `/api/plans/${week}`, JSON.stringify({ batches }));
    });
  last = next;
  return next;
}

/** Plans recipe `id` once in `week`, or takes it out when it is planned. */
export const toggleBatch = (week: string, id: number, isPlanned: boolean): Promise<Plan> =>
  changeWeek(week, (batches) => {
    const others = batches.filter((b) => b.recipe_id !== id);
    return isPlanned ? others : [...others, { recipe_id: id, multiplier: 1 }];
  });

/** Midnight UTC of a date, so that adding days never meets a clock change. */
const day = (date: string) => new Date(`${date}T00:00:00Z`);
const DAY_MS = 86_400_000;

/** The week `weeks` after `week`. */
export function weekAfter(week: string, weeks: number): string {
  return new Date(day(week).getTime() + weeks * 7 * DAY_MS).toISOString().slice(0, 10);
}

/** The week today is in, on the phone's own calendar. */
export function thisWeek(): string {
  const now = new Date();
  const today = Date.UTC(now.getFullYear(), now.getMonth(), now.getDate());
  return new Date(today - ((now.getDay() + 6) % 7) * DAY_MS).toISOString().slice(0, 10);
}

/** "This week", "Last week", "In 3 weeks". */
export function weekName(week: string): string {
  const away = Math.round((day(week).getTime() - day(thisWeek()).getTime()) / (7 * DAY_MS));
  if (away === 0) return "This week";
  if (Math.abs(away) === 1) return away > 0 ? "Next week" : "Last week";
  return away > 0 ? `In ${away} weeks` : `${-away} weeks ago`;
}

/** "Mon 21 to Sun 27 Dec", naming the first month when it differs. */
export function weekDates(week: string): string {
  const monday = day(week);
  const sunday = new Date(monday.getTime() + 6 * DAY_MS);
  const month = (d: Date) => d.toLocaleString("en-GB", { month: "short", timeZone: "UTC" });
  const start = month(monday) === month(sunday) ? "" : ` ${month(monday)}`;
  return `Mon ${monday.getUTCDate()}${start} to Sun ${sunday.getUTCDate()} ${month(sunday)}`;
}

/** The week on show, the same one on Plan and Groceries. */
export const planning = $state({ week: thisWeek() });
