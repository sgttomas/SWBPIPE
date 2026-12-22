// DEL-07-11 REQ-002 (the silent Apply), at the property inspector's Task Apply: every outcome its paths can reach is said
// by its footer in Agent 0's words, the field by its label as the Property list shows it; the task and what was entered
// are kept after any outcome that did not apply; an applied change closes the task with focus on a stable control and
// no message; and focus is never left on the body. (3511/3512: before, a failure to run here said nothing anywhere.)
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { buildBlankLocalModelDocument } from "../../test-support/pressureFreeBlank";
import type { EditorOperationIntent, OperationOutcome, PreviewModel } from "../../types";
import { DisplayUnitsProvider } from "../display-units";
import type { ApplyOutcome } from "../workspace/applyOutcome";
import { APPLIED, expectBroughtIntoViewOnce, expectFindingsInPopover, expectPopoverByKeyboard, expectPopoverClosedToDetails, expectWindowDetailsByKeyboard, finding, refusedWith, stubPopoverApi, watchScrollIntoView, WINDOW } from "../../test-support/applyOutcomes";
import { entityKey } from "../workspace/selectionState";
import { changeFormControl } from "../../test-support/workspaceTestControls";
import { PropertyInspector } from "./PropertyInspector";

afterEach(cleanup);

/** Invented model: every entity and value is synthetic test input. */
function inventedModel(): PreviewModel {
  const model = buildBlankLocalModelDocument(new Date("2026-01-01T00:00:00Z"));
  model.project.units = { length: "mm", force: "N", pressure: "MPa", temperature: "C", angle: "rad" };
  model.nodes = [{ id: "node:A", label: "Node A", position: { x: 0, y: 0, z: 0 }, provenance: "invented node" }];
  return model;
}

let finish!: (outcome: ApplyOutcome) => void;
function mount(outcomes: Record<string, OperationOutcome> = {}) {
  const apply = vi.fn((_intent: EditorOperationIntent) => new Promise<ApplyOutcome>((resolve) => { finish = resolve; }));
  const props = { model: inventedModel(), selection: { type: "node", id: "node:A" } as const, onQueueIntent: vi.fn(), onApplyIntent: apply, operationOutcomes: outcomes };
  const view = render(<DisplayUnitsProvider initialPreference="SI"><PropertyInspector {...props} /></DisplayUnitsProvider>);
  fireEvent.click(screen.getByRole("tab", { name: "Task" }));
  fireEvent.click(screen.getByTestId("inspector-start-task"));
  fireEvent.change(screen.getByTestId("editor-intent-value"), { target: { value: "Renamed node" } });
  return { apply, view, props };
}
async function press(outcome: ApplyOutcome) {
  const { apply } = mount();
  const button = screen.getByTestId("apply-editor-intent-inline");
  button.focus();
  fireEvent.click(button);
  // While it runs the session disables Apply; a disabled control loses focus to the body.
  act(() => { button.blur(); });
  expect(document.activeElement).toBe(document.body);
  await act(async () => finish(outcome));
  return apply;
}
const line = () => screen.getByTestId("inspector-apply-outcome-line").textContent;

