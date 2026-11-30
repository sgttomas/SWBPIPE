// The screenshot walkthrough: drives the desktop as a person would, by its own
// visible controls, and takes a numbered picture at each step. It is evidence
// of what a person sees, not a test: nothing here asserts that a screen is
// right. A step whose control is missing or disabled is recorded as the place a
// person stops, and the journey's later steps are recorded as not reached.
//
// The journeys follow DEL-07-06 AC-007's use cases as far as the browser build
// reaches. The browser build cannot solve an edited model, so a journey that
// needs a solve stops at the refusal; README.md says what that leaves unseen.
import { readFileSync } from "node:fs";
import path from "node:path";
import { expect, test, type Page } from "@playwright/test";
import {
  chooseVirtualTarget,
  confirmProjectUnits,
  ensureInspectorExpanded,
  openWorkspaceSection,
  projectCommand,
  selectTreeEntity,
  showCanvas,
  showModelTree,
  viewportControl
} from "../e2e/workspace-driver";
import { expectViewportLabelTargets } from "../e2e/ui-foundation-workflows";
import { Journey } from "./recorder";

const INVENTED = "invented_walkthrough_input";
// The parts of the screen a person reads when they are not the tallest scrolling region.
const ISSUES = '[data-testid="issues-home"]';
const INSPECTOR = "#shell-inspector";

async function open(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.getByTestId("desktop-preview-shell")).toBeVisible();
  await expect(page.getByTestId("viewport-canvas").locator("canvas")).toHaveCount(1);
}

async function menu(page: Page, menuId: string, itemId?: string): Promise<void> {
  await page.getByTestId(`menu-${menuId}`).click();
  await expect(page.getByTestId(`menu-dropdown-${menuId}`)).toBeVisible();
  if (!itemId) return;
  const item = page.getByTestId(`menu-item-${itemId}`);
  if (await item.isDisabled()) {
    const reason = (await item.getAttribute("title")) ?? "no reason given";
    await page.keyboard.press("Escape");
    throw new Error(`the menu item ${itemId} is disabled: ${reason}`);
  }
  await item.click();
}

async function closeMenu(page: Page): Promise<void> {
  const backdrop = page.getByTestId("app-menu-backdrop");
  if (await backdrop.count()) await backdrop.click({ position: { x: 5, y: 600 } });
}

/** Closes whatever lies over the workspace, so each journey step starts from the workspace itself. */
async function clearOverlays(page: Page): Promise<void> {
  await closeMenu(page);
  for (const testId of ["key-results-close"]) {
    const control = page.getByTestId(testId);
    if (await control.isVisible()) await control.click();
  }
  for (const drawer of ["issues-home"]) {
    const close = page.getByTestId(drawer).getByRole("button", { name: "Close", exact: true });
    if (await close.isVisible()) await close.click();
  }
}

async function newBlankProject(page: Page): Promise<void> {
  await projectCommand(page, "new-blank");
  await confirmProjectUnits(page);
}

async function applyReviewedDraft(page: Page): Promise<void> {
  const apply = page.getByTestId("apply-reviewed-draft");
  await expect(apply).toBeEnabled();
  await apply.click();
}

test.describe.configure({ mode: "serial" });

test("01 orientation: every menu, stage and page as first met", async ({ page }) => {
  const journey = new Journey(page, 1, "orientation", "Orientation: what the application shows before any work is done");
  await open(page);
  await journey.step("first-open", "The application as first opened, with its demonstration model");

  for (const id of ["file", "edit", "view", "insert", "analyze"]) {
    await journey.step(`menu-${id}`, `The ${id} menu opened`, async () => { await menu(page, id); });
    await closeMenu(page);
  }

  await journey.step("toolbar-appearance", "The toolbar's appearance control opened", async () => {
    await page.getByTestId("toolbar-appearance").locator("summary").click();
  });
  await page.getByTestId("toolbar-appearance").locator("summary").click();

  await journey.step("command-search", "The toolbar's search and command box opened", async () => {
    await page.getByTestId("toolkit-entry").click();
  });
  await page.keyboard.press("Escape");

  await journey.step("agent-control", "The agent strip's Agent control: Review changes opened on its Agent tab", async () => {
    await page.getByTestId("agent-strip-open").click();
  });

  for (const stage of ["model", "loads", "results", "review"]) {
    // A disabled stage is pictured with its stated reason; it does not end the tour.
    await journey.step(`stage-${stage}`, `The ${stage} stage, chosen from the rail`, async () => {
      const control = page.getByTestId(`rail-stage-${stage}`);
      if (await control.isDisabled() || await control.getAttribute("aria-disabled") === "true") {
        await control.hover({ force: true });
        return `disabled, "${(await control.getAttribute("title")) ?? "no reason given"}"`;
      }
      await control.click();
    });
  }

  // A dialog in each theme: the New blank project dialog of File > New Blank Project (its starting
  // model and units), with the theme set as a person sets it (View > Dark, View > Light) and the
  // page's colour scheme emulated to match.
  for (const theme of ["dark", "light"] as const) {
    await journey.step(`dialog-${theme}`, `The New blank project dialog (starting model and units) of File > New Blank Project in the ${theme} theme`, async () => {
      await page.emulateMedia({ colorScheme: theme });
      await menu(page, "view", `view.theme.${theme}`);
      await projectCommand(page, "new-blank");
      await expect(page.getByTestId("project-units-dialog")).toBeVisible();
    });
    const cancel = page.getByTestId("project-units-cancel");
    if (await cancel.isVisible()) await cancel.click();
  }
  await menu(page, "view", "view.theme.system");
  await page.emulateMedia({ colorScheme: null });
  journey.finish();
});

test("02 pages: each page of the workspace, top to bottom", async ({ page }) => {
  const journey = new Journey(page, 2, "pages", "Pages: each page, reached from the rail or the View menu, with what lies below the fold");
  await open(page);
  const pages: ReadonlyArray<[Parameters<typeof openWorkspaceSection>[1], string]> = [
    ["operations", "Review changes"], ["loads", "Load Cases"], ["libraries", "Libraries"], ["rule-packs", "Rules"],
    ["solve", "Analyze"], ["results", "Results"], ["report", "Report"], ["project", "Project"],
    ["exports", "Exports"], ["evidence", "Evidence"]
  ];
  for (const [id, label] of pages) {
    // Review changes and Load Cases are reached by the rail and the stage tab; the View menu does not list them.
    const route = id === "operations" || id === "loads" ? "the rail and its tab" : "the View menu";
    await journey.step(`page-${id}`, `The ${label} page, opened from ${route}`, async () => { await openWorkspaceSection(page, id); });
    await journey.scrolled(`page-${id}`, `The ${label} page`);
  }
  await showModelTree(page);
  for (const tab of ["bulk", "geometry", "supports", "weight", "agent", "records", "details"]) {
    await journey.step(`review-tab-${tab}`, `Review changes, its ${tab} tab`, async () => {
      await openWorkspaceSection(page, "operations");
      await page.getByTestId(`operation-tab-${tab}`).click();
    });
  }
  await showModelTree(page);
  await journey.step("drawer-issues", "The Issues drawer, from the status bar", async () => { await page.getByTestId("issues-drawer-toggle").click(); });
  await journey.scrolled("drawer-issues", "The Issues drawer", 2, ISSUES);
  await clearOverlays(page);
  await journey.step("key-results", "Key results, from the View menu, before any solve", async () => { await menu(page, "view", "view.key-results"); });
  journey.finish();
});

