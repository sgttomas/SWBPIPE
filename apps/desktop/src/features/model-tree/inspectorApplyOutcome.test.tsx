// DEL-07-11 REQ-002 (the silent Apply), at the property inspector's Task Apply: every outcome its paths can reach is said
// by its footer in Agent 0's words, the field by its label as the Property list shows it; the task and what was entered
// are kept after any outcome that did not apply; an applied change closes the task with focus on a stable control and
// no message; and focus is never left on the body. (3511/3512: before, a failure to run here said nothing anywhere.)
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { buildBlankLocalModelDocument } from "../../services/projectService";
import type { EditorOperationIntent, OperationOutcome, PreviewModel } from "../../types";
import { DisplayUnitsProvider } from "../display-units";
import type { ApplyOutcome } from "../workspace/applyOutcome";
import { APPLIED, expectBroughtIntoViewOnce, expectWindowDetailsByKeyboard, finding, refusedWith, watchScrollIntoView, WINDOW } from "../../test-support/applyOutcomes";
import { entityKey } from "../workspace/selectionState";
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
    expect(own).toMatch(/overflow-y: auto;/);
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

describe("F1 (Agent 0's ruling after the fourth launch): the footer region's cap comes from the Inspector's pane", () => {
  // jsdom has no layout: the pane's, the tabs', the footer's and the region's heights are given, as a launch measures
  // them (3620: a 191 px pane under the Create pipe pane). What only a launch shows is the drawn result.
  it("the cap is what the pane leaves after its tabs and the buttons row; in a pane too short, the buttons win", async () => {
    let pane = 191;
    const offset = vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function (this: HTMLElement) {
      if (this.classList.contains("inspector-view-tabs")) return 34;
      if (this.classList.contains("task-action-footer")) return 210;
      if (this.classList.contains("apply-outcome")) return 164;
      return 0;
    });
    const client = vi.spyOn(Element.prototype, "clientHeight", "get").mockImplementation(function (this: Element) {
      return (this as HTMLElement).dataset?.testid === "inspector-pane" ? pane : 0;
    });
    try {
      let finishHere!: (outcome: ApplyOutcome) => void;
      render(<DisplayUnitsProvider initialPreference="SI"><div data-testid="inspector-pane" style={{ overflowY: "auto" }}>
        <PropertyInspector model={inventedModel()} selection={{ type: "node", id: "node:A" }} onQueueIntent={vi.fn()}
          onApplyIntent={() => new Promise<ApplyOutcome>((resolve) => { finishHere = resolve; })} /></div></DisplayUnitsProvider>);
      fireEvent.click(screen.getByRole("tab", { name: "Task" }));
      fireEvent.click(screen.getByTestId("inspector-start-task"));
      fireEvent.change(screen.getByTestId("editor-intent-value"), { target: { value: "Renamed node" } });
      fireEvent.click(screen.getByTestId("apply-editor-intent-inline"));
      await act(async () => finishHere(refusedWith(finding("A", "a", "Do b."))));
      const footer = screen.getByTestId("task-action-footer");
      // 191 - 34 (tabs) - (210 - 164) (the buttons row with its padding and gap) = 111 px.
      expect(footer.style.getPropertyValue("--inspector-outcome-cap")).toBe("111px");
      // A pane too short for the tabs, a line and the buttons: the buttons win, the region keeps nothing.
      pane = 60;
      act(() => { window.dispatchEvent(new Event("resize")); });
      expect(footer.style.getPropertyValue("--inspector-outcome-cap")).toBe("0px");
      // Gone with the region.
      fireEvent.click(screen.getByTestId("inspector-apply-outcome-close"));
      expect(footer.style.getPropertyValue("--inspector-outcome-cap")).toBe("");
    } finally { offset.mockRestore(); client.mockRestore(); }
  });
});