describe("the property inspector's Apply, said at its footer", () => {
  it.each([
    ["refused, one finding", refusedWith(finding("OP-VALUE-NOT-POSITIVE", "Replacement value `0` for `label` must be greater than zero.", "Provide a positive value.")),
      "Not applied: the engine refused the change to Name. Provide a positive value.", "OP-VALUE-NOT-POSITIVE"],
    ["refused, several findings", refusedWith(finding("A", "a"), finding("B", "b"), finding("C", "c")), "Not applied: the engine refused the change to Name for 3 reasons.", null],
    ["failed to run", { kind: "failed", failure: "Error: The model hash could not be computed." } as ApplyOutcome,
      "Not applied: SWBPIPE could not run this change, and the model is unchanged. Apply again.", null],
    ["overtaken", { kind: "overtaken", by: "model" } as ApplyOutcome, "Not applied: the model changed while this change was being checked. Apply again.", null],
    ["the window's state", WINDOW,
      "This window can no longer check or apply a change to the model. Reload the window or restart SWBPIPE.", null],
    ["busy", { kind: "busy" } as ApplyOutcome, "Another operation is running. Apply again when it finishes.", null],
    ["overtaken by Batch review's Clear", { kind: "overtaken", by: "cleared", control: "changes-and-batches" } as ApplyOutcome,
      "Not applied: pending changes and batches were cleared while this was being applied. Apply again.", null],
    ["overtaken by the ledger's Clear", { kind: "overtaken", by: "cleared", control: "operations" } as ApplyOutcome,
      "Not applied: pending operations were cleared while this was being applied. Apply again.", null]
  ])("%s: an alert by the footer, the task and the entered value kept, focus back on Apply", async (_name, outcome, expected, code) => {
    await press(outcome);
    const region = screen.getByTestId("inspector-apply-outcome");
    expect(region.querySelector("[role=alert]")).not.toBeNull();
    expect(line()).toBe(expected);
    expect(screen.queryByTestId("inspector-apply-outcome-code")?.textContent ?? null).toBe(code);
    expect(screen.getByTestId("editor-intent-value")).toHaveValue("Renamed node");
    expect(screen.getByTestId("inspector-frozen-task-target")).toHaveTextContent("node: node:A");
    expect(document.activeElement).toBe(screen.getByTestId("apply-editor-intent-inline"));
    // The region sits inside the task's footer, with its actions (Agent 0's ruling on the region in view).
    expect(screen.getByTestId("task-action-footer").contains(region)).toBe(true);
  });

  it("the engine's findings word for word behind Details, the path included", async () => {
    await press(refusedWith(finding("OP-VALUE-NOT-POSITIVE", "Replacement value `0` for `modifiers.sif_user_value.value` must be greater than zero.", "Provide a positive value.")));
    expect(screen.getByTestId("inspector-apply-outcome-details")).toHaveTextContent("OP-VALUE-NOT-POSITIVE (blocking): Replacement value `0` for `modifiers.sif_user_value.value` must be greater than zero. Provide a positive value.");
  });

  it("the region sits inside the sticky Task footer, directly above its buttons, bounded with its own scroll; the scroll call runs and focus stays on Apply (Agent 0's ruling on the region in view)", async () => {
    const watch = watchScrollIntoView();
    try {
      await press(refusedWith(finding("A", "a")));
      const footer = screen.getByTestId("task-action-footer");
      const region = screen.getByTestId("inspector-apply-outcome");
      const apply = screen.getByTestId("apply-editor-intent-inline");
      expect(footer.firstElementChild).toBe(region);
      expect(apply.parentElement).toBe(footer);
      expect(region.compareDocumentPosition(apply) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
      expectBroughtIntoViewOnce(watch, "inspector-apply-outcome", apply);
    } finally { watch.restore(); }
    // jsdom has no layout: the footer's stickiness and the region's bound and own scroll are read from the stylesheet.
    const css = readFileSync(path.join(path.dirname(fileURLToPath(import.meta.url)), "../../styles.css"), "utf8");
    const rule = (selector: string) => css.match(new RegExp(`^${selector.replace(/[.>]/g, (c) => `\\${c}`)} \\{([^}]*)\\}`, "m"))?.[1] ?? "";
    expect(rule(".task-action-footer")).toMatch(/position: sticky; bottom: 0;/);
    const own = rule(".task-action-footer > .apply-outcome");
    expect(own).toMatch(/grid-column: 1 \/ -1;/);
    // Its own scroll is now Details' (the one construction, below); the region clips.
    // Bounded: at most 12rem (192 px), at most 30vh, and at most what the Inspector's pane leaves (F1, measured below).
    expect(own).toMatch(/max-height: min\(12rem, 30vh, var\(--inspector-outcome-cap, 12rem\)\);/);
  });

  it("the window's state: the edit's own native sentence behind Details, reached and opened by keyboard (Agent 0's ruling on commit 17)", async () => {
    await press(WINDOW);
    expectWindowDetailsByKeyboard("inspector-apply-outcome");
  });

  it("applied: the task closes, nothing is said, and focus goes to a stable control, never the body", async () => {
    await press(APPLIED);
    expect(screen.getByTestId("inspector-task-empty")).toBeInTheDocument();
    expect(screen.queryByTestId("inspector-apply-outcome")).toBeNull();
    expect(document.activeElement).toBe(screen.getByTestId("inspector-start-task"));
  });

  it("applied with warnings: the task closes, and the warnings stay in the Task view until Close or a new task (item 5)", async () => {
    await press({ ...APPLIED, warnings: [finding("OP-WARN", "Check the elevation.", "", "warning")], resultsCleared: true } as ApplyOutcome);
    expect(screen.getByTestId("inspector-task-empty")).toBeInTheDocument();
    const region = screen.getByTestId("inspector-apply-outcome");
    expect(region.querySelector("[role=status]")).not.toBeNull();
    expect(line()).toBe("Applied, with 1 warning from the engine. The solve results were cleared; run the model again.");
    expect(screen.getByTestId("inspector-apply-outcome-details")).toHaveTextContent("OP-WARN (warning): Check the elevation.");
    expect(document.activeElement).toBe(region);
    fireEvent.click(screen.getByTestId("inspector-start-task"));
    expect(screen.queryByTestId("inspector-apply-outcome")).toBeNull();
  });

  it("applied with warnings: Close dismisses them and returns focus to a stable control", async () => {
    await press({ ...APPLIED, warnings: [finding("OP-WARN", "Check the elevation.", "", "warning")] } as ApplyOutcome);
    fireEvent.click(screen.getByTestId("inspector-apply-outcome-close"));
    expect(screen.queryByTestId("inspector-apply-outcome")).toBeNull();
    expect(document.activeElement).toBe(screen.getByTestId("inspector-start-task"));
  });

  it("a caller's own throw is said as a failure to run, never swallowed", async () => {
    mount();
    const apply = vi.fn(async () => { throw new Error("invented"); });
    cleanup();
    render(<DisplayUnitsProvider initialPreference="SI"><PropertyInspector model={inventedModel()} selection={{ type: "node", id: "node:A" }} onQueueIntent={vi.fn()} onApplyIntent={apply} /></DisplayUnitsProvider>);
    fireEvent.click(screen.getByRole("tab", { name: "Task" }));
    fireEvent.click(screen.getByTestId("inspector-start-task"));
    fireEvent.change(screen.getByTestId("editor-intent-value"), { target: { value: "Renamed node" } });
    await act(async () => { fireEvent.click(screen.getByTestId("apply-editor-intent-inline")); });
    expect(line()).toBe("Not applied: SWBPIPE could not run this change, and the model is unchanged. Apply again.");
  });

  it("another change started there clears the region: another field, Cancel", async () => {
    await press({ kind: "busy" });
    fireEvent.click(screen.getByTestId("cancel-editor-intent"));
    expect(screen.queryByTestId("inspector-apply-outcome")).toBeNull();
  });

  it("an Apply's outcome is not shown again as a validation (A3: 'validate-only; no accepted model mutation' is gone for an apply)", async () => {
    const { apply, view, props } = mount();
    fireEvent.click(screen.getByTestId("apply-editor-intent-inline"));
    await act(async () => finish({ kind: "busy" }));
    const intent = apply.mock.calls[0][0];
    const outcome = (mode: "apply" | "validate_only") => ({ mode, operation_id: intent.operation_id, change_id: intent.change.change_id, change_kind: intent.change.change_kind,
      target_object_type: intent.target.object_type, target_ref: intent.target.ref,
      validation: { application_status: "blocked", schema_validation: "passed", unit_validation: "not_required", before_state_validation: "matched" }, diff_preview: [], diagnostics: [] }) as unknown as OperationOutcome;
    const show = (mode: "apply" | "validate_only") => view.rerender(<DisplayUnitsProvider initialPreference="SI"><PropertyInspector {...props} operationOutcomes={{ [intent.operation_id]: outcome(mode) }} /></DisplayUnitsProvider>);
    show("validate_only");
    expect(screen.getByTestId("editor-intent-inline-validation")).toBeInTheDocument();
    show("apply");
    expect(screen.queryByTestId("editor-intent-inline-validation")).toBeNull();
    expect(screen.queryByText(/validate-only; no accepted model mutation/)).toBeNull();
  });
});

describe("round one: the Inspector's applied outcomes kept, and its Close never on a disabled control", () => {
  it("B2 (Agent 0's word): info findings only: Applied., kept with them behind Details", async () => {
    await press({ ...APPLIED, info: [finding("OP-INFO", "Noted for the record.", "", "info")] } as ApplyOutcome);
    expect(line()).toBe("Applied.");
    expect(screen.getByTestId("inspector-apply-outcome-details")).toHaveTextContent("OP-INFO (info): Noted for the record.");
  });
  it("nit 2: a notice of a failure after publication is kept with no warnings", async () => {
    await press({ ...APPLIED, notice: "The viewport did not retire its box gesture: invented." } as ApplyOutcome);
    expect(line()).toBe("Applied.");
    expect(screen.getByTestId("inspector-apply-outcome-details")).toHaveTextContent("The viewport did not retire its box gesture: invented.");
  });
  it("nit 1: under a multi-selection, Close returns focus to the Task view, never to the disabled Start task or the body", async () => {
    const { view, props } = mount();
    fireEvent.click(screen.getByTestId("apply-editor-intent-inline"));
    await act(async () => finish({ ...APPLIED, warnings: [finding("OP-W", "Warn", "", "warning")] } as ApplyOutcome));
    const keyA = entityKey({ type: "node", id: "node:A" });
    const keyB = entityKey({ type: "node", id: "node:B" });
    view.rerender(<DisplayUnitsProvider initialPreference="SI"><PropertyInspector {...props}
      selectionState={{ orderedKeys: [keyA, keyB], primaryKey: keyA, focusKey: keyA, rangeAnchorKey: null, preparationEpoch: 1 }} /></DisplayUnitsProvider>);
    expect(screen.getByTestId("inspector-start-task")).toBeDisabled();
    fireEvent.click(screen.getByTestId("inspector-apply-outcome-close"));
    expect(document.activeElement).toBe(screen.getByTestId("editor-intent-panel"));
  });
});

describe("F1 (Agent 0's rulings after the fourth and fifth launches): the footer region's cap comes from the Inspector's pane", () => {
  // jsdom has no layout: the heights are given as the fifth launch measured them (3620: a 171 px pane with 10 px of top
  // padding, tabs 36 px, the footer 135 px around an 83 px region). What only a launch shows is the drawn result.
  const sizes = (pane: () => number) => {
    const rect = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      const height = this.classList.contains("inspector-view-tabs") ? 36 : this.classList.contains("task-action-footer") ? 135 : this.classList.contains("apply-outcome") ? 83 : 0;
      return { x: 0, y: 0, top: 0, left: 0, right: 0, bottom: height, width: 0, height, toJSON: () => ({}) } as DOMRect;
    });
    const client = vi.spyOn(Element.prototype, "clientHeight", "get").mockImplementation(function (this: Element) {
      return (this as HTMLElement).dataset?.testid === "inspector-pane" ? pane() : 0;
    });
    return () => { rect.mockRestore(); client.mockRestore(); };
  };
  it("the cap is what the pane leaves after its top padding, its tabs and the footer's padding, gap and buttons; in a pane too short, the buttons win", async () => {
    let pane = 171;
    const restore = sizes(() => pane);
    try {
      let finishHere!: (outcome: ApplyOutcome) => void;
      render(<DisplayUnitsProvider initialPreference="SI"><div data-testid="inspector-pane" style={{ overflowY: "auto", paddingTop: "10px" }}>
        <PropertyInspector model={inventedModel()} selection={{ type: "node", id: "node:A" }} onQueueIntent={vi.fn()}
          onApplyIntent={() => new Promise<ApplyOutcome>((resolve) => { finishHere = resolve; })} /></div></DisplayUnitsProvider>);
      fireEvent.click(screen.getByRole("tab", { name: "Task" }));
      fireEvent.click(screen.getByTestId("inspector-start-task"));
      fireEvent.change(screen.getByTestId("editor-intent-value"), { target: { value: "Renamed node" } });
      fireEvent.click(screen.getByTestId("apply-editor-intent-inline"));
      await act(async () => finishHere(refusedWith(finding("A", "a", "Do b."))));
      const footer = screen.getByTestId("task-action-footer");
      // 171 - 10 (the pane's top padding) - 36 (tabs) - (135 - 83) (the footer's padding, gap and buttons) - 1 = 72 px:
      // the footer (72 + 52 = 124 px) then starts at the tabs' end and ends at the pane's (3620: 641 and 766).
      expect(footer.style.getPropertyValue("--inspector-outcome-cap")).toBe("72px");
      pane = 60;
      act(() => { window.dispatchEvent(new Event("resize")); });
      expect(footer.style.getPropertyValue("--inspector-outcome-cap")).toBe("0px");
      fireEvent.click(screen.getByTestId("inspector-apply-outcome-close"));
      expect(footer.style.getPropertyValue("--inspector-outcome-cap")).toBe("");
    } finally { restore(); }
  });
});

