// Where the app is. The screen is the address, so the phone's back gesture,
// a reload and a link all land on the same screen.

export type Tab = "library" | "plan" | "groceries" | "pantry";

export type Route =
  | { screen: Tab }
  | { screen: "recipe"; id: number }
  | { screen: "new" }
  | { screen: "edit"; id: number }
  | { screen: "catalogue" }
  /** One ingredient of the catalogue; null adds one. */
  | { screen: "ingredient"; id: number | null }
  /** A week suggested for the plan. */
  | { screen: "suggest" }
  | { screen: "settings" }
  | { screen: "import" }
  /** A recipe an import found, waiting to be checked. */
  | { screen: "review"; id: number };

/** The screen for `path`. Any path the app does not know shows the Library,
 *  so a link into the app never lands on a blank page. */
export function parse(path: string): Route {
  if (/^\/plan\/?$/.test(path)) return { screen: "plan" };
  if (/^\/groceries\/?$/.test(path)) return { screen: "groceries" };
  if (/^\/pantry\/?$/.test(path)) return { screen: "pantry" };
  if (/^\/recipes\/new\/?$/.test(path)) return { screen: "new" };
  if (/^\/catalogue\/?$/.test(path)) return { screen: "catalogue" };
  const ingredient = /^\/catalogue\/(new|\d+)\/?$/.exec(path);
  if (ingredient) return { screen: "ingredient", id: ingredient[1] === "new" ? null : Number(ingredient[1]) };
  if (/^\/plan\/suggest\/?$/.test(path)) return { screen: "suggest" };
  if (/^\/settings\/?$/.test(path)) return { screen: "settings" };
  if (/^\/import\/?$/.test(path)) return { screen: "import" };
  const review = /^\/import\/(\d+)\/?$/.exec(path);
  if (review) return { screen: "review", id: Number(review[1]) };
  const recipe = /^\/recipes\/(\d+)(\/edit)?\/?$/.exec(path);
  if (recipe) return { screen: recipe[2] ? "edit" : "recipe", id: Number(recipe[1]) };
  return { screen: "library" };
}

/** The screen a screen's Back or Cancel leads to when the app was opened
 *  on it, so there is nothing of the app's own to go back to. */
function parent(path: string): string {
  const route = parse(path);
  if (route.screen === "edit") return `/recipes/${route.id}`;
  if (route.screen === "ingredient") return "/catalogue";
  if (route.screen === "suggest") return "/plan";
  if (route.screen === "review") return "/import";
  return "/";
}

export const nav = $state({ path: location.pathname });

/** How many screens deep the app went itself, so back never leaves it. */
let depth = (history.state as { depth?: number } | null)?.depth ?? 0;

export function go(path: string): void {
  if (path === nav.path) return;
  depth += 1;
  history.pushState({ depth }, "", path);
  nav.path = path;
}

/** Shows `path` in place of the screen on show, so back skips it, as a
 *  saved form is skipped on the way back from the recipe it made. */
export function replace(path: string): void {
  history.replaceState({ depth }, "", path);
  nav.path = path;
}

export function back(): void {
  if (depth > 0) {
    history.back();
  } else {
    replace(parent(nav.path));
  }
}

const leaving = new Set<() => void>();

/** Runs `last` as the browser goes back, while the screen being left is
 *  still whole. Returns what stops that. */
export function beforeBack(last: () => void): () => void {
  leaving.add(last);
  return () => leaving.delete(last);
}

window.addEventListener("popstate", () => {
  for (const last of leaving) last();
  depth = (history.state as { depth?: number } | null)?.depth ?? 0;
  nav.path = location.pathname;
});

/** Follows a same-app link without reloading the page. */
export function link(event: MouseEvent): void {
  const anchor = event.currentTarget as HTMLAnchorElement;
  if (event.metaKey || event.ctrlKey || event.shiftKey || anchor.origin !== location.origin) return;
  event.preventDefault();
  go(anchor.pathname);
}
