// Where the app is. The screen is the address, so the phone's back gesture,
// a reload and a link all land on the same screen.

export type Tab = "library" | "plan" | "groceries" | "pantry";

/** The screen for `path`. Any path the app does not know yet, such as
 *  `/recipes/new` or `/recipes/3` before ANB-192 adds them, shows the
 *  Library, so a link into the app never lands on a blank page. */
export function parse(path: string): Tab {
  if (/^\/plan\/?$/.test(path)) return "plan";
  if (/^\/groceries\/?$/.test(path)) return "groceries";
  if (/^\/pantry\/?$/.test(path)) return "pantry";
  return "library";
}

export const nav = $state({ path: location.pathname });

export function go(path: string): void {
  if (path === nav.path) return;
  history.pushState(null, "", path);
  nav.path = path;
}

window.addEventListener("popstate", () => {
  nav.path = location.pathname;
});

/** Follows a same-app link without reloading the page. */
export function link(event: MouseEvent): void {
  const anchor = event.currentTarget as HTMLAnchorElement;
  if (event.metaKey || event.ctrlKey || event.shiftKey || anchor.origin !== location.origin) return;
  event.preventDefault();
  go(anchor.pathname);
}