test("03 blank to released report (DEL-07-06 AC-007)", async ({ page }) => {
  const journey = new Journey(page, 3, "blank-to-report", "Blank to released report: units, a pipe with supports, a load case, a solve, results and a report");
  await open(page);
  await journey.step("new-blank-units", "File > New Blank Project: the units dialog", async () => { await projectCommand(page, "new-blank"); });
  await journey.step("blank-project", "The blank project, units accepted", async () => { await confirmProjectUnits(page); });
  await journey.step("node-armed", "Insert > Node armed", async () => { await page.getByTestId("command-node").click(); });
  await journey.step("node-entered", "The first node's values entered", async () => {
    await page.getByTestId("viewport-create-node-id").fill("node:W-100");
    await page.getByTestId("viewport-create-node-label").fill("Anchor");
    await page.getByTestId("viewport-create-node-x").fill("0");
    await page.getByTestId("viewport-create-node-y").fill("2.4");
    await page.getByTestId("viewport-create-node-z").fill("0");
    await page.getByTestId("viewport-create-node-provenance").fill(INVENTED);
  });
  await journey.step("node-queued", "The node sent for review", async () => { await page.getByTestId("queue-explicit-node-intent").click(); });
  await journey.step("node-applied", "The node applied to the model", async () => { await applyReviewedDraft(page); });
  await journey.step("pipe-armed", "Insert > Pipe Run armed", async () => { await page.getByTestId("command-pipe").click(); });
  await journey.scrolled("pipe-armed", "The pipe run form", 2, INSPECTOR);
  await journey.step("support-armed", "Insert > Support armed", async () => { await page.getByTestId("command-support").click(); });
  await journey.scrolled("support-armed", "The support form", 2, INSPECTOR);
  await journey.step("component-armed", "Insert > Component armed", async () => { await page.getByTestId("command-component").click(); });
  await journey.step("load-armed", "Insert > Load Case armed", async () => { await page.getByTestId("command-load").click(); });
  await journey.step("loads-stage", "The Loads stage on the blank project", async () => { await page.getByTestId("rail-stage-loads").click(); });
  await journey.scrolled("loads-stage", "The Loads stage on the blank project", 3);
  // The model checks run without being asked whenever the model changes, so on the unfinished model
  // Run is already withheld, with its reason, before it is pressed. The control is marked
  // aria-disabled and still takes a press, which a person makes from the keyboard or the pointer:
  // the step presses it with Enter, since the test browser will not click an aria-disabled control.
  await journey.step("run", "Run on the unfinished model: withheld with its reason, then pressed", async () => {
    await showCanvas(page);
    const run = page.getByTestId("toolbar-run");
    await expect(run).toHaveAttribute("aria-disabled", "true");
    const reason = await run.getAttribute("title");
    await run.focus();
    await page.keyboard.press("Enter");
    return `withheld, "${reason ?? "no reason given"}"`;
  });
  await journey.step("issues-after-run", "The Issues drawer after Run was pressed", async () => {
    // Pressing a withheld Run opens the drawer on the model checks; the toggle is pressed only if it did not.
    if (!(await page.getByTestId("issues-home").isVisible())) await page.getByTestId("issues-drawer-toggle").click();
  });
  await clearOverlays(page);
  await journey.step("run-outcome", "What the Solve panel says after Run", async () => { await openWorkspaceSection(page, "solve"); });
  await clearOverlays(page);
  await journey.step("results-after-run", "Results after Run", async () => { await openWorkspaceSection(page, "results"); });
  await journey.step("report-after-run", "The Report page after Run", async () => { await openWorkspaceSection(page, "report"); });
  journey.finish();
});

test("04 edit a model: a node, a support and a load on the demonstration model", async ({ page }) => {
  const journey = new Journey(page, 4, "edit-model", "Editing: change a value on a node, a support and a load case, then undo");
  await open(page);
  await journey.step("tree", "The model tree", async () => { await showModelTree(page); });
  await journey.step("select-node", "A node selected, with the inspector", async () => {
    await selectTreeEntity(page, "node", "node:N-110");
    await ensureInspectorExpanded(page);
  });
  await journey.step("node-task", "The inspector's Task tab for the node", async () => {
    await page.getByTestId("property-inspector").getByRole("tab", { name: "Task", exact: true }).click();
  });
  await journey.step("node-task-started", "An edit started on the node", async () => { await page.getByTestId("inspector-start-task").click(); });
  await journey.scrolled("node-task-started", "The node edit", 2, INSPECTOR);
  await journey.step("select-support", "A support selected, with the inspector", async () => {
    const cancel = page.getByTestId("cancel-editor-intent");
    if (await cancel.isVisible()) await cancel.click();
    await selectTreeEntity(page, "support", "support:S-120");
    await page.getByTestId("property-inspector").getByRole("tab", { name: "Properties", exact: true }).click();
  });
  await journey.scrolled("select-support", "The support's properties", 2, INSPECTOR);
  await journey.step("select-load", "A load case selected, with the inspector", async () => { await selectTreeEntity(page, "load", "load:L-100"); });
  await journey.step("grid", "The model as a grid", async () => { await page.getByRole("button", { name: "Grid", exact: true }).first().click(); });
  await journey.step("table-view", "Table view", async () => { await page.getByTestId("view-switch-table").click(); });
  await journey.step("model-view", "Model view", async () => { await page.getByTestId("view-switch-model").click(); });
  await journey.step("viewport-selection", "The view's More menu opened", async () => {
    await page.getByTestId("viewport-more").click();
  });
  await journey.step("review-changes", "Review changes, with nothing queued", async () => {
    await page.getByTestId("view-switch-both").click();
    await openWorkspaceSection(page, "operations");
  });
  journey.finish();
});

test("05 loads: define cases and combinations (DEL-07-06 AC-007, every required analysis)", async ({ page }) => {
  const journey = new Journey(page, 5, "loads", "Loads: the page an engineer uses to define cases, loads and combinations");
  await open(page);
  await journey.step("loads-stage", "The Loads stage on the demonstration model", async () => { await page.getByTestId("rail-stage-loads").click(); });
  await journey.scrolled("loads-stage", "The Loads stage", 2);
  const loads = page.getByTestId("load-case-manager");
  const caseRows = loads.getByTestId("load-case-manager-cases").locator('button[data-testid^="load-manager-case-"]');
  for (const testId of await caseRows.evaluateAll((rows) => rows.map((row) => row.getAttribute("data-testid") ?? ""))) {
    const id = testId.replace("load-manager-case-", "");
    await journey.step(`case-${id.replace(/[^A-Za-z0-9-]+/g, "-")}`, `The case ${id} chosen in the list`, async () => {
      await loads.getByTestId(testId).click();
      await loads.getByTestId("load-manager-selected-case").scrollIntoViewIfNeeded();
    });
  }
  await journey.step("load-edit", "A load row chosen: its magnitude edit and delete open in place", async () => {
    await caseRows.first().click();
    await loads.locator('[data-testid^="load-manager-primitive-"]').first().click();
    await loads.getByTestId("load-manager-selected-primitive").scrollIntoViewIfNeeded();
  });
  await journey.step("add-load", "Add load, with the selected case already chosen", async () => {
    await loads.getByTestId("load-manager-add-load").click();
    await loads.getByTestId("load-manager-add-load-form").scrollIntoViewIfNeeded();
  });
  await journey.step("pressure-and-conditions", "The case's Pressure and Conditions sections opened", async () => {
    await loads.getByTestId("load-manager-add-load-cancel").click();
    for (const section of ["load-case-section-pressure", "load-case-section-conditions"]) {
      const details = loads.getByTestId(section);
      if (!(await details.evaluate((element) => (element as HTMLDetailsElement).open))) await details.locator(":scope > summary").click();
    }
    await loads.getByTestId("load-case-section-pressure").scrollIntoViewIfNeeded();
  });
  await journey.scrolled("pressure-and-conditions", "The Pressure and Conditions sections", 2);
  await journey.step("combination", "A combination chosen: its terms, basis and delete", async () => {
    await loads.locator('[data-testid^="load-manager-combination-select-"]').first().click();
    await loads.getByTestId("load-manager-selected-combination").scrollIntoViewIfNeeded();
  });
  await journey.step("new-case", "New case", async () => { await loads.getByTestId("load-manager-new-case").click(); });
  await journey.step("new-combination", "New combination", async () => {
    await loads.getByTestId("load-manager-create-load-cancel").click();
    await loads.getByTestId("load-manager-new-combination").click();
  });
  await journey.step("templates", "The Templates command opened", async () => {
    await loads.getByTestId("load-manager-create-combination-cancel").click();
    await loads.getByTestId("load-manager-templates").click();
  });
  await journey.step("seismic-template", "The three-axis static seismic template", async () => {
    await loads.getByTestId("load-manager-template-seismic").click();
  });
  await journey.scrolled("seismic-template", "The seismic template", 2);
  await journey.step("analysis-settings", "Analysis settings opened at the foot of the page", async () => {
    await loads.getByTestId("load-manager-seismic-template-cancel").click();
    const settings = loads.getByTestId("load-manager-analysis-settings");
    await settings.locator(":scope > summary").click();
    await settings.scrollIntoViewIfNeeded();
  });
  journey.finish();
});

