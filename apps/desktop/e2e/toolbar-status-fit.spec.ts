import { expect, test } from "@playwright/test";
import { PROJECT_OPERATION_COMMAND, projectStatusWords, type ProjectOperation, type StatusCommand } from "../src/features/workspace/projectOutcome";
import { AUTOSAVE_CANNOT_WRITE, PROGRESS_WORDS, STILL_OPEN_WAITING } from "../src/features/workspace/outcomeWords";

// DEL-07-11 REQ-011, the toolbar's status beside the project's name (Agent 0's item (d) on the launch of journey 35):
// the launched pictures at 1280 showed "Save not confirmed" drawn "Save not c…" (84 px for 106) and, before the fault,
// "Saved" cut beside the Edited mark (28 px for 32). Measured here against the product's own stylesheet in Chromium at
// 1280, in the live toolbar of the browser preview: beside the project's name, the Edited mark and the longest autosave
// line (the window that can no longer write), each status word the words module can show is drawn whole. The autosave
// line is meant to give way (its whole text is its title, `useAutosave.test.tsx`). The preview has no native autosave
// line or Edited mark here, so they are placed in the toolbar's own DOM shape and classes.
const kinds = ["done", "not-done", "cancelled", "unconfirmed"] as const;
const words = [...new Set([
  ...Object.keys(PROJECT_OPERATION_COMMAND).flatMap((operation) => kinds.map((kind) =>
    projectStatusWords({ operation: operation as ProjectOperation, outcome: { kind, message: "", said: undefined } } as unknown as StatusCommand))),
  ...Object.values(PROGRESS_WORDS),
  STILL_OPEN_WAITING
].filter((word): word is string => typeof word === "string" && word !== ""))];

test("each status word beside the name, the Edited mark and the longest autosave line is drawn whole at 1280 @explicit-viewport", async ({ page }) => {
  expect(words.length).toBeGreaterThan(10);
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto("/");
  await expect(page.getByTestId("workspace-toolbar")).toBeVisible();
  await expect(page.getByTestId("toolbar-project-name")).not.toBeEmpty();
  await page.evaluate((autosave) => {
    const name = document.querySelector("[data-testid='toolbar-project-name']")!;
    const edited = document.createElement("span");
    edited.className = "shell-project-edited";
    edited.textContent = "Edited";
    const status = document.createElement("p");
    status.className = "shell-autosave-status shell-project-status shell-project-outcome";
    status.setAttribute("data-testid", "fit-status");
    status.setAttribute("data-outcome", "unconfirmed");
    const line = document.createElement("p");
    line.className = "shell-autosave-status";
    line.setAttribute("data-testid", "fit-autosave");
    line.textContent = autosave;
    name.after(edited, status, line);
  }, AUTOSAVE_CANNOT_WRITE);
  const cut: string[] = [];
  for (const word of words) {
    const fit = await page.getByTestId("fit-status").evaluate((element, text) => {
      element.textContent = text;
      return { scroll: element.scrollWidth, client: element.clientWidth };
    }, word);
    if (fit.scroll > fit.client) cut.push(`${word} (${fit.client} px for ${fit.scroll})`);
  }
  expect(cut).toEqual([]);
  // And nothing is pushed out instead: with the longest word, the toolbar's identity group still ends before the group
  // beside it, and its own items lie inside it.
  const longest = [...words].sort((a, b) => b.length - a.length)[0];
  const overlap = await page.getByTestId("fit-status").evaluate((element, text) => {
    element.textContent = text;
    const identity = element.parentElement!;
    const next = identity.nextElementSibling!;
    const items = [...identity.children].map((child) => child.getBoundingClientRect().right);
    return { identity: identity.getBoundingClientRect().right, next: next.getBoundingClientRect().left, items: Math.max(...items) };
  }, longest);
  expect(overlap.identity).toBeLessThanOrEqual(overlap.next + 0.5);
  expect(overlap.items).toBeLessThanOrEqual(overlap.identity + 0.5);
});
