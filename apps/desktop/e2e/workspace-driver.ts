import { expect, type Locator, type Page } from "@playwright/test";

export type TreeEntityType =
  | "project"
  | "material"
  | "section"
  | "node"
  | "pipe"
  | "support"
  | "component"
  | "load"
  | "combination"
  | "diagnostic";

type WorkspaceSectionId =
  | "operations"
  | "loads"
  | "libraries"
  | "rule-packs"
  | "solve"
  | "results"
  | "report"
  | "project"
  | "exports"
  | "evidence";

/** The sections whose route is a rail stage and its tab (the View menu does not list them). */
const STAGE_ROUTES: Partial<Record<WorkspaceSectionId, { stage: "model" | "loads"; tab: string }>> = {
  operations: { stage: "model", tab: "workspace-review" },
  loads: { stage: "loads", tab: "stage-tab-load-cases" }
};

export async function openWorkspaceSection(page: Page, sectionId: WorkspaceSectionId): Promise<Locator> {
  const section = page.getByTestId(`workspace-section-${sectionId}`);
  if (!await section.isVisible()) {
    // Review changes and Load Cases are reached as a person reaches them, by the rail and the
    // stage tab; the View menu lists only the sections the rail does not reach in every state.
    const route = STAGE_ROUTES[sectionId];
    if (route) {
      await page.getByTestId(`rail-stage-${route.stage}`).click();
      const tab = page.getByTestId(route.tab);
      if (await tab.getAttribute("aria-pressed") !== "true") await tab.click();
    } else {
      await page.getByTestId("menu-view").click();
      await page.getByTestId(`menu-item-view.section.${sectionId}`).click();
    }
  }
  await expect(section).toBeVisible();
  if (sectionId === "operations") {
    const review = page.getByTestId("operation-tab-review");
    if (await review.getAttribute("aria-pressed") !== "true") await review.click();
    await expect(review).toHaveAttribute("aria-pressed", "true");
  }
  return section;
}

// Slice B3: the dock is gone. A page closes onto its stage by its close control;
// "no section on screen" is the Model stage's model tree, reached by the rail and the tab.
export async function closeWorkspacePanels(page: Page): Promise<void> {
  const close = page.getByTestId("workspace-dock-close");
  if (await close.isVisible()) await close.click();
  await showModelTree(page);
  await expect(page.locator('[data-testid^="workspace-section-"]:visible')).toHaveCount(0);
}

/** The model tree is the Model stage's first tab. */
export async function showModelTree(page: Page): Promise<void> {
  const host = page.getByTestId("shell-tree-host");
  // An open page lies over the tree without hiding it from the layout: close it first.
  const close = page.getByTestId("workspace-dock-close");
  if (await close.isVisible()) await close.click();
  if (!await host.isVisible()) {
    if (await page.getByTestId("rail-stage-model").getAttribute("aria-current") !== "page") await page.getByTestId("rail-stage-model").click();
    const tab = page.getByTestId("stage-tab-model-tree");
    if (await tab.getAttribute("aria-pressed") !== "true") await tab.click();
    await ensureRailExpanded(page, "toggle-tree");
  }
  await expect(host).toBeVisible();
}

/** Close the Both view inspector (table-first lending when docked, slide-over when narrow). */
export async function ensureInspectorCollapsed(page: Page): Promise<void> {
  const toggle = page.getByTestId("toggle-inspector");
  if (await toggle.getAttribute("aria-disabled") !== "true" && await toggle.getAttribute("aria-expanded") === "true") await toggle.click();
}

export async function ensureTreeExpanded(page: Page): Promise<void> {
  await showModelTree(page);
  await ensureRailExpanded(page, "toggle-tree");
}

// The inspector is docked in Model view, opened by the toolbar's toggle in Both view,
// and absent in Table view: a test that needs it in Table view asks for Both view first.
export async function ensureInspectorExpanded(page: Page): Promise<void> {
  const toggle = page.getByTestId("toggle-inspector");
  if (await toggle.getAttribute("aria-disabled") === "true" && await toggle.getAttribute("aria-expanded") !== "true") {
    await page.getByTestId("view-switch-both").click();
  }
  await ensureRailExpanded(page, "toggle-inspector");
}

async function ensureRailExpanded(page: Page, testId: "toggle-tree" | "toggle-inspector"): Promise<void> {
  const toggle = page.getByTestId(testId);
  if (await toggle.getAttribute("aria-expanded") !== "true") {
    // The narrow inspector overlays the table chevron. Close it through its
    // toolbar control before the pointer opens the table's successor drawer.
    if (testId === "toggle-tree" && (page.viewportSize()?.width ?? Infinity) < 1280) {
      await ensureInspectorCollapsed(page);
    }
    await toggle.click();
  }
  await expect(toggle).toHaveAttribute("aria-expanded", "true");
}