test("06 solve and read results (DEL-07-06 AC-007, review and export results)", async ({ page }) => {
  const journey = new Journey(page, 6, "solve-and-results", "Solve and results: run, then find the largest displacement and support load");
  await open(page);
  await journey.step("run", "Run pressed on the demonstration model", async () => { await page.getByTestId("toolbar-run").click(); });
  await journey.step("analyze-page", "The Analyze page after Run", async () => { await openWorkspaceSection(page, "solve"); });
  await journey.scrolled("analyze-page", "The Analyze page");
  await journey.step("bundled-reference", "The bundled reference results, the only results the browser build shows", async () => {
    await page.getByTestId("workspace-section-solve").getByRole("button", { name: "Inspect bundled reference", exact: true }).click();
    await expect(page.getByTestId("historical-run-context")).toBeVisible();
  });
  await journey.scrolled("bundled-reference", "The bundled reference results", 6);
  await journey.step("key-results", "Key results over the results", async () => { await page.getByTestId("key-results-open").click(); });
  await journey.step("key-results-over-insert", "Key results with the insert controls behind it", async () => { await page.getByTestId("command-bar").hover({ force: true }); });
  await clearOverlays(page);
  await journey.step("check-model", "Analyze > Check Model", async () => { await menu(page, "analyze", "analyze.check-model"); });
  await journey.scrolled("check-model", "Check Model", 2, ISSUES);
  await clearOverlays(page);
  await journey.step("rule-checks", "Analyze > Rule Checks", async () => { await menu(page, "analyze", "analyze.rule-checks"); });
  await journey.step("new-blank-after-results", "A new blank project after viewing results: what stays behind", async () => { await newBlankProject(page); });
  journey.finish();
});

test("07 user rule pack (DEL-07-06 AC-007)", async ({ page }) => {
  const journey = new Journey(page, 7, "rule-pack", "Rule pack: bring a private rule pack into the local store and apply it");
  await open(page);
  await journey.step("rules-page", "The Rules page", async () => { await page.getByTestId("rail-page-rules").click(); });
  await journey.step("new-draft", "A new rule pack: its parts closed", async () => { await page.getByTestId("rule-pack-new-draft").click(); });
  // Each part of the pack opens in place; picture each form, one part open at a time.
  const parts = [
    ["loadCases", "load-cases", "Load cases this pack needs"],
    ["categories", "categories", "Stress categories"],
    ["inputs", "inputs", "Inputs and limits"],
    ["formula", "formula", "Formula"],
    ["checks", "checks", "Checks"]
  ] as const;
  let previous: string | null = null;
  for (const [key, step, note] of parts) {
    await journey.step(`part-${step}`, `The pack's part opened: ${note}`, async () => {
      if (previous) await page.getByTestId(`rule-pack-part-${previous}`).locator(":scope > summary").click();
      const part = page.getByTestId(`rule-pack-part-${key}`);
      await part.locator(":scope > summary").click();
      await part.evaluate((element) => element.scrollIntoView({ block: "start" }));
    });
    await journey.scrolled(`part-${step}`, `The ${note} part`, 3);
    previous = key;
  }
  await journey.step("check-more", "A check's further settings opened", async () => {
    const more = page.getByTestId("rule-pack-check-more").first();
    await more.locator(":scope > summary").click();
    await more.evaluate((element) => element.scrollIntoView({ block: "start" }));
  });
  await journey.scrolled("check-more", "A check's further settings", 2);
  await journey.step("libraries-page", "The Libraries page", async () => { await page.getByTestId("rail-page-libraries").click(); });
  await journey.step("library-sample", "Libraries with the invented sample loaded", async () => { await page.getByTestId("library-load-template").click(); });
  await journey.scrolled("library-sample", "The library sample");
  journey.finish();
});

test("08 save, close and resume (DEL-07-06 AC-007)", async ({ page }) => {
  const journey = new Journey(page, 8, "save-and-resume", "Save and resume: save the project, list it, open it again, and its saved states");
  await open(page);
  await journey.step("file-menu", "The File menu", async () => { await menu(page, "file"); });
  await journey.step("saved", "File > Save Local Project", async () => { await page.getByTestId("menu-item-file.save-local").click(); });
  await journey.step("project-page", "The Project page after saving", async () => { await openWorkspaceSection(page, "project"); });
  await journey.scrolled("project-page", "The Project page", 4);
  await journey.step("list-local", "File > Open Local Project…: the Project page with its saved projects", async () => { await menu(page, "file", "file.list-local"); });
  // The browser preview keeps saved projects in the page itself: a reload discards the only copy, so the page asks
  // first (DEL-07-11 REQ-006). The journey answers that prompt on purpose, and the step fails if none came.
  await journey.step("reopened", "The application opened again in the same browser", async () => {
    let asked: string | null = null;
    const answer = async (dialog: import("@playwright/test").Dialog) => {
      asked = dialog.type();
      if (dialog.type() === "beforeunload") await dialog.accept();
      else await dialog.dismiss();
    };
    page.on("dialog", answer);
    try {
      await open(page);
    } finally {
      page.off("dialog", answer);
    }
    if (asked !== "beforeunload") throw new Error(`the page did not ask before reloading (dialog: ${asked ?? "none"}), though its own store held the saved project`);
    return "the page asked before reloading, since its own store held the only copy of the saved project; the prompt was accepted";
  });
  await journey.step("open-local", "File > Open Most Recent Local Project", async () => { await menu(page, "file", "file.open-local"); });
  journey.finish();
});

/** Opens the application on another model in place of its demonstration model, as the e2e suite does. */
async function openModel(page: Page, model: unknown): Promise<void> {
  const body = `const model=${JSON.stringify(model)};\nexport { model as default };`;
  await page.route(/(?:invented_demo_model-[^/]+\.js|fixtures\/product_preview\/invented_demo_model\.json)(?:\?.*)?$/, async (route) => {
    await route.fulfill({ status: 200, contentType: "application/javascript", body });
  });
  await open(page);
}

/** Selects an entity by its label on the canvas, or by the tree when its label is not drawn. */
async function selectInView(page: Page, type: "node" | "pipe" | "support" | "component", id: string): Promise<string | void> {
  const label = page.getByTestId(`viewport-select-${id}`);
  if (await label.isVisible()) {
    await label.click();
    return;
  }
  await showModelTree(page);
  await selectTreeEntity(page, type, id);
  await page.getByTestId("view-switch-model").click();
  return "its label was not drawn, so it was selected in the tree";
}

/** Checks every drawn label's pointer target (at least 24 by 24, uncovered) and says so in the note. */
async function labelTargets(page: Page, found?: string | void): Promise<string> {
  await page.waitForTimeout(350);
  const witness = await expectViewportLabelTargets(page);
  const toggle = ((await page.getByTestId("toggle-viewport-labels").textContent()) ?? "").trim();
  const checked = `${witness.length} labels drawn, each target at least 24 by 24 CSS px and uncovered; the toggle reads "${toggle}"`;
  return found ? `${found}; ${checked}` : checked;
}