describe("one construction wherever the region has a cap (Agent 0's ruling after the fifth launch): the first line never scrolls", () => {
  it("in the DOM the first line is outside Details, and the stylesheet scrolls only Details, its button pinned, the region itself clipped", async () => {
    await press(refusedWith(finding("A", "a", "Do b.")));
    const region = screen.getByTestId("inspector-apply-outcome");
    const details = screen.getByTestId("inspector-apply-outcome-details");
    const line = region.querySelector(".apply-outcome-text")!;
    expect(details.contains(line)).toBe(false);
    expect(line.compareDocumentPosition(details) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    const css = readFileSync(path.join(path.dirname(fileURLToPath(import.meta.url)), "../../styles.css"), "utf8");
    for (const capped of [".task-action-footer > .apply-outcome", ".engineering-table.bounded > .apply-outcome"]) {
      // Every rule whose selector list names this selector exactly, their declarations joined.
      const rule = (tail: string) => [...css.matchAll(/([^{}]+)\{([^}]*)\}/g)]
        .filter((match) => match[1].split(",").map((selector) => selector.replace(/\/\*[\s\S]*?\*\//g, "").trim()).includes(capped + tail))
        .map((match) => match[2]).join(" ");
      expect(rule("")).toMatch(/flex-direction: column;[^}]*overflow: hidden;/);
      expect(rule(" > .apply-outcome-text")).toMatch(/flex: 0 0 auto;/);
      expect(rule(" > .apply-outcome-details")).toMatch(/min-height: 0; overflow-y: auto;/);
      expect(rule(" > .apply-outcome-details > summary")).toMatch(/position: sticky; top: 0;/);
    }
  });
});

describe("B3' (round one's second reader; Agent 0): an Apply's outcome belongs to its press", () => {
  it("a refusal is said by its Apply after typing while it was pending, and what was typed stays", async () => {
    mount();
    fireEvent.click(screen.getByTestId("apply-editor-intent-inline"));
    fireEvent.change(screen.getByTestId("editor-intent-value"), { target: { value: "Typed while pending" } });
    await act(async () => finish(refusedWith(finding("OP-A", "a", "Do b."))));
    expect(line()).toBe("Not applied: the engine refused the change to Name. Do b.");
    expect(screen.getByTestId("editor-intent-value")).toHaveValue("Typed while pending");
  });
  it("an applied result's findings are said by its Apply after typing, the task kept open with what was typed", async () => {
    mount();
    fireEvent.click(screen.getByTestId("apply-editor-intent-inline"));
    fireEvent.change(screen.getByTestId("editor-intent-value"), { target: { value: "Typed while pending" } });
    await act(async () => finish({ ...APPLIED, warnings: [finding("OP-WARN", "Check the elevation.", "", "warning")] } as ApplyOutcome));
    expect(line()).toBe("Applied, with 1 warning from the engine.");
    expect(screen.getByTestId("inspector-apply-outcome-details")).toHaveTextContent("OP-WARN (warning): Check the elevation.");
    expect(screen.getByTestId("editor-intent-value")).toHaveValue("Typed while pending");
    expect(screen.queryByTestId("inspector-task-empty")).toBeNull();
  });
});

// Agent 0's rulings after the stopped last launch (journey 36 at 1280×800, picture 3619): the Inspector's pane there is
// about 140 px; its tabs 28 px, the footer's padding, gap and buttons 52 px, and the region's first line three lines
// (54 px), Details' button 18 px and Close 26 px. jsdom has no layout: those heights are given; the drawn result is the
// relaunch's.
const at3619 = (pane: () => number, regionContent = () => 80) => {
  const rect = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    const height = this.classList.contains("inspector-view-tabs") ? 28 : this.classList.contains("task-action-footer") ? 115
      : this.classList.contains("apply-outcome") ? 63 : this.classList.contains("apply-outcome-text") ? 54
      : this.tagName === "SUMMARY" ? 18 : this.classList.contains("apply-outcome-close") ? 26
      : this.tagName === "P" && this.parentElement?.tagName === "DETAILS" ? 16 : 0;
    return { x: 0, y: 0, top: 0, left: 0, right: 0, bottom: height, width: 0, height, toJSON: () => ({}) } as DOMRect;
  });
  const client = vi.spyOn(Element.prototype, "clientHeight", "get").mockImplementation(function (this: Element) {
    return (this as HTMLElement).dataset?.testid === "inspector-pane" ? pane() : 0;
  });
  const scroll = vi.spyOn(Element.prototype, "scrollHeight", "get").mockImplementation(function (this: Element) {
    return this.classList.contains("apply-outcome") ? regionContent() : 0;
  });
  return () => { rect.mockRestore(); client.mockRestore(); scroll.mockRestore(); };
};
async function pressInPane(outcome: ApplyOutcome, scrollTop = 5, paddingBottom = "0px") {
  let finishHere!: (result: ApplyOutcome) => void;
  const view = render(<DisplayUnitsProvider initialPreference="SI"><div data-testid="inspector-pane" style={{ overflowY: "auto", paddingTop: "10px", paddingBottom }}>
    <PropertyInspector model={inventedModel()} selection={{ type: "node", id: "node:A" }} onQueueIntent={vi.fn()}
      onApplyIntent={() => new Promise<ApplyOutcome>((resolve) => { finishHere = resolve; })} /></div></DisplayUnitsProvider>);
  const pane = screen.getByTestId("inspector-pane");
  let top = scrollTop;
  Object.defineProperty(pane, "scrollTop", { configurable: true, get: () => top, set: (value: number) => { top = value; } });
  fireEvent.click(screen.getByRole("tab", { name: "Task" }));
  fireEvent.click(screen.getByTestId("inspector-start-task"));
  fireEvent.change(screen.getByTestId("editor-intent-value"), { target: { value: "Renamed node" } });
  const again = async (result: ApplyOutcome) => {
    fireEvent.click(screen.getByTestId("apply-editor-intent-inline"));
    await act(async () => finishHere(result));
  };
  await again(outcome);
  return { pane, view, again, scrollTop: () => top };
}
const tabs = () => screen.getByRole("tablist", { name: "Inspector views" });
const footer = () => screen.getByTestId("task-action-footer");
const cap = () => footer().style.getPropertyValue("--inspector-outcome-cap");

