import { expect, test } from "@playwright/test";

// DEL-07-11 REQ-011 (PR 687, commit 13; the launched picture at 1280, N1 with Details open): the notice region is bounded
// and scrolls (repair 6), and its Close is held in view. With Details open, Close used to wrap below Details, outside the
// region's visible box, where `position: sticky` could not reach it. Measured here against the product's own stylesheet
// in Chromium at 1280: a notice region of N1's length, in the band's own DOM shape and classes, is placed under the
// toolbar, its Details opened, and Close's box must lie inside the region's box at scroll 0 and at the region's full
// scroll. (The browser preview cannot produce N1 itself: a withheld stored run is the native store's.)
const N1_LINE = "This project's stored run was not opened. The model is open for editing. To save the project, run the model first; the new run replaces the stored one.";
const N1_SERVICE = "STORED-RESULT-RESTORE-REFUSED: project project:invented-demo-loop-01's stored run (result 615465 bytes (0.59 MiB), analysis-run record 1320272 bytes (1.26 MiB)) was not opened: its record does not hold one matching reference for each published result row under the rules openpipestress.result_semantics/0.3.0/preview-physics-2 at the revision the record binds (ANALYSIS_ROW_SOURCE_BINDING_MISMATCH), so its rows are not shown; solve the model again. The stored run is kept unchanged and the model is open for editing; saving the project in place is refused until a new solve replaces the run (model edits can be kept with File > Save Model Document…).";

test("the notice's Close stays inside the region with Details open, at scroll 0 and at full scroll @explicit-viewport", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("/");
  await expect(page.getByTestId("workspace-toolbar")).toBeVisible();
  await page.evaluate(({ line, service }) => {
    const region = document.createElement("section");
    region.className = "shell-outcome-band";
    region.setAttribute("data-testid", "project-notice-band");
    region.tabIndex = 0;
    region.innerHTML = `<p class="shell-outcome-band-text" role="status"><span data-testid="project-notice-band-message">${line} <span class="shell-outcome-band-code">STORED-RESULT-RESTORE-REFUSED</span></span></p>`
      + `<details class="shell-outcome-band-details" open><summary>Details</summary><p>${service}</p><p>Opened local SQLite project snapshot. ${service}</p></details>`
      + `<button type="button" class="shell-outcome-band-close" data-testid="project-notice-band-close" aria-label="Close notice"><span>Close</span></button>`;
    document.querySelector("[data-testid='workspace-toolbar']")!.after(region);
  }, { line: N1_LINE, service: N1_SERVICE });
  const region = page.getByTestId("project-notice-band");
  const close = page.getByTestId("project-notice-band-close");
  const inside = async () => {
    const [outer, inner] = [await region.boundingBox(), await close.boundingBox()];
    expect(outer).not.toBeNull();
    expect(inner).not.toBeNull();
    expect(inner!.y).toBeGreaterThanOrEqual(outer!.y - 0.5);
    expect(inner!.y + inner!.height).toBeLessThanOrEqual(outer!.y + outer!.height + 0.5);
    expect(inner!.x + inner!.width).toBeLessThanOrEqual(outer!.x + outer!.width + 0.5);
  };
  // The region scrolls (its content exceeds its bound), so both ends are real.
  expect(await region.evaluate((element) => element.scrollHeight > element.clientHeight)).toBe(true);
  await inside();
  await region.evaluate((element) => { element.scrollTop = element.scrollHeight; });
  await inside();
});