/** Where an authored point is drawn on the canvas, in page pixels. */
async function canvasPointOf(page: Page, authoredPoint: { x: number; y: number; z: number }): Promise<{ x: number; y: number }> {
  return page.evaluate((authoredPoint) => {
    const api = (globalThis as any).__openPipeStressUiDiagnosticsV1;
    const current = api.readCurrent();
    if ("status" in current.viewport || current.model.generation === null) throw new Error("the view is unavailable");
    const projected = api.projectAuthoredPoint({ modelGeneration: current.model.generation, cameraSequence: current.viewport.camera.sequence, authoredPoint });
    if (projected.status !== "available" || !projected.insideCanvasCss) throw new Error("the point is outside the canvas");
    const bounds = document.querySelector('[data-testid="viewport-canvas"] canvas')!.getBoundingClientRect();
    return { x: bounds.left + projected.canvasCssPoint.x, y: bounds.top + projected.canvasCssPoint.y };
  }, authoredPoint);
}

async function orbit(page: Page): Promise<void> {
  const box = await page.getByTestId("viewport-canvas").boundingBox();
  if (!box) throw new Error("the canvas has no box");
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.6);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.75, box.y + box.height * 0.45, { steps: 12 });
  await page.mouse.up();
}

test("09 the 3D view: controls, fit, standard views, labels", async ({ page }) => {
  const journey = new Journey(page, 9, "view", "The 3D view: its controls, the model kept in view, the standard views and the labels");
  const demo = JSON.parse(readFileSync(new URL("../../../fixtures/product_preview/invented_demo_model.json", import.meta.url), "utf8"));
  await open(page);
  await journey.step("first-open", "The application as first opened: the demonstration model fitted in the view", async () => labelTargets(page));
  await journey.step("model-view", "Model view: the canvas alone", async () => { await page.getByTestId("view-switch-model").click(); });
  for (const view of ["front", "top", "side", "isometric"] as const) {
    await journey.step(`view-${view}`, `The ${view} view, from the canvas's view controls`, async () => {
      await page.getByTestId(`viewport-view-${view}`).click();
    });
  }
  await journey.step("orbited", "The view orbited by a drag on the canvas: no standard view is pressed", async () => orbit(page));
  await journey.step("fit-after-orbit", "Fit Model after the orbit: the model reframed, the direction the person looked from kept", async () => {
    await page.getByTestId("viewport-fit-model").click();
  });
  await journey.step("view-restored", "Isometric pressed again: the standard view restored and shown pressed", async () => {
    await page.getByTestId("viewport-view-isometric").click();
  });
  await journey.step("canvas-click", "A click on the canvas itself at node N-120's drawn point, not on a label: what it picks is selected, the view still fitted", async () => {
    const node = demo.nodes.find((candidate: { id: string }) => candidate.id === "node:N-120") ?? demo.nodes[0];
    const point = await canvasPointOf(page, node.position);
    const onCanvas = await page.evaluate(({ x, y }) => document.elementFromPoint(x, y)?.closest('[data-testid="viewport-canvas"]') !== null, point);
    await page.mouse.click(point.x, point.y);
    await page.waitForTimeout(200);
    const selection = await page.locator(".shell-status-selection").first().getAttribute("title").catch(() => null);
    const picked = `the click selected ${selection ?? "nothing named in the status bar"}`;
    return onCanvas ? picked : `a label lay over the node's point, so the click went to it; ${picked}`;
  });
  await journey.step("canvas-resized", "The window 120 px shorter: the canvas shorter by as much, the model refitted to it, still wholly in view, Isometric still pressed", async () => {
    // A change of canvas that is the same at every width: the window itself. (Model view docks the
    // inspector, and Both view at narrow widths lays the inspector over the canvas, so neither is a
    // resize of the canvas alone.) The step asserts the canvas really changed before the picture;
    // the window is restored after it.
    const size = async () => page.getByTestId("viewport-canvas").evaluate((element) => {
      const box = element.getBoundingClientRect();
      return { width: Math.round(box.width), height: Math.round(box.height) };
    });
    const before = await size();
    const window = page.viewportSize();
    if (!window) throw new Error("the window has no size");
    await page.setViewportSize({ width: window.width, height: window.height - 120 });
    await expect.poll(async () => before.height - (await size()).height).toBeGreaterThanOrEqual(100);
    await expect(page.getByTestId("viewport-view-isometric")).toHaveAttribute("aria-pressed", "true");
    const after = await size();
    return `the canvas went from ${before.width} by ${before.height} to ${after.width} by ${after.height}; Isometric still pressed`;
  });
  // The window restored for the pictures that follow.
  {
    const window = page.viewportSize();
    if (window) await page.setViewportSize({ width: window.width, height: window.height + 120 });
  }
  await journey.step("more-menu", "The bar's More open as a second row, with a control in it on; Fit and the views uncovered", async () => {
    await page.getByTestId("viewport-more").click();
    const menuPanel = page.getByTestId("viewport-more-menu");
    await expect(menuPanel).toBeVisible();
    const measure = menuPanel.getByRole("button", { name: "Measure", exact: true });
    const axes = menuPanel.getByRole("combobox", { name: "Element axes" });
    if (await axes.count()) await axes.selectOption("local");
    else if (await measure.count()) await measure.click();
    else return "every group fits in the bar at this size; More holds Fit Visible";
  });
  {
    const menuPanel = page.getByTestId("viewport-more-menu");
    const axes = menuPanel.getByRole("combobox", { name: "Element axes" });
    const measure = menuPanel.getByRole("button", { name: "Measure", exact: true });
    if (await axes.count()) await axes.selectOption("off");
    if (await measure.count() && await measure.getAttribute("aria-pressed") === "true") await measure.click();
    await page.keyboard.press("Escape");
  }
  await journey.step("selection-label", "A pipe selected from its label: its label emphasised", async () => labelTargets(page, await selectInView(page, "pipe", "pipe:P-120")));
  await journey.step("isolate", "Isolate: the selection drawn, the rest dimmed, and the quiet line says so", async () => {
    await (await viewportControl(page, page.getByRole("button", { name: "Isolate", exact: true }))).click();
    await page.keyboard.press("Escape");
    await expect(page.getByTestId("viewport-isolated-count")).toBeVisible();
  });
  await journey.step("hidden-show-all", "Hide: the pipe hidden, and the quiet line's Show all", async () => {
    await (await viewportControl(page, page.getByRole("button", { name: "Show all", exact: true }))).click();
    await page.keyboard.press("Escape");
    await selectInView(page, "pipe", "pipe:P-120");
    await (await viewportControl(page, page.getByRole("button", { name: "Hide", exact: true }))).click();
    await page.keyboard.press("Escape");
    await expect(page.getByTestId("viewport-hidden-count")).toBeVisible();
  });
  await page.getByTestId("viewport-hidden-count").click();
  await journey.step("measure-armed", "Measure armed: the quiet line says what it waits for", async () => {
    await (await viewportControl(page, page.getByRole("button", { name: "Measure", exact: true }))).click();
    await expect(page.getByTestId("viewport-measure-prompt")).toBeVisible();
  });
  {
    await (await viewportControl(page, page.getByRole("button", { name: "Measure", exact: true }))).click();
    if (await page.getByTestId("viewport-more-menu").count()) await page.keyboard.press("Escape");
  }
  await journey.step("box-select-beside-label", "Box Select: a box drawn from just beside a label, inside its target's margin", async () => {
    await (await viewportControl(page, page.getByTestId("viewport-box-select"))).click();
    if (await page.getByTestId("viewport-more-menu").count()) await page.keyboard.press("Escape");
    const label = page.locator(".viewport-selection-layer .viewport-select-target:not([style*='visibility: hidden'])").first();
    const plate = await label.boundingBox();
    if (!plate) throw new Error("no label is drawn");
    await page.mouse.move(plate.x + plate.width / 2, plate.y - 2);
    await page.mouse.down();
    await page.mouse.move(plate.x + plate.width / 2 - 140, plate.y + 110, { steps: 8 });
    await expect(page.locator(".viewport-box-rect")).toBeVisible();
  });
  await page.mouse.up();
  await (await viewportControl(page, page.getByTestId("viewport-box-select"))).click();
  if (await page.getByTestId("viewport-more-menu").count()) await page.keyboard.press("Escape");
  await journey.step("dark", "The view in the dark theme (View > Dark)", async () => {
    await page.emulateMedia({ colorScheme: "dark" });
    await menu(page, "view", "view.theme.dark");
  });
  await menu(page, "view", "view.theme.system");
  await page.emulateMedia({ colorScheme: null });

  const reference = JSON.parse(readFileSync(new URL("../../../fixtures/reference_system/reference_system.json", import.meta.url), "utf8"));
  await journey.step("reference-system", "The reference system: its boundary nodes named first, and the Labels toggle's count", async () => {
    await openModel(page, reference);
    await page.getByTestId("view-switch-model").click();
    return labelTargets(page);
  });
  await journey.step("reference-system-both", "The reference system in Both view, beside the table", async () => {
    await page.getByTestId("view-switch-both").click();
    return labelTargets(page);
  });
  await journey.step("reference-system-front", "The reference system from the front", async () => {
    await page.getByTestId("view-switch-model").click();
    await page.getByTestId("viewport-view-front").click();
  });
  await journey.step("reference-system-selected", "The reference system with a node selected: its label emphasised and drawn", async () => {
    await page.getByTestId("viewport-view-isometric").click();
    const node = reference.nodes[Math.floor(reference.nodes.length / 2)];
    return labelTargets(page, await selectInView(page, "node", node.id));
  });
  journey.finish();
});