describe("the floor (Agent 0's ruling after the stopped last launch, (a)): the Inspector's region is never capped below its first line, Details and Close", () => {
  it("where the floor does not fit the pane, the tabs scroll with the form and Close sits on Details' row; the form moves by at most the tabs' height; the document's order is unchanged", async () => {
    const restore = at3619(() => 141);
    try {
      const { scrollTop } = await pressInPane(refusedWith(finding("A", "a", "Do b.")));
      // 141 - 10 (padding) - 28 (tabs) - 52 (the footer's padding, gap and buttons) - 1 = 50 px, under the floor of
      // 54 + 18 + 26 = 98 px. With the tabs' 28 px: 78 px; Close on Details' row: a floor of 54 + 26 = 80 px.
      expect(footer().dataset.outcomeTight).toBe("true");
      expect(tabs().classList.contains("scrolls-with-form")).toBe(true);
      expect(cap()).toBe("80px");
      // The form scrolled by 23 px, no more than the tabs' 28, so the tabs leave the pane's top.
      expect(scrollTop()).toBe(28);
      // The keyboard's order is the document's, unchanged: the tabs before the region, the region before the buttons;
      // the tabs stay reachable.
      const region = screen.getByTestId("inspector-apply-outcome");
      for (const tab of screen.getAllByRole("tab")) {
        expect(tab.compareDocumentPosition(region) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
        expect(tab.tabIndex).toBe(0);
        expect(tab.closest("[hidden], [inert]")).toBeNull();
      }
      expect(region.compareDocumentPosition(screen.getByTestId("apply-editor-intent-inline")) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
      expect(region.nextElementSibling).toBe(screen.getByTestId("queue-editor-intent"));
      expect([...region.children].filter((child) => !child.hasAttribute("popover")).map((child) => child.className)).toEqual(["apply-outcome-text", "apply-outcome-details", "apply-outcome-close"]);
      // Focus moving into Details or Close scrolls neither the form nor the region (what is drawn is the relaunch's).
      act(() => screen.getByTestId("inspector-apply-outcome-details").querySelector("summary")!.focus());
      act(() => screen.getByTestId("inspector-apply-outcome-close").focus());
      expect(scrollTop()).toBe(28);
      expect(region.scrollTop).toBe(0);
      // Closing the region moves nothing, and the tabs are sticky again.
      fireEvent.click(screen.getByTestId("inspector-apply-outcome-close"));
      expect(scrollTop()).toBe(28);
      expect(footer().dataset.outcomeTight).toBeUndefined();
      expect(tabs().classList.contains("scrolls-with-form")).toBe(false);
    } finally { restore(); }
  });
  it("where the floor fits, nothing changes from before: the tabs stay sticky, Close keeps its own row, the form does not move", async () => {
    const restore = at3619(() => 300);
    try {
      const { scrollTop } = await pressInPane(refusedWith(finding("A", "a", "Do b.")));
      expect(footer().dataset.outcomeTight).toBeUndefined();
      expect(tabs().classList.contains("scrolls-with-form")).toBe(false);
      expect(cap()).toBe(`${300 - 10 - 28 - 52 - 1}px`);
      expect(scrollTop()).toBe(5);
    } finally { restore(); }
  });
  it("the condition is the measured pane's, not the window's, and is measured again on every change", async () => {
    let pane = 300;
    const restore = at3619(() => pane);
    try {
      const height = window.innerHeight;
      await pressInPane(refusedWith(finding("A", "a", "Do b.")));
      expect(footer().dataset.outcomeTight).toBeUndefined();
      pane = 141;
      act(() => { window.dispatchEvent(new Event("resize")); });
      expect(window.innerHeight).toBe(height);
      expect(footer().dataset.outcomeTight).toBe("true");
      expect(cap()).toBe("80px");
      pane = 300;
      act(() => { window.dispatchEvent(new Event("resize")); });
      expect(footer().dataset.outcomeTight).toBeUndefined();
      expect(tabs().classList.contains("scrolls-with-form")).toBe(false);
    } finally { restore(); }
  });
  it("the stylesheet: the tabs lose only their stickiness, and Close takes the end of Details' row, only in that state", () => {
    const css = readFileSync(path.join(path.dirname(fileURLToPath(import.meta.url)), "../../styles.css"), "utf8");
    expect(css).toMatch(/^\.inspector-view-tabs\.scrolls-with-form \{ position: relative; \}/m);
    expect(css).toMatch(/^\.task-action-footer\[data-outcome-tight="true"\] > \.apply-outcome > \.apply-outcome-close \{ grid-column: 2; grid-row: 2; \}/m);
    expect(css).toMatch(/^\.task-action-footer\[data-outcome-tight="true"\] > \.apply-outcome > \.apply-outcome-text \{ grid-column: 1 \/ -1; \}/m);
  });
});

describe("the relaunch at e94b243977: Apply is never left below the Inspector's pane", () => {
  // The web view holds a sticky box inside the pane's content box and leaves one taller than that box where it lies: the
  // record had the footer at 605-764 px in a pane at 574-744 px, 159 px tall where the content box was 150 px.
  it("the room is measured within the pane's content box, both its paddings taken off", async () => {
    let pane = 171;
    const restore = at3619(() => pane);
    try {
      await pressInPane(refusedWith(finding("A", "a", "Do b.")), 5, "10px");
      // 171 - 10 - 10 (both paddings) - 28 - 52 - 1 = 70 px, under the floor of 98 px: the tight form, capped at its
      // floor of 98 px (both the room with the tabs' height, 98, and the tight floor, 80, considered).
      expect(footer().dataset.outcomeTight).toBe("true");
      expect(cap()).toBe("98px");
      pane = 300;
      act(() => { window.dispatchEvent(new Event("resize")); });
      expect(footer().dataset.outcomeTight).toBeUndefined();
      expect(cap()).toBe(`${300 - 10 - 10 - 28 - 52 - 1}px`);
    } finally { restore(); }
  });
  it("where the buttons row lies below the pane, the form scrolls just far enough to bring Apply inside it; where it is inside, nothing moves", async () => {
    let applyBottom = 754;
    // How far the pane has scrolled from the 40 px it starts at.
    const scrolled = () => ((document.querySelector('[data-testid="inspector-pane"]') as HTMLElement | null)?.scrollTop ?? 40) - 40;
    const sizes = at3619(() => 141);
    // The pane at 574-744 px (as at e94b243977); Apply's bottom moves up as the pane scrolls.
    const rect = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      const id = (this as HTMLElement).dataset?.testid;
      const box = id === "inspector-pane" ? { top: 574, bottom: 744 } : id === "apply-editor-intent-inline" ? { top: applyBottom - 27 - scrolled(), bottom: applyBottom - scrolled() }
        : { top: 0, bottom: this.classList.contains("inspector-view-tabs") ? 28 : this.classList.contains("task-action-footer") ? 115 : this.classList.contains("apply-outcome") ? 63
          : this.classList.contains("apply-outcome-text") ? 54 : this.tagName === "SUMMARY" ? 18 : this.classList.contains("apply-outcome-close") ? 26 : 0 };
      return { x: 0, y: box.top, top: box.top, left: 0, right: 0, bottom: box.bottom, width: 0, height: box.bottom - box.top, toJSON: () => ({}) } as DOMRect;
    });
    try {
      const shown = await pressInPane(refusedWith(finding("A", "a", "Do b.")), 40);
      // The tabs were already out of view (40 > 28): the form moved only to bring Apply's bottom (754) to the pane's (744).
      expect(shown.scrollTop()).toBe(50);
      cleanup();
      applyBottom = 730;
      const inside = await pressInPane(refusedWith(finding("A", "a", "Do b.")), 40);
      expect(inside.scrollTop()).toBe(40);
    } finally { rect.mockRestore(); sizes(); }
  });
});