export function treeRowTestId(type: TreeEntityType, id: string): string {
  return `tree-row-${encodeURIComponent(type)}-${encodeURIComponent(id)}`;
}

export function treeEntity(page: Page, type: TreeEntityType, id: string): Locator {
  return page.getByTestId(treeRowTestId(type, id));
}

export async function revealTreeEntity(page: Page, type: TreeEntityType, id: string): Promise<Locator> {
  await ensureTreeExpanded(page);
  const filter = page.getByTestId("model-tree-filter-input");
  await filter.fill(id);
  const row = treeEntity(page, type, id);
  await expect(row).toBeVisible();
  return row;
}

export async function selectTreeEntity(page: Page, type: TreeEntityType, id: string): Promise<Locator> {
  const row = await revealTreeEntity(page, type, id);
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  return row;
}

export async function expectTreeEntity(
  page: Page,
  type: TreeEntityType,
  id: string,
  expectedText?: string
): Promise<Locator> {
  const row = await revealTreeEntity(page, type, id);
  if (expectedText) await expect(row).toContainText(expectedText);
  return row;
}

export async function expectTreeEntityMissing(page: Page, type: TreeEntityType, id: string): Promise<void> {
  await ensureTreeExpanded(page);
  await page.getByTestId("model-tree-filter-input").fill(id);
  await expect(treeEntity(page, type, id)).toHaveCount(0);
}

export async function startPropertyTaskFromTreeEntity(
  page: Page,
  type: TreeEntityType,
  id: string
): Promise<Locator> {
  await selectTreeEntity(page, type, id);
  return startPropertyTaskFromCurrentSelection(page, type, id);
}

export async function startPropertyTaskFromCurrentSelection(
  page: Page,
  type: TreeEntityType,
  id: string
): Promise<Locator> {
  await ensureInspectorExpanded(page);
  const inspector = page.getByTestId("property-inspector");
  const taskTab = inspector.getByRole("tab", { name: "Task", exact: true });
  if (await taskTab.getAttribute("aria-selected") !== "true") await taskTab.click();
  await expect(taskTab).toHaveAttribute("aria-selected", "true");
  // This helper requests a fresh task, never inspection of a retained draft.
  const frozenTarget = inspector.getByTestId("inspector-frozen-task-target");
  if (await frozenTarget.isVisible()) {
    const cancel = inspector.getByTestId("cancel-editor-intent");
    await expect(cancel).toBeVisible();
    await expect(cancel).toBeEnabled();
    await cancel.click();
    await expect(frozenTarget).toHaveCount(0);
  }
  await expect(inspector.getByTestId("inspector-task-empty")).toContainText(`Current selection: ${type}: ${id}`);
  const start = inspector.getByTestId("inspector-start-task");
  await expect(start).toBeVisible();
  await expect(start).toBeEnabled();
  await start.click();
  await expect(frozenTarget).toBeVisible();
  await expect(frozenTarget).toContainText(`Draft target: ${type}: ${id}`);
  const panel = inspector.getByTestId("editor-intent-panel");
  await expect(panel).toBeVisible();
  return panel;
}

export async function chooseVirtualTarget(
  scope: Page | Locator,
  testId: string,
  value: string
): Promise<Locator> {
  const picker = scope.getByTestId(testId);
  const search = picker.getByRole("combobox");
  await search.fill(value);
  const option = picker.getByRole("option", { name: new RegExp(`${escapeRegExp(value)}$`) });
  await expect(option).toBeVisible();
  await option.click();
  await expectVirtualTarget(scope, testId, value);
  return picker;
}

export async function chooseVirtualMultiTarget(
  scope: Page | Locator,
  testId: string,
  value: string
): Promise<Locator> {
  const picker = scope.getByTestId(testId);
  const search = picker.getByRole("combobox");
  await search.fill(value);
  const option = picker.getByRole("option", { name: new RegExp(`${escapeRegExp(value)}$`) });
  await expect(option).toBeVisible();
  if (await option.getAttribute("aria-selected") !== "true") await option.click();
  await expect(option).toHaveAttribute("aria-selected", "true");
  return picker;
}

export async function expectVirtualTarget(scope: Page | Locator, testId: string, value: string): Promise<void> {
  await expect(scope.getByTestId(testId).locator(".virtual-target-picker-current")).toContainText(value);
}

/** Opens a Loads page form by its command (New case, New combination, Add load, Add term), as a
 * person does; a form already open is left open. */
export async function openLoadsForm(scope: Page | Locator, command: string): Promise<void> {
  const button = scope.getByTestId(command);
  if ((await button.getAttribute("aria-expanded")) !== "true") await button.click();
}