const PROJECT = "project:invented-demo-loop-01";

/** Applies the first queued change or batch from Review changes, and returns to the model. */
async function applyFirstQueued(page: Page): Promise<void> {
  await openWorkspaceSection(page, "operations");
  const apply = page.locator('[data-testid^="apply-intent-"], [data-testid^="apply-batch-"]').first();
  await expect(apply).toBeEnabled();
  await apply.click();
  await showModelTree(page);
}

async function clearTreeFilter(page: Page): Promise<void> {
  const filter = page.getByTestId("model-tree-filter-input");
  if (await filter.isVisible() && await filter.inputValue()) await filter.fill("");
}

/** The demonstration model's node positions, read from its maintained fixture. */
const DEMO = JSON.parse(readFileSync(path.resolve(import.meta.dirname, "../../../fixtures/product_preview/invented_demo_model.json"), "utf8")) as {
  nodes: Array<{ id: string; position: { x: number; y: number; z: number } }>;
  supports: Array<{ id: string; node: string }>;
};
function placeOf(type: "node" | "support", id: string) {
  const nodeId = type === "node" ? id : DEMO.supports.find((support) => support.id === id)?.node;
  return DEMO.nodes.find((node) => node.id === nodeId)?.position ?? null;
}

/** The canvas point, in page pixels, where the view draws a model point now; null when it is off the canvas. */
async function canvasPoint(page: Page, at: { x: number; y: number; z: number }): Promise<{ x: number; y: number } | null> {
  await page.waitForTimeout(300);
  return page.evaluate((authoredPoint) => {
    const api = (globalThis as unknown as { __openPipeStressUiDiagnosticsV1?: { readCurrent(): any; projectAuthoredPoint(request: unknown): any } }).__openPipeStressUiDiagnosticsV1; // eslint-disable-line @typescript-eslint/no-explicit-any
    if (!api) return null;
    const current = api.readCurrent();
    if ("status" in current.viewport || current.model.generation === null) return null;
    const projected = api.projectAuthoredPoint({ modelGeneration: current.model.generation, cameraSequence: current.viewport.camera.sequence, authoredPoint });
    if (projected.status !== "available" || !projected.insideCanvasCss) return null;
    const bounds = document.querySelector('[data-testid="viewport-canvas"] canvas')!.getBoundingClientRect();
    return { x: bounds.left + projected.canvasCssPoint.x, y: bounds.top + projected.canvasCssPoint.y };
  }, at);
}

/**
 * Selects an entity elsewhere than the tree, as a person does: a click on the canvas at its place,
 * kept only when the status bar then names that entity. Where the click at that place picks
 * another entity drawn there (a node and its supports share a place), the entity is chosen from a
 * row of the grid instead. Either way the status bar names it before the journey goes on.
 */
async function selectElsewhere(page: Page, type: "node" | "support", id: string): Promise<string | void> {
  const status = page.getByTestId("status-selection");
  await showCanvas(page);
  const at = placeOf(type, id);
  const point = at ? await canvasPoint(page, at) : null;
  if (point) {
    await page.mouse.click(point.x, point.y);
    await page.waitForTimeout(200);
    if ((await status.innerText()).includes(`${type}: ${id}`)) return;
  }
  await showModelTree(page);
  await page.getByTestId("layout-mode-grid").click();
  const family = page.getByTestId(`entity-grid-type-${type}s`);
  if (await family.isVisible()) await family.click();
  else await page.getByTestId("entity-grid-family").selectOption(`${type}s`);
  await page.getByTestId(`entity-grid-row-${type}-${id.replace(/[^a-zA-Z0-9:_-]+/g, "-")}`).click();
  await expect(status).toContainText(`${type}: ${id}`);
  await page.getByTestId("layout-mode-tree").click();
  return point
    ? "a click on the canvas at its place picked another entity drawn there, so it was chosen from a row of the grid"
    : "its place was off the canvas, so it was chosen from a row of the grid";
}

/** A selection, and the inspector scrolled to its end. */
async function pictureSelection(journey: Journey, step: string, note: string, select: () => Promise<void | string>): Promise<void> {
  await journey.step(step, note, select);
  await journey.scrolled(step, note, 6, INSPECTOR);
}

test("10 inspector: what the inspector shows for each kind of selection", async ({ page }) => {
  const journey = new Journey(page, 10, "inspector", "Inspector: each kind of selection on the demonstration model, the inspector to its end, and the tree after a selection in the view");
  await open(page);
  await showModelTree(page);
  await ensureInspectorExpanded(page);
  const pick = (type: Parameters<typeof selectTreeEntity>[1], id: string) => async () => { await selectTreeEntity(page, type, id); await ensureInspectorExpanded(page); };
  await pictureSelection(journey, "project", "The project selected in the tree", pick("project", PROJECT));
  await pictureSelection(journey, "node-corner", "A node at a corner (node:N-120, two pipes at a right angle, supports on it)", pick("node", "node:N-120"));
  await pictureSelection(journey, "node-corner-bend-marker", "A node at a corner with a bend marker (node:N-110)", pick("node", "node:N-110"));
  await pictureSelection(journey, "node-end", "A node at the end of the run (node:N-100, one pipe: not a corner)", pick("node", "node:N-100"));
  await pictureSelection(journey, "pipe", "A pipe selected (pipe:P-110)", pick("pipe", "pipe:P-110"));
  await pictureSelection(journey, "support", "A support selected (support:S-120, a guide)", pick("support", "support:S-120"));
  await pictureSelection(journey, "component", "A component selected (component:C-130, a valve)", pick("component", "component:C-130"));
  await pictureSelection(journey, "component-bend", "A bend marker selected (component:C-110)", pick("component", "component:C-110"));
  await pictureSelection(journey, "load", "A load case selected (load:L-100)", pick("load", "load:L-100"));
  await pictureSelection(journey, "material", "A material selected", pick("material", "material:invented-carbon-steel"));
  await pictureSelection(journey, "several", "Several things selected: two nodes and a support, by Ctrl or Cmd and a click in the tree", async () => {
    await showModelTree(page);
    await clearTreeFilter(page);
    await page.getByTestId("tree-row-node-node%3AN-100").click();
    await page.getByTestId("tree-row-node-node%3AN-110").click({ modifiers: ["ControlOrMeta"] });
    await page.getByTestId("tree-row-support-support%3AS-120").click({ modifiers: ["ControlOrMeta"] });
    await ensureInspectorExpanded(page);
  });
  await journey.step("tree-after-view-selection", "The tree after a selection in the 3D view: node:N-100 chosen in the tree, then support:S-130 clicked in the view", async () => {
    await showModelTree(page);
    await clearTreeFilter(page);
    await page.getByTestId("tree-row-node-node%3AN-100").click();
    return selectElsewhere(page, "support", "support:S-130");
  });
  journey.finish();
});