describe("the Inspector-step launch at ef03fe1683: the floor is read from the region as drawn, in the form it is drawn in", () => {
  // The record: in the tight form the region drew 103 px of content under a cap of 96, clipping Details and Close; its
  // parts summed (the first line, then Details and Close on one row) said less. Here the tight form draws 103 px while
  // its parts sum to 80 (54 + 26), and the normal form draws 121 px.
  it("the tight form's cap is never below the tight form's own drawn height, read once that form is drawn", async () => {
    const restore = at3619(() => 141, () => (document.querySelector('[data-outcome-tight="true"]') ? 103 : 121));
    try {
      await pressInPane(refusedWith(finding("A", "a", "Do b.")));
      // 141 - 10 - 28 - 52 - 1 = 50 px, under the normal form's 121: tight. The room with the tabs' 28 px is 78; the
      // tight form as drawn needs 103.
      expect(footer().dataset.outcomeTight).toBe("true");
      expect(cap()).toBe("103px");
      // Measured again on a change of the pane, it stays the drawn height.
      act(() => { window.dispatchEvent(new Event("resize")); });
      expect(cap()).toBe("103px");
    } finally { restore(); }
  });
  it("a later outcome while the tight form is drawn reads its normal form again before deciding", async () => {
    let normal = 121;
    const restore = at3619(() => 300, () => (document.querySelector('[data-outcome-tight="true"]') ? 103 : normal));
    try {
      const { again } = await pressInPane(refusedWith(finding("A", "a", "Do b.")));
      // 300 - 10 - 28 - 52 - 1 = 209 px holds the normal form's 121: not tight.
      expect(footer().dataset.outcomeTight).toBeUndefined();
      normal = 240;
      await again(refusedWith(finding("B", "b", "Do c.")));
      expect(footer().dataset.outcomeTight).toBe("true");
      expect(cap()).toBe(`${Math.max(209 + 28, 103)}px`);
      normal = 121;
      await again(refusedWith(finding("C", "c", "Do d.")));
      expect(footer().dataset.outcomeTight).toBeUndefined();
      expect(cap()).toBe("209px");
    } finally { restore(); }
  });
});

