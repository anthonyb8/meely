// Every call the app makes to `meely serve`, and the one shape its failures
// take, so each screen shows a failure the same way.

/** A recipe as the Library lists it. Only its id for now: `GET /api/recipes`
 *  answers an empty list until ANB-192 defines what a recipe holds. */
export interface Recipe {
  id: number;
}

/** A call the server turned down, or one that never reached it; the message
 *  is written for the person using the app. */
export class ApiError extends Error {}

async function get<T>(path: string): Promise<T> {
  let response: Response;
  try {
    response = await fetch(path, { cache: "no-store" });
  } catch {
    throw new ApiError("Can't reach meely. Is meely serve running?");
  }
  if (!response.ok) {
    const body = (await response.json().catch(() => null)) as { error?: string } | null;
    throw new ApiError(body?.error ?? `meely answered ${response.status}.`);
  }
  return (await response.json()) as T;
}

export function fetchRecipes(): Promise<Recipe[]> {
  return get<Recipe[]>("/api/recipes");
}