test("11 inspector actions: creation forms, the bend at a corner, settings, the tree following the view, the panes", async ({ page }) => {
  const journey = new Journey(page, 11, "inspector-actions", "Inspector actions: a creation form from its command, the bend at a corner, settings, the tree following the view, the inspector closed, the dark theme");
  await open(page);
  await showModelTree(page);
  await ensureInspectorExpanded(page);
  await journey.step("insert-support", "Insert > Support with node:N-130 selected: the support form", async () => {
    await selectTreeEntity(page, "node", "node:N-130");
    await menu(page, "insert", "insert.support");
    await expect(page.getByTestId("create-support-id")).toBeVisible();
  });
  await journey.scrolled("insert-support", "The support form", 3, INSPECTOR);
  await journey.step("palette-section", "Create section, chosen from the toolbar's command box", async () => {
    await page.getByTestId("toolkit-entry").click();
    await page.getByTestId("toolkit-properties.section").click();
    await expect(page.getByTestId("create-section-id")).toBeVisible();
  });
  await journey.step("palette-material", "Create material, chosen from the toolbar's command box", async () => {
    await page.getByTestId("toolkit-entry").click();
    await page.getByTestId("toolkit-properties.material").click();
    await expect(page.getByTestId("create-material-id")).toBeVisible();
  });
  await journey.step("palette-component", "Components, chosen from the toolbar's command box", async () => {
    await page.getByTestId("toolkit-entry").click();
    await page.getByTestId("toolkit-build.component").click();
    await expect(page.getByTestId("create-component-kind")).toBeVisible();
  });
  await journey.step("bend-on-corner", "node:N-110, a corner: its bend line opened", async () => {
    await showModelTree(page);
    await selectTreeEntity(page, "node", "node:N-110");
    await ensureInspectorExpanded(page);
    const line = page.getByTestId("insert-bend-at-corner-details");
    if (await line.count() === 0) return "there is no closed line for the bend; the form stands open";
    if (!(await line.evaluate((element) => (element as HTMLDetailsElement).open))) await line.locator(":scope > summary").click();
    await page.getByTestId("insert-bend-at-corner-form").scrollIntoViewIfNeeded();
  });
  await journey.scrolled("bend-on-corner", "The bend at a corner", 2, INSPECTOR);
  await journey.step("bend-absent-end", "node:N-100, the end of the run: no bend offered", async () => {
    await selectTreeEntity(page, "node", "node:N-100");
    await ensureInspectorExpanded(page);
  });
  await journey.step("settings-closed", "The project selected: its settings lines closed", async () => {
    await selectTreeEntity(page, "project", PROJECT);
    await ensureInspectorExpanded(page);
    for (const id of ["model-settings-details", "project-units-details"]) {
      const details = page.getByTestId(id);
      if (await details.evaluate((element) => (element as HTMLDetailsElement).open)) await details.locator(":scope > summary").click();
    }
  });
  await journey.step("settings-open", "The project's Model settings line opened", async () => {
    const details = page.getByTestId("model-settings-details");
    if (!(await details.evaluate((element) => (element as HTMLDetailsElement).open))) await details.locator(":scope > summary").click();
    await details.scrollIntoViewIfNeeded();
  });
  await journey.scrolled("settings-open", "Model settings", 2, INSPECTOR);
  await journey.step("tree-group-closed-view-selection", "The Supports group closed in the tree, then support:S-130 clicked in the view", async () => {
    await showModelTree(page);
    await clearTreeFilter(page);
    const group = page.getByTestId("tree-group-Supports");
    if (await group.getAttribute("aria-expanded") === "true") await group.click();
    return selectElsewhere(page, "support", "support:S-130");
  });
  await journey.step("tree-filtered-view-selection", "support:S-120 selected outside the tree, then the tree filtered to pipes: the tree says the selection is filtered out", async () => {
    const found = await selectElsewhere(page, "support", "support:S-120");
    await showModelTree(page);
    await page.getByTestId("model-tree-filter-input").fill("pipe");
    await expect(page.getByTestId("model-tree-selection-filtered")).toBeVisible();
    return found;
  });
  await journey.step("inspector-closed-model-view", "The Model view, then the toolbar's Inspector control pressed", async () => {
    await clearTreeFilter(page);
    await page.getByTestId("view-switch-model").click();
    const toggle = page.getByTestId("toggle-inspector");
    if (await toggle.isDisabled() || await toggle.getAttribute("aria-disabled") === "true") {
      return `the Inspector control is disabled, "${(await toggle.getAttribute("title")) ?? "no reason given"}"`;
    }
    await toggle.click();
  });
  await journey.step("both-view-tree", "The Both view, with the way to the tree and table", async () => {
    await page.getByTestId("view-switch-both").click();
    const toggle = page.getByTestId("toggle-inspector");
    if (await toggle.getAttribute("aria-expanded") !== "true" && !(await toggle.isDisabled())) await toggle.click();
  });
  await journey.step("dark-theme", "A pipe selected in the dark theme", async () => {
    await page.emulateMedia({ colorScheme: "dark" });
    await menu(page, "view", "view.theme.dark");
    await showModelTree(page);
    await selectTreeEntity(page, "pipe", "pipe:P-120");
    await ensureInspectorExpanded(page);
  });
  await menu(page, "view", "view.theme.system");
  await page.emulateMedia({ colorScheme: null });
  await journey.step("straight-run-built", "A straight run built with the Node and Pipe tools: node:N-150 joins two collinear pipes and carries nothing", async () => {
    await showCanvas(page);
    for (const [id, z] of [["node:N-150", "4.0"], ["node:N-160", "5.8"]] as const) {
      const idField = page.getByTestId("viewport-create-node-id");
      // The node tool stays armed after an apply; the command then toggles it.
      if (!await idField.isVisible()) await page.getByTestId("command-node").click();
      await idField.fill(id);
      await page.getByTestId("viewport-create-node-label").fill(id);
      await page.getByTestId("viewport-create-node-x").fill("7.6");
      await page.getByTestId("viewport-create-node-y").fill("2.4");
      await page.getByTestId("viewport-create-node-z").fill(z);
      await page.getByTestId("viewport-create-node-provenance").fill(INVENTED);
      await page.getByTestId("queue-explicit-node-intent").click();
      await page.getByTestId("apply-reviewed-draft").click();
    }
    for (const [id, from, to] of [["pipe:P-150", "node:N-140", "node:N-150"], ["pipe:P-160", "node:N-150", "node:N-160"]] as const) {
      if (!await page.getByTestId("viewport-create-pipe-id").isVisible()) await page.getByTestId("command-pipe").click();
      await page.getByTestId("viewport-create-pipe-id").fill(id);
      await page.getByTestId("viewport-create-pipe-label").fill(id);
      await chooseVirtualTarget(page, "viewport-create-pipe-from", from);
      await page.getByRole("radio", { name: "Existing node", exact: true }).check();
      await chooseVirtualTarget(page, "viewport-create-pipe-to", to);
      await chooseVirtualTarget(page, "viewport-create-pipe-material", "material:invented-carbon-steel");
      await page.getByTestId("viewport-create-pipe-od").fill("0.168");
      await page.getByTestId("viewport-create-pipe-wall").fill("0.007");
      await page.getByTestId("viewport-create-pipe-yref-x").fill("1");
      await page.getByTestId("viewport-create-pipe-yref-y").fill("0");
      await page.getByTestId("viewport-create-pipe-yref-z").fill("0");
      await page.getByTestId("viewport-create-pipe-provenance").fill(INVENTED);
      await page.getByTestId("queue-explicit-pipe-intent").click();
      await page.getByTestId("apply-reviewed-draft").click();
    }
    if (await page.getByTestId("viewport-create-pipe-id").isVisible()) await page.getByTestId("command-pipe").click();
  });
  await pictureSelection(journey, "node-straight", "node:N-150, on the straight run and carrying nothing, selected in the tree: what the inspector shows for it", async () => {
    await showModelTree(page);
    await clearTreeFilter(page);
    await selectTreeEntity(page, "node", "node:N-150");
    await ensureInspectorExpanded(page);
  });
  await pictureSelection(journey, "section", "A section created from Create section and applied, then selected", async () => {
    await page.getByTestId("toolkit-entry").click();
    await page.getByTestId("toolkit-properties.section").click();
    await page.getByTestId("create-section-id").fill("section:WALK-1");
    await page.getByTestId("create-section-name").fill("Walkthrough section");
    await page.getByTestId("create-section-od").fill("0.168");
    await page.getByTestId("create-section-wall").fill("0.0071");
    await page.getByTestId("create-section-provenance").fill(INVENTED);
    await page.getByTestId("queue-create-section-intent").click();
    await applyFirstQueued(page);
    await showModelTree(page);
    await clearTreeFilter(page);
    await selectTreeEntity(page, "section", "section:WALK-1");
    await ensureInspectorExpanded(page);
  });
  journey.finish();
});