describe("round two, should-fix 2 (Gemini's probe 2): an open inline Details is not floor", () => {
  it("a resize with Details open inline keeps the normal form where its floor fits", async () => {
    // A 250 px pane leaves 250 - 10 - 28 - 52 - 1 = 159 px; the region with Details closed is 98 px; opened inline, its
    // findings take Close's bottom, and the region's content, to 185 px.
    const open = () => Boolean(document.querySelector(".apply-outcome > details[open]"));
    const rect = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      const content = open() ? 185 : 98;
      const height = this.classList.contains("inspector-view-tabs") ? 28 : this.classList.contains("task-action-footer") ? 52 + content
        : this.classList.contains("apply-outcome") ? content : this.classList.contains("apply-outcome-text") ? 54 : this.tagName === "SUMMARY" ? 18 : 0;
      const top = this.classList.contains("apply-outcome-close") ? content - 26 : 0;
      const bottom = this.classList.contains("apply-outcome-close") ? content : height;
      return { x: 0, y: top, top, left: 0, right: 0, bottom, width: 0, height: bottom - top, toJSON: () => ({}) } as DOMRect;
    });
    const client = vi.spyOn(Element.prototype, "clientHeight", "get").mockImplementation(function (this: Element) {
      return (this as HTMLElement).dataset?.testid === "inspector-pane" ? 250 : 0;
    });
    const scroll = vi.spyOn(Element.prototype, "scrollHeight", "get").mockImplementation(function (this: Element) {
      return this.classList.contains("apply-outcome") ? (open() ? 185 : 98) : 0;
    });
    try {
      await pressInPane(refusedWith(finding("A", "a", "Do b."), finding("B", "b")));
      expect(footer().dataset.outcomeTight).toBeUndefined();
      // No popover API here: Details opens inline.
      fireEvent.click(screen.getByTestId("inspector-apply-outcome-details").querySelector("summary")!);
      expect((screen.getByTestId("inspector-apply-outcome-details") as HTMLDetailsElement).open).toBe(true);
      act(() => { window.dispatchEvent(new Event("resize")); });
      expect(footer().dataset.outcomeTight).toBeUndefined();
      expect(cap()).toBe("159px");
      expect((screen.getByTestId("inspector-apply-outcome-details") as HTMLDetailsElement).open).toBe(true);
    } finally { rect.mockRestore(); client.mockRestore(); scroll.mockRestore(); }
  });
});

describe("Agent 0's condition on 47's reveal: it never scrolls the edited field's label and control both out of view where the pane holds them with Apply", () => {
  // Each element's place is given in the form's own coordinates and drawn at the pane's top (574 px) less its scroll, so
  // the stand-in moves as a scrolled pane does: the field's label at 300-316, its control 318-340, the footer 345-445
  // with Apply at 410-437. From the label's top to Apply's bottom is 137 px, which the 170 px pane can hold.
  // Round two, should-fix 3: the tight form, so the reveal may run. The region (352-400 in the footer) draws 105 px of
  // content in the normal form, more than the 170 px pane leaves (170 - 10 - 28 tabs - 52 - 1 = 79).
  const placed: Record<string, [number, number]> = { "editor-intent-value": [318, 340], "apply-editor-intent-inline": [410, 437] };
  const layout = () => {
    const pane = () => document.querySelector<HTMLElement>('[data-testid="inspector-pane"]');
    const rect = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      const id = (this as HTMLElement).dataset?.testid;
      const value = document.querySelector('[data-testid="editor-intent-value"]');
      const at: [number, number] | null = id === "inspector-pane" ? null : id && placed[id] ? placed[id]
        : this.tagName === "LABEL" && value && this.contains(value) ? [300, 340] : this.classList.contains("task-action-footer") ? [345, 445]
          : this.classList.contains("apply-outcome") ? [352, 400] : this.classList.contains("inspector-view-tabs") ? [0, 28] : null;
      const scroll = pane()?.scrollTop ?? 0;
      const [top, bottom] = id === "inspector-pane" ? [574, 744] : at ? [574 + at[0] - scroll, 574 + at[1] - scroll] : [0, 0];
      return { x: 0, y: top, top, left: 0, right: 0, bottom, width: 0, height: bottom - top, toJSON: () => ({}) } as DOMRect;
    });
    const client = vi.spyOn(Element.prototype, "clientHeight", "get").mockImplementation(function (this: Element) {
      return (this as HTMLElement).dataset?.testid === "inspector-pane" ? 170 : 0;
    });
    const scroll = vi.spyOn(Element.prototype, "scrollHeight", "get").mockImplementation(function (this: Element) {
      return this.classList.contains("apply-outcome") ? 105 : 0;
    });
    return () => { rect.mockRestore(); client.mockRestore(); scroll.mockRestore(); };
  };
  it("scrolled so Apply lies below the pane, the reveal moves the form only by Apply's overshoot, and the label and control stay in view", async () => {
    const restore = layout();
    try {
      // At 220 px the pane shows the form's 220-390: the field is in view, Apply (to 437) is 47 px below it.
      const { pane, scrollTop } = await pressInPane(refusedWith(finding("A", "a", "Do b.")), 220);
      expect(footer().dataset.outcomeTight).toBe("true");
      expect(scrollTop()).toBe(220 + 47);
      const label = screen.getByTestId("editor-intent-value").closest("label")!;
      const inView = (element: Element) => { const box = element.getBoundingClientRect(); const frame = pane.getBoundingClientRect(); return box.top >= frame.top && box.bottom <= frame.bottom; };
      expect(inView(screen.getByTestId("apply-editor-intent-inline"))).toBe(true);
      expect(inView(label)).toBe(true);
      expect(inView(screen.getByTestId("editor-intent-value"))).toBe(true);
    } finally { restore(); }
  });
});

