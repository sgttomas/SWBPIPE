// DEL-07-11 REQ-002 (the silent Apply), at Review changes › Apply Operations: a queued row's Apply is said on that row
// (Agent 0's words, the field by the intent's own label), never only at the panel's top; R9 is said on the row; a row
// that applied leaves with focus on the panel and nothing added; focus is never left on the body.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import type { EditorOperationIntent } from "../../types";
import type { ApplyOutcome } from "../workspace/applyOutcome";
import { APPLIED, finding, refusedWith } from "../../test-support/applyOutcomes";
import { OperationApplyPanel } from "./OperationApplyPanel";

const intent = (n: number): EditorOperationIntent => ({
  queue_id: `editor-intent-${n}`, operation_id: `op:${n}`, operation_kind: "modify", operation_status: "proposed", author_type: "user",
  target: { object_type: "Component", ref: "component:C-110" },
  change: { change_id: `change:${n}`, change_kind: "set_field", field_label: "SIF user value", field_path: "modifiers.sif_user_value.value", before: "1", after: "0", unit: "none", dimension: "dimensionless", source_note: "test" },
  validation: { schema_validation: "not_run", constraint_validation: "not_run", unit_validation: "not_required_dimensionless", diff_preview_status: "not_generated", application_status: "not_applied" }
} as unknown as EditorOperationIntent);

let finish!: (outcome: ApplyOutcome) => void;
function Harness({ leaveOnApply = true }: { leaveOnApply?: boolean }) {
  const [queued, setQueued] = useState([intent(1), intent(2)]);
  const [busy, setBusy] = useState(false);
  return <OperationApplyPanel queuedIntents={queued} outcomes={{}} appliedOperations={[]} undoCount={0} redoCount={0} busy={busy} message={null}
    engineStatus={{ state: "ready" } as never} onValidate={() => {}} onUndo={() => {}} onRedo={() => {}}
    onApply={(pressed) => { setBusy(true); return new Promise<ApplyOutcome>((resolve) => { finish = (outcome) => {
      setBusy(false);
      if (outcome.kind === "applied" && leaveOnApply) setQueued((current) => current.filter((item) => item.queue_id !== pressed.queue_id));
      resolve(outcome);
    }; }); }} />;
}
async function press(outcome: ApplyOutcome) {
  render(<Harness />);
  const button = screen.getByTestId("apply-intent-editor-intent-1");
  button.focus();
  // The control is disabled while the request runs, and a disabled control loses focus to the body (a browser does
  // this; jsdom does not, so it is done here before the press).
  act(() => { button.blur(); });
  expect(document.activeElement).toBe(document.body);
  fireEvent.click(button);
  await act(async () => finish(outcome));
}
const line = () => screen.getByTestId("operation-apply-outcome-editor-intent-1-line").textContent;

describe("a queued row's Apply, said on its row", () => {
  it.each([
    ["refused, one finding", refusedWith(finding("OP-VALUE-NOT-POSITIVE", "Replacement value `0` for `modifiers.sif_user_value.value` must be greater than zero.", "Provide a positive value.")),
      "Not applied: the engine refused the change to SIF user value. Provide a positive value.", "OP-VALUE-NOT-POSITIVE"],
    ["refused, several findings", refusedWith(finding("A", "a"), finding("B", "b")), "Not applied: the engine refused the change to SIF user value for 2 reasons.", null],
    ["failed to run", { kind: "failed", failure: "Error: INVALID_REQUEST: SOME-CODE: x" } as ApplyOutcome, "Not applied: SWBPIPE could not run this change, and the model is unchanged. Apply again.", "SOME-CODE"],
    ["overtaken", { kind: "overtaken", by: "model" } as ApplyOutcome, "Not applied: the model changed while this change was being checked. Apply again.", null],
    ["the window's state", { kind: "window", failure: "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: x" } as ApplyOutcome,
      "This window can no longer check or apply a change to the model. The notice under the toolbar says what to do.", null],
    ["busy", { kind: "busy" } as ApplyOutcome, "Another operation is running. Apply again when it finishes.", null],
    ["R9, not queued", { kind: "routed", changeKind: "reconnect_pipe_run", queued: false } as ApplyOutcome,
      "Reconnect is applied through batch review; it was not queued there, and Batch review says why.", null]
  ])("%s: on the pressed row, as an alert, focus back on that row's Apply", async (_name, outcome, expected, code) => {
    await press(outcome);
    const region = screen.getByTestId("operation-apply-outcome-editor-intent-1");
    expect(screen.getByTestId("operation-apply-row-editor-intent-1").contains(region)).toBe(true);
    expect(region.querySelector("[role=alert]")).not.toBeNull();
    expect(line()).toBe(expected);
    expect(screen.queryByTestId("operation-apply-outcome-editor-intent-1-code")?.textContent ?? null).toBe(code);
    expect(screen.queryByTestId("operation-apply-outcome-editor-intent-2")).toBeNull();
    expect(document.activeElement).toBe(screen.getByTestId("apply-intent-editor-intent-1"));
  });

  it("R9, queued: said on the row as a status", async () => {
    await press({ kind: "routed", changeKind: "reconnect_pipe_run", queued: true });
    expect(screen.getByTestId("operation-apply-outcome-editor-intent-1").querySelector("[role=status]")).not.toBeNull();
    expect(line()).toBe("Reconnect is applied through batch review; it has been queued there.");
  });

  it("applied: the row leaves, nothing is added, focus goes to the panel, never the body", async () => {
    await press(APPLIED);
    expect(screen.queryByTestId("operation-apply-row-editor-intent-1")).toBeNull();
    expect(screen.queryByTestId("operation-apply-outcome-editor-intent-1")).toBeNull();
    expect(document.activeElement).toBe(screen.getByTestId("operation-apply-panel"));
  });
});