// The reference system (fixtures/reference_system, SPECIFICATION.md §8.3) with RS-HYD as an ordinary
// case: its test mark and its contents use removed, everything else as committed.
const REFERENCE = JSON.parse(readFileSync(path.resolve(import.meta.dirname, "../../../fixtures/reference_system/reference_system.json"), "utf8")) as {
  load_cases: Array<Record<string, unknown> & { id: string }>;
};
function referenceWithoutTestMark(): unknown {
  const model = structuredClone(REFERENCE);
  const hyd = model.load_cases.find((item) => item.id === "load:RS-HYD")!;
  delete hyd.test_condition;
  delete hyd.condition_use;
  return model;
}

test("12 hydrotest: a load case set up as a hydrostatic test through the forms (DEL-07-06 AC-007, every required analysis)", async ({ page }) => {
  const journey = new Journey(page, 12, "hydrotest", "Hydrotest: the reference system's RS-HYD, an ordinary case at the test pressure, marked as a hydrostatic test with its supports held and its test contents chosen, to the model checks for it");
  await openModel(page, referenceWithoutTestMark());
  const loads = page.getByTestId("load-case-manager");
  const chooseHyd = async () => {
    await page.getByTestId("rail-stage-loads").click();
    await loads.getByTestId("load-manager-case-load:RS-HYD").click();
  };
  const openSection = async (id: string) => {
    const details = loads.getByTestId(`load-case-section-${id}`);
    if (!(await details.evaluate((element) => (element as HTMLDetailsElement).open))) await details.locator(":scope > summary").click();
    await details.scrollIntoViewIfNeeded();
  };
  // Applies the queued change in Review changes and stays there, so the picture shows it applied.
  const applyInReview = async () => {
    await openWorkspaceSection(page, "operations");
    const apply = page.locator('[data-testid^="apply-intent-"]').first();
    await expect(apply).toBeEnabled();
    await apply.click();
    await expect(page.locator('[data-testid^="apply-intent-"]')).toHaveCount(0, { timeout: 60000 });
  };
  await journey.step("hyd-case", "RS-HYD chosen in the Loads stage: the selected case's editor, an ordinary case", async () => {
    await chooseHyd();
    await loads.getByTestId("load-manager-selected-case").scrollIntoViewIfNeeded();
  });
  await journey.step("conditions-before", "Conditions of RS-HYD while it is not a test case", async () => { await openSection("conditions"); });
  await journey.step("hydrostatic-test", "The Hydrostatic test section: nothing is chosen", async () => { await openSection("hydrostatic-test"); });
  await journey.step("mark-test", "Hydrostatic test case ticked, and Springs and constant-effort supports held chosen", async () => {
    await loads.getByTestId("load-hydrostatic-test-mark").check();
    await loads.getByTestId("load-hydrostatic-test-held-springs_and_constant_effort").check();
    await loads.getByTestId("load-hydrostatic-test-queue").scrollIntoViewIfNeeded();
  });
  await journey.step("queued-test", "Check and queue test condition: checked by the engine and shown queued in Review changes", async () => {
    await loads.getByTestId("load-hydrostatic-test-queue").click();
    await expect(page.locator('[data-testid^="apply-intent-"]').first()).toBeVisible({ timeout: 60000 });
  });
  await journey.step("applied-test", "Applied in Review changes: the test condition applied, nothing left queued", applyInReview);
  await journey.step("needs-contents", "RS-HYD chosen again: the model check findings that name the test case, each with the engine's code and message", async () => {
    await chooseHyd();
    await openSection("hydrostatic-test");
    await expect(loads.locator('[data-testid="load-hydrostatic-test-finding"][data-code="LOAD_CASE_TEST_CONTENTS_UNSELECTED"]')).toBeVisible({ timeout: 120000 });
    await loads.getByTestId("load-hydrostatic-test-needs").scrollIntoViewIfNeeded();
  });
  await journey.step("conditions-test-case", "Conditions of the test case: the test contents offered, and what is not available and why", async () => { await openSection("conditions"); });
  await journey.step("chosen-contents", "RS-HYD-TEST chosen as the test contents", async () => {
    await loads.getByTestId("load-condition-use-contents").selectOption("RS-HYD-TEST");
    await loads.getByTestId("load-condition-use-queue").scrollIntoViewIfNeeded();
  });
  await journey.step("queued-contents", "Check and queue test contents: checked by the engine and shown queued in Review changes", async () => {
    await loads.getByTestId("load-condition-use-queue").click();
    await expect(page.locator('[data-testid^="apply-intent-"]').first()).toBeVisible({ timeout: 60000 });
  });
  await journey.step("applied-contents", "Applied in Review changes: the test contents applied, nothing left queued", applyInReview);
  await journey.step("needs-none", "RS-HYD chosen again: no finding listed by the model checks names the test case, and the Conditions' engine resolution under it says what the preview does not return", async () => {
    await chooseHyd();
    await openSection("hydrostatic-test");
    await openSection("conditions");
    await expect(loads.getByTestId("load-hydrostatic-test-needs-none")).toBeVisible({ timeout: 120000 });
    await expect(loads.getByTestId("condition-resolution-preview-test-contents")).toBeVisible({ timeout: 60000 });
    await loads.getByTestId("condition-resolution-preview").evaluate((element) => element.scrollIntoView({ block: "end" }));
  });
  await journey.step("issues", "The Issues drawer after both changes were applied", async () => { await page.getByTestId("issues-drawer-toggle").click(); });
  await journey.scrolled("issues", "The Issues drawer", 2, ISSUES);
  journey.finish();
});

