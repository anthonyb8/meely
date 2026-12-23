// How a recipe's numbers read on screen, the same on its card and its page.
import type { Ingredient, Platform } from "./api";

/** A number as a cook writes it: 2, 1.5, 0.33. */
function amount(n: number): string {
  return String(Math.round(n * 100) / 100);
}

/** "4 servings", "1 serving", "2-3 burritos". */
export function servingsText(r: { servings: number; servings_max: number | null; serving_label: string | null }): string {
  const count = r.servings_max !== null ? `${r.servings}-${r.servings_max}` : String(r.servings);
  const label = r.serving_label ?? (r.servings === 1 && r.servings_max === null ? "serving" : "servings");
  return `${count} ${label}`;
}

/** The quantity and unit of a line, such as "1-2 tbsp"; empty when it has neither. */
export function measure(line: Ingredient): string {
  let count = "";
  if (line.quantity !== null && line.quantity_max !== null) count = `${amount(line.quantity)}-${amount(line.quantity_max)}`;
  else if (line.quantity !== null) count = amount(line.quantity);
  else if (line.quantity_max !== null) count = `up to ${amount(line.quantity_max)}`;
  return [count, line.unit].filter(Boolean).join(" ");
}

export const PLATFORM_NAMES: Record<Platform, string> = {
  youtube: "YouTube",
  tiktok: "TikTok",
  instagram: "Instagram",
};

/** The colour a recipe with no photo is shown in, steady for each recipe. */
export function tint(id: number): string {
  const tints = ["var(--green)", "var(--yellow)", "var(--orange)", "var(--red)", "var(--aqua)"];
  return tints[id % tints.length] ?? "var(--green)";
}

/** A PDF page's text as it reads best: no empty lines, and a bullet, which
 *  comes out as a stray character on a line of its own, with its line. */
export function pageText(text: string): string {
  return text
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean)
    .join("\n")
    .replace(/^(?:z|[^\p{L}\p{N}])\n/gmu, "• ");
}