/** Opens a closed disclosure on the Loads page (a form's "More", a case section) by its summary. */
export async function openLoadsDisclosure(scope: Page | Locator, testId: string): Promise<void> {
  const details = scope.getByTestId(testId);
  if (!(await details.evaluate((element) => (element as HTMLDetailsElement).open))) await details.locator(":scope > summary").click();
}

function escapeRegExp(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

// --- Slice B3 helpers -------------------------------------------------------

export type ProjectCommand = "new-local" | "new-blank" | "open-local" | "list-local" | "save-local";

const PROJECT_BUTTON_NAMES = {
  "new-blank": "New",
  "save-local": "Save"
} as const satisfies Partial<Record<ProjectCommand, string>>;

/**
 * New and Save are buttons in the Project page's header (with Open…, which opens a
 * model file); the other project commands are the File menu's (`projectCommand`). This
 * opens that page when it is not the open page and returns the button, found by its
 * role and accessible name.
 */
export async function projectButton(page: Page, command: keyof typeof PROJECT_BUTTON_NAMES): Promise<Locator> {
  const button = page.getByLabel("Local project controls").getByRole("button", { name: PROJECT_BUTTON_NAMES[command], exact: true });
  if (!await button.isVisible()) await openWorkspaceSection(page, "project");
  await expect(button).toBeVisible();
  return button;
}

/**
 * The Project page's storage record (the storage audit and validation preflight panels)
 * is behind one closed disclosure. This opens the page and the disclosure.
 */
export async function openStorageRecord(page: Page): Promise<Locator> {
  await openWorkspaceSection(page, "project");
  const record = page.getByTestId("project-storage-record");
  if (!await record.evaluate((element) => (element as HTMLDetailsElement).open)) await record.locator(":scope > summary").click();
  return record;
}

/**
 * The same command from the File menu, which runs it through the same command
 * sink without opening a page over the canvas. `keyboard` drives the menu by
 * focus and Enter, for tests that hold a pointer button down on the canvas.
 */
export async function projectCommand(page: Page, command: ProjectCommand, keyboard = false): Promise<void> {
  const menu = page.getByTestId("menu-file");
  const item = page.getByTestId(`menu-item-file.${command}`);
  if (keyboard) {
    await menu.focus(); await page.keyboard.press("Enter");
    await item.focus(); await page.keyboard.press("Enter");
  } else {
    await menu.click();
    await item.click();
  }
}

/**
 * W-17: New on the Project page and the File-menu command open the "New blank
 * project" dialog first (its units). Create accepts its selection (SI unless changed).
 * `keyboard` focuses Create and presses Enter, for tests that hold a pointer.
 */
export async function confirmProjectUnits(page: Page, keyboard = false): Promise<void> {
  const create = page.getByTestId("project-units-create");
  await expect(create).toBeEnabled();
  if (keyboard) {
    await create.focus(); await page.keyboard.press("Enter");
  } else {
    await create.click();
  }
  await expect(page.getByTestId("project-units-dialog")).toHaveCount(0);
}

/**
 * A status chip of the status bar: its face is "Domain · Label", the
 * recorded token is its tooltip and, on a click, the monospace line of its popover.
 *
 * A chip that names where its token comes from (such as "Solve job state": a recorded job
 * state is not a solver token) is checked with that `source`. Its tooltip is then
 * "source: token", it still carries the bare token, and its popover names the source beside
 * the unchanged monospace token.
 */
export async function expectStatusChip(page: Page, testId: string, token: string, face: string, source?: string): Promise<void> {
  const chip = page.getByTestId(testId);
  await expect(chip).toHaveText(face);
  if (source === undefined) {
    await expect(chip).toHaveAttribute("title", token);
  } else {
    await expect(chip).toHaveAttribute("title", `${source}: ${token}`);
    await expect(chip).toHaveAttribute("data-status-token", token);
  }
  await chip.click();
  const recorded = page.getByTestId(`${testId}-popover`).locator("code");
  await expect(recorded).toBeVisible();
  await expect(recorded).toHaveText(token);
  if (source !== undefined) {
    const popover = page.getByTestId(`${testId}-popover`);
    await expect(popover).toHaveAccessibleName(`${face}: ${source}`);
    await expect(popover.locator(":scope > span").first()).toHaveText(source);
  }
  await chip.click();
  await expect(page.getByTestId(`${testId}-popover`)).toHaveCount(0);
}

export async function expectNoStatusChip(page: Page, testId: string): Promise<void> {
  await expect(page.getByTestId(testId)).toHaveCount(0);
}

/**
 * A recorded status that the chip policy does not draw stays readable, with its
 * token, in the Analyze page's readiness summary. The page is closed again.
 */
export async function expectRecordedStatusOnAnalyzePage(page: Page, row: "mechanics" | "rule" | "professional", token: string): Promise<void> {
  const wasOpen = await page.getByTestId("workspace-section-solve").isVisible();
  const section = await openWorkspaceSection(page, "solve");
  await expect(section.getByTestId(`readiness-${row}`)).toContainText(`(${token})`);
  if (!wasOpen) await page.getByTestId("workspace-dock-close").click();
}

/**
 * The canvas is drawn in Model and Both view and is covered by an open page. This closes a
 * page and, where the current stage is in Table view, returns to the Model stage (Both view
 * at first open), so that a test can reach the canvas's own controls.
 */
export async function showCanvas(page: Page): Promise<void> {
  const close = page.getByTestId("workspace-dock-close");
  if (await close.isVisible()) await close.click();
  const canvas = page.getByTestId("viewport-canvas");
  if (!await canvas.isVisible()) {
    await page.getByTestId("rail-stage-model").click();
    if (!await canvas.isVisible()) await page.getByTestId("view-switch-both").click();
  }
  await expect(canvas).toBeVisible();
}

/** Choose a canonical value through the compact selector's actual rendered popup. */
export async function selectCompactOption(control: Locator, value: string): Promise<void> {
  await expect(control).toHaveAttribute("role", "combobox");
  await control.click();
  await expect(control).toHaveAttribute("aria-expanded", "true");
  const listId = await control.getAttribute("aria-controls");
  if (!listId) throw new Error("Compact selector did not identify its open listbox");
  const list = control.page().locator(`[id=${JSON.stringify(listId)}]`);
  const option = list.locator(`[role="option"][data-value=${JSON.stringify(value)}]`);
  await expect(option).toBeEnabled();
  await option.click();
  await expect(control).toHaveAttribute("aria-expanded", "false");
  await expect(control).toHaveAttribute("data-value", value);
}

/**
 * A control of the 3D view's bar or its More menu. The bar moves its lowest-priority groups into
 * More while it is too narrow, and More always holds Fit Visible and the Fit that the canvas's Fit
 * is not; this opens More, as a person would, when the control is not in the bar.
 */
/**
 * The view's control, from its bar or, when the bar has no room for it, from the More row, which is
 * opened for it. With `keyboard`, More is opened by focusing it and pressing Enter, so that a mouse
 * button held down (and the canvas's pointer capture) is left undisturbed.
 */
export async function viewportControl(page: Page, control: Locator, options: { keyboard?: boolean } = {}): Promise<Locator> {
  if (await control.isVisible()) return control;
  const menu = page.getByTestId("viewport-more-menu");
  if (!await menu.isVisible()) {
    const more = page.getByTestId("viewport-more");
    if (options.keyboard) {
      await more.focus();
      await page.keyboard.press("Enter");
    } else {
      await more.click();
    }
  }
  await expect(menu).toBeVisible();
  await expect(control).toBeVisible();
  return control;
}

/**
 * That the 3D view offers no such control, in its bar or in its More row: a closed More renders
 * nothing, so More is opened for the check (programmatically, so that nothing over the view stops
 * it and no focus moves) and closed again.
 */
export async function expectNotOfferedByView(page: Page, control: Locator): Promise<void> {
  const more = page.getByTestId("viewport-more");
  const menu = page.getByTestId("viewport-more-menu");
  const opened = await more.count() > 0 && await menu.count() === 0;
  if (opened) {
    await more.evaluate((button) => (button as HTMLButtonElement).click());
    await expect(menu).toHaveCount(1);
  }
  await expect(control).toHaveCount(0);
  if (opened) {
    await more.evaluate((button) => (button as HTMLButtonElement).click());
    await expect(menu).toHaveCount(0);
  }
}

/** Batch review's Validate (when its preview gate asks) and Apply for the one queued batch, as a person does it; a
 * new load case on an exact-route document is such a batch (cleanup C1). */
export async function applyQueuedBatch(page: Page): Promise<void> {
  await openWorkspaceSection(page, "operations");
  // The tab the Operations page was on, restored once the batch is applied, as a person returns to it.
  const shown = page.locator('[data-testid^="operation-tab-"][aria-pressed="true"]');
  const previous = await shown.count() ? await shown.first().getAttribute("data-testid") : null;
  const tab = page.getByTestId("operation-tab-review");
  if (await tab.getAttribute("aria-pressed") !== "true") await tab.click();
  const entry = page.locator('article[data-testid^="batch-"]:not([data-retired="true"])').first();
  await expect(entry).toBeVisible();
  const key = (await entry.getAttribute("data-testid"))!.slice("batch-".length);
  const apply = page.getByTestId(`apply-batch-${key}`);
  if (await page.getByTestId(`preview-required-${key}`).count()) await page.getByTestId(`validate-batch-${key}`).click();
  await expect(apply).toBeEnabled();
  await apply.click();
  await expect(page.getByTestId("batch-review-message")).toContainText("Batch applied once");
  if (previous && previous !== "operation-tab-review") await page.getByTestId(previous).click();
}