describe("the findings' popover at the Inspector (Agent 0's ruling after the stopped last launch, (b))", () => {
  const several = refusedWith(finding("A", "a", "Do b."), finding("B", "b"), finding("C", "c"));
  it("with too little room under the cap, Details opens the findings in a popover anchored to the region; Escape returns to Details", async () => {
    const api = stubPopoverApi();
    const restore = at3619(() => 141);
    try {
      await pressInPane(several);
      // The cap is 80 px and the region's content 80 px: no room, under three lines of findings.
      fireEvent.click(screen.getByTestId("inspector-apply-outcome-details").querySelector("summary")!);
      expectFindingsInPopover("inspector-apply-outcome");
      expect(api.shown).toEqual([screen.getByTestId("inspector-apply-outcome-popover")]);
      fireEvent.keyDown(screen.getByTestId("inspector-apply-outcome-popover"), { key: "Escape" });
      expectPopoverClosedToDetails("inspector-apply-outcome");
      expect(api.hidden).toContain(screen.getByTestId("inspector-apply-outcome-popover"));
      expect(screen.getByTestId("editor-intent-value")).toHaveValue("Renamed node");
    } finally { restore(); api.restore(); }
  });
  it("the keyboard: Tab to Details, Enter opens, Escape returns", async () => {
    const api = stubPopoverApi();
    const restore = at3619(() => 141);
    try {
      await pressInPane(several);
      expectPopoverByKeyboard("inspector-apply-outcome");
    } finally { restore(); api.restore(); }
  });
  it("round two, should-fix 5: Escape on the region's Close, focus outside the popover, closes it and returns to Details", async () => {
    const api = stubPopoverApi();
    const restore = at3619(() => 141);
    try {
      await pressInPane(several);
      fireEvent.click(screen.getByTestId("inspector-apply-outcome-details").querySelector("summary")!);
      expectFindingsInPopover("inspector-apply-outcome");
      act(() => screen.getByTestId("inspector-apply-outcome-close").focus());
      fireEvent.keyDown(screen.getByTestId("inspector-apply-outcome-close"), { key: "Escape" });
      expectPopoverClosedToDetails("inspector-apply-outcome");
      expect(screen.getByTestId("inspector-apply-outcome")).toBeInTheDocument();
    } finally { restore(); api.restore(); }
  });
  it("the popover's Close and Details pressed again each close it and return to Details", async () => {
    const api = stubPopoverApi();
    const restore = at3619(() => 141);
    try {
      await pressInPane(several);
      const summary = () => screen.getByTestId("inspector-apply-outcome-details").querySelector("summary")!;
      fireEvent.click(summary());
      fireEvent.click(screen.getByTestId("inspector-apply-outcome-popover-close"));
      expectPopoverClosedToDetails("inspector-apply-outcome");
      fireEvent.click(summary());
      expectFindingsInPopover("inspector-apply-outcome");
      act(() => summary().focus());
      fireEvent.click(summary());
      expectPopoverClosedToDetails("inspector-apply-outcome");
    } finally { restore(); api.restore(); }
  });
  it("the region closing closes it: by the region's Close (focus to Apply, as Close does), and by the next press's outcome", async () => {
    const api = stubPopoverApi();
    const restore = at3619(() => 141);
    try {
      const { again } = await pressInPane(several);
      const summary = () => screen.getByTestId("inspector-apply-outcome-details").querySelector("summary")!;
      fireEvent.click(summary());
      const popover = screen.getByTestId("inspector-apply-outcome-popover");
      fireEvent.click(screen.getByTestId("inspector-apply-outcome-close"));
      expect(screen.queryByTestId("inspector-apply-outcome-popover")).toBeNull();
      expect(api.hidden).toContain(popover);
      expect(document.activeElement).toBe(screen.getByTestId("apply-editor-intent-inline"));
      await again(several);
      fireEvent.click(summary());
      expectFindingsInPopover("inspector-apply-outcome");
      await again(refusedWith(finding("D", "d"), finding("E", "e")));
      expect(screen.getByTestId("inspector-apply-outcome-popover").dataset.open).toBeUndefined();
      expect(screen.getByTestId("inspector-apply-outcome-popover").querySelector("p")).toBeNull();
    } finally { restore(); api.restore(); }
  });
  it("the threshold: inline where the room holds all the findings or at least three of their lines; the popover otherwise", async () => {
    const api = stubPopoverApi();
    // The cap is the least of 12rem (192 px), 30vh and the measured 209 px: 192 px.
    const ceiling = Math.min(12 * 16, 0.3 * window.innerHeight, 300 - 10 - 28 - 52 - 1);
    let content = ceiling - 20;
    const restore = at3619(() => 300, () => content);
    try {
      // 20 px of room: one finding of 16 px fits whole, inline.
      await pressInPane(refusedWith(finding("A", "a", "Do b.")));
      const details = () => screen.getByTestId("inspector-apply-outcome-details") as HTMLDetailsElement;
      fireEvent.click(details().querySelector("summary")!);
      expect(details().open).toBe(true);
      expect(screen.getByTestId("inspector-apply-outcome-popover").dataset.open).toBeUndefined();
      cleanup();
      // 20 px of room, three findings (48 px), under three lines (3 x 15.6 px): the popover.
      await pressInPane(several);
      fireEvent.click(details().querySelector("summary")!);
      expectFindingsInPopover("inspector-apply-outcome");
      cleanup();
      // 50 px of room holds three lines: inline.
      content = ceiling - 50;
      await pressInPane(several);
      fireEvent.click(details().querySelector("summary")!);
      expect(details().open).toBe(true);
      expect(api.shown).toHaveLength(1);
    } finally { restore(); api.restore(); }
  });
  it("where the popover API is absent, Details opens the findings inline with its own scroll; it never opens nothing", async () => {
    const restore = at3619(() => 141);
    try {
      await pressInPane(several);
      const details = screen.getByTestId("inspector-apply-outcome-details") as HTMLDetailsElement;
      fireEvent.click(details.querySelector("summary")!);
      expect(details.open).toBe(true);
      expect([...details.querySelectorAll(":scope > p")].map((item) => item.textContent)).toHaveLength(3);
      expect(screen.getByTestId("inspector-apply-outcome-popover").dataset.open).toBeUndefined();
    } finally { restore(); }
  });
});

