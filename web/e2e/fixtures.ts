import type { Page } from "@playwright/test";

/** What `shot` takes besides the file it writes. */
type ShotOptions = Omit<NonNullable<Parameters<Page["screenshot"]>[0]>, "path">;

/**
 * A screenshot for a person to look at afterwards, not an assertion: the
 * journeys write one at each state worth reviewing. Capturing one can fail
 * on its own on a loaded machine, and a picture nobody has looked at yet must
 * never fail a run, so a capture that fails says so and is passed over.
 */
export async function shot(page: Page, path: string, options: ShotOptions = {}) {
  try {
    await page.screenshot({ path, ...options });
  } catch (error) {
    console.warn(`could not capture ${path}: ${error}`);
  }
}