test("13 loads choices: Add load moved to another case in its own case picker keeps what was entered", async ({ page }) => {
  const journey = new Journey(page, 13, "loads-choices", "Loads choices: on the reference system, a force entered for RS-SUS in global Z, moved to RS-HYD in the form's own case picker, then queued: the direction, magnitude, unit and node the form holds and the queued load carries");
  await openModel(page, REFERENCE);
  const loads = page.getByTestId("load-case-manager");
  await journey.step("entered", "Add load under RS-SUS: 714.125 N at node RS-210 in global Z", async () => {
    await page.getByTestId("rail-stage-loads").click();
    await loads.getByTestId("load-manager-case-load:RS-SUS").click();
    await loads.getByTestId("load-manager-add-load").click();
    await chooseVirtualTarget(loads, "load-manager-create-primitive-node", "node:RS-210");
    await loads.getByTestId("load-manager-create-primitive-magnitude").fill("714.125");
    await loads.getByTestId("load-manager-create-primitive-direction").selectOption("global_z");
    await loads.getByTestId("load-manager-add-load-form").scrollIntoViewIfNeeded();
  });
  await journey.step("case-picked", "More opened and RS-HYD picked as the load's case: the direction, magnitude, unit and node the form then holds", async () => {
    await loads.getByTestId("load-manager-create-primitive-more").locator(":scope > summary").click();
    await chooseVirtualTarget(loads, "load-manager-create-primitive-load-case", "load:RS-HYD");
    await loads.getByTestId("load-manager-add-load-form").scrollIntoViewIfNeeded();
    return `direction ${await loads.getByTestId("load-manager-create-primitive-direction").inputValue()}`;
  });
  await journey.step("queued", "Queued, and shown in Review changes: the new load as queued", async () => {
    const queue = loads.getByTestId("queue-create-primitive-intent");
    await expect(queue).toBeEnabled({ timeout: 60000 });
    await queue.click();
    await openWorkspaceSection(page, "operations");
    await expect(page.locator('[data-testid^="apply-intent-"]').first()).toBeVisible({ timeout: 60000 });
    return (await page.locator('[data-testid^="operation-apply-row-"]').first().locator("small").textContent())?.trim() ?? "";
  });
  journey.finish();
});

// The reference system with two invented mechanics combinations first in its list, so that when the first is
// deleted the page falls back to the second: Add term's operand and factor chosen under the first, then what the
// form holds and what Queue offers once the first is gone from the model.
function referenceWithTwoMechanicsCombinations(): unknown {
  const model = structuredClone(REFERENCE) as unknown as { combinations?: unknown[] };
  const mechanics = (id: string, label: string) => ({ id, label, basis: "mechanics", terms: [{ load_case: "load:RS-SUS", factor: 1 }], provenance: INVENTED });
  model.combinations = [mechanics("combination:WALK-A", "WALK-A invented"), mechanics("combination:WALK-B", "WALK-B invented"), ...(model.combinations ?? [])];
  return model;
}

test("14 loads choices: Add term's operand when its combination is removed from the model", async ({ page }) => {
  const journey = new Journey(page, 14, "loads-term-operand", "Loads choices: on the reference system with two invented mechanics combinations, Add term's operand load:RS-OPE and factor 7.125 chosen under WALK-A; WALK-A deleted and applied; then what Add term holds and what Queue offers on the combination the page falls back to");
  await openModel(page, referenceWithTwoMechanicsCombinations());
  const loads = page.getByTestId("load-case-manager");
  await journey.step("chosen", "Add term under WALK-A: operand load:RS-OPE and factor 7.125 chosen", async () => {
    await page.getByTestId("rail-stage-loads").click();
    await loads.getByTestId("load-manager-combination-select-combination:WALK-A").click();
    await loads.getByTestId("load-manager-add-term").click();
    await chooseVirtualTarget(loads, "load-manager-create-combination-term-load-case", "load:RS-OPE");
    await loads.getByTestId("load-manager-create-combination-term-factor").fill("7.125");
    await loads.getByTestId("load-manager-add-term-form").scrollIntoViewIfNeeded();
  });
  await journey.step("delete-queued", "WALK-A's delete queued, shown in Review changes", async () => {
    const remove = loads.getByTestId("queue-delete-combination-intent");
    await expect(remove).toBeEnabled({ timeout: 60000 });
    await remove.click();
    await openWorkspaceSection(page, "operations");
    await expect(page.locator('[data-testid^="apply-intent-"]').first()).toBeVisible({ timeout: 60000 });
  });
  await journey.step("delete-applied", "Applied in Review changes: WALK-A is gone from the model", async () => {
    const apply = page.locator('[data-testid^="apply-intent-"]').first();
    await expect(apply).toBeEnabled();
    await apply.click();
    await expect(page.locator('[data-testid^="apply-intent-"]')).toHaveCount(0, { timeout: 60000 });
  });
  await journey.step("form-after-removal", "Add term opened again on the combination the page falls back to: its operand, its factor and Queue", async () => {
    await page.getByTestId("rail-stage-loads").click();
    await loads.getByTestId("load-manager-add-term").click();
    await loads.getByTestId("load-manager-add-term-form").scrollIntoViewIfNeeded();
    const operand = (await loads.getByTestId("load-manager-create-combination-term-load-case").locator(".virtual-target-picker-current").textContent())?.trim();
    const factor = await loads.getByTestId("load-manager-create-combination-term-factor").inputValue();
    const offered = await loads.getByTestId("queue-create-combination-term-intent").isEnabled();
    return `combination ${(await loads.getByTestId("load-manager-create-combination-term-combination").locator(".virtual-target-picker-current").textContent())?.trim()}; operand ${operand}; factor ${factor}; Queue ${offered ? "offered" : "not offered"}`;
  });
  // Queue is pressed only where it is offered; where it is not, the form's own reason stays in the last picture.
  await journey.step("queue-offered", "Queue as offered: where it is enabled, pressed, and Review changes shows the queued term; where it is not, the form says why", async () => {
    const queue = loads.getByTestId("queue-create-combination-term-intent");
    if (await queue.isEnabled()) {
      await queue.click();
      await openWorkspaceSection(page, "operations");
      await expect(page.locator('[data-testid^="apply-intent-"]').first()).toBeVisible({ timeout: 60000 });
      return `queued: ${(await page.locator('[data-testid^="operation-apply-row-"]').first().locator("small").textContent())?.trim()}`;
    }
    await loads.getByTestId("load-manager-create-combination-term-preview").scrollIntoViewIfNeeded();
    return `not offered: ${(await loads.getByTestId("load-manager-create-combination-term-preview").textContent())?.trim()}`;
  });
  // Where Queue was not offered, the operand is chosen again (load:RS-SUS) and the term queued, so Review changes
  // shows what the person chose; where a term was already queued, nothing more is done.
  // WALK-B already has RS-SUS as a term: the picker shows it refused, with the reason (DEL-07-03 REQ-016).
  await journey.step("repeat-refused", "Where Queue was not offered: load:RS-SUS, already a term of WALK-B, searched in the operand picker, and the form's own list of operands not offered, each with its reason", async () => {
    if (await page.locator('[data-testid^="apply-intent-"]').count()) return "a term was already queued in the step before; nothing more is done";
    await page.getByTestId("rail-stage-loads").click();
    const picker = loads.getByTestId("load-manager-create-combination-term-load-case");
    await picker.getByRole("combobox").fill("load:RS-SUS");
    const option = picker.getByRole("option", { name: /load:RS-SUS$/ });
    const refused = loads.getByTestId("load-manager-create-combination-term-refused");
    await refused.scrollIntoViewIfNeeded();
    return `option: ${(await option.isDisabled()) ? "disabled" : "enabled"}; the form says: ${(await refused.textContent())?.trim()}`;
  });
  await journey.step("operand-chosen-again", "Where Queue was not offered: load:RS-SAM, not a term of WALK-B, chosen as the operand, queued, and Review changes shows the queued term", async () => {
    if (await page.locator('[data-testid^="apply-intent-"]').count()) return "a term was already queued in the step before; nothing more is done";
    await page.getByTestId("rail-stage-loads").click();
    await chooseVirtualTarget(loads, "load-manager-create-combination-term-load-case", "load:RS-SAM");
    const queue = loads.getByTestId("queue-create-combination-term-intent");
    await expect(queue).toBeEnabled();
    await queue.click();
    await openWorkspaceSection(page, "operations");
    await expect(page.locator('[data-testid^="apply-intent-"]').first()).toBeVisible({ timeout: 60000 });
    return `queued: ${(await page.locator('[data-testid^="operation-apply-row-"]').first().locator("small").textContent())?.trim()}`;
  });
  journey.finish();
});