describe("round two, A2 (Agent 0's words): the Property changed while an Apply was pending", () => {
  it.each([
    ["failed to run", { kind: "failed", failure: "Error: invented failure" },
      "Not applied: SWBPIPE could not run the change to Name, and the model is unchanged. Choose Name and enter the value again to apply it."],
    ["overtaken by the model", { kind: "overtaken", by: "model" },
      "Not applied: the model changed while the change to Name was being checked. Choose Name and enter the value again to apply it."],
    ["overtaken by a Clear", { kind: "overtaken", by: "cleared", control: "operations" },
      "Not applied: pending operations were cleared while the change to Name was being applied. Choose Name and enter the value again to apply it."],
    ["refused", refusedWith(finding("OP-VALUE-NOT-POSITIVE", "m", "Provide a positive value.")),
      "Not applied: the engine refused the change to Name. Provide a positive value."],
    ["applied", APPLIED, "Applied: the change to Name."]
  ])("%s: said by the same Apply, naming the property it was for; the task stays open; on returning, the field holds the model's value", async (_name, outcome, expected) => {
    mount();
    const apply = screen.getByTestId("apply-editor-intent-inline");
    fireEvent.click(apply);
    changeFormControl(screen.getByTestId("editor-intent-field"), { target: { value: "position.x" } });
    await act(async () => finish(outcome as ApplyOutcome));
    expect(line()).toBe(expected);
    expect(screen.getByTestId("apply-editor-intent-inline")).toBe(apply);
    expect(screen.queryByTestId("inspector-task-empty")).toBeNull();
    // "enter the value again": choosing Name again shows the model's value, not the one pressed.
    changeFormControl(screen.getByTestId("editor-intent-field"), { target: { value: "label" } });
    expect(screen.getByTestId("editor-intent-value")).toHaveValue("Node A");
  });
  it("where the Property shown did not change, the words are as before", async () => {
    mount();
    fireEvent.click(screen.getByTestId("apply-editor-intent-inline"));
    await act(async () => finish({ kind: "failed", failure: "Error: invented failure" } as ApplyOutcome));
    expect(line()).toBe("Not applied: SWBPIPE could not run this change, and the model is unchanged. Apply again.");
  });
});

describe("round two, should-fix 3 and the second reader's 8a: the reveal runs only where the floor is not held, after every measure", () => {
  // A pane at 574 px; its height, Apply's place in the form and the region's normal content are given; each element is
  // drawn from its place in the form less the pane's scroll.
  function geometry(sizes: { pane: number; applyBottom: number; normal: number }) {
    const pane = () => document.querySelector<HTMLElement>('[data-testid="inspector-pane"]');
    const rect = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      const id = (this as HTMLElement).dataset?.testid;
      const scroll = pane()?.scrollTop ?? 0;
      const [top, bottom] = id === "inspector-pane" ? [574, 574 + sizes.pane]
        : id === "apply-editor-intent-inline" ? [574 + sizes.applyBottom - 27 - scroll, 574 + sizes.applyBottom - scroll]
          : this.classList.contains("inspector-view-tabs") ? [0, 28] : this.classList.contains("task-action-footer") ? [0, 52 + 60]
            : this.classList.contains("apply-outcome") ? [0, 60] : [0, 0];
      return { x: 0, y: top, top, left: 0, right: 0, bottom, width: 0, height: bottom - top, toJSON: () => ({}) } as DOMRect;
    });
    const client = vi.spyOn(Element.prototype, "clientHeight", "get").mockImplementation(function (this: Element) {
      return (this as HTMLElement).dataset?.testid === "inspector-pane" ? sizes.pane : 0;
    });
    const scroll = vi.spyOn(Element.prototype, "scrollHeight", "get").mockImplementation(function (this: Element) {
      return this.classList.contains("apply-outcome") ? (this.closest('[data-outcome-tight="true"]') ? sizes.normal - 20 : sizes.normal) : 0;
    });
    return () => { rect.mockRestore(); client.mockRestore(); scroll.mockRestore(); };
  }
  it("where the normal form's floor fits, Apply lying below the pane does not scroll the form (Astra's case: 44 px below)", async () => {
    // A 365 px pane leaves 365 - 10 - 28 - 52 - 1 = 274 px for a 124 px floor: the floor is held, so nothing scrolls.
    const restore = geometry({ pane: 365, applyBottom: 40 + 365 + 44, normal: 124 });
    try {
      const { scrollTop } = await pressInPane(refusedWith(finding("A", "a", "Do b.")), 40);
      expect(footer().dataset.outcomeTight).toBeUndefined();
      expect(scrollTop()).toBe(40);
    } finally { restore(); }
  });
  it("a resize that shrinks an already-tight pane reveals Apply again (the second reader's 8a)", async () => {
    const sizes = { pane: 192, applyBottom: 40 + 185, normal: 124 };
    const restore = geometry(sizes);
    try {
      const { scrollTop } = await pressInPane(refusedWith(finding("A", "a", "Do b.")), 40);
      expect(footer().dataset.outcomeTight).toBe("true");
      // Apply at 185 px into a 192 px pane: inside, so nothing moved.
      expect(scrollTop()).toBe(40);
      sizes.pane = 149;
      act(() => { window.dispatchEvent(new Event("resize")); });
      expect(footer().dataset.outcomeTight).toBe("true");
      // Apply's bottom is 36 px below the shrunk pane: the form scrolls by just that.
      expect(scrollTop()).toBe(40 + 36);
    } finally { restore(); }
  });
});

describe("round three, R2 (Gemini's new probe 3): away and back while pending", () => {
  it("the property changed and chosen back before the reply: the moved words, since the choice cleared what was entered", async () => {
    mount();
    fireEvent.click(screen.getByTestId("apply-editor-intent-inline"));
    changeFormControl(screen.getByTestId("editor-intent-field"), { target: { value: "position.x" } });
    changeFormControl(screen.getByTestId("editor-intent-field"), { target: { value: "label" } });
    await act(async () => finish({ kind: "failed", failure: "Error: invented failure" } as ApplyOutcome));
    expect(line()).toBe("Not applied: SWBPIPE could not run the change to Name, and the model is unchanged. Choose Name and enter the value again to apply it.");
    expect(screen.getByTestId("editor-intent-value")).toHaveValue("Node A");
    expect(screen.getByTestId("apply-editor-intent-inline")).toBeDisabled();
  });
});
