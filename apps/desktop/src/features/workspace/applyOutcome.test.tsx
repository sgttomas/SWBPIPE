// DEL-07-11 REQ-002 (the silent Apply): the words of an Apply's outcome at the control that was pressed (Agent 0's P1 to
// P6, R9's second form and the second ruling's batch forms), and the region that says them in the band's form.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { useRef, useState } from "react";
import { describe, expect, it } from "vitest";
import { watchScrollIntoView, WINDOW } from "../../test-support/applyOutcomes";
import type { ApplyFinding, ApplyOutcome } from "./applyOutcome";
import { ApplyOutcomeRegion, shownOutcome, type ShownOutcome } from "./ApplyOutcomeRegion";
import { applyOutcomeSaid, type ApplyPlace } from "./outcomeWords";

const sif: ApplyFinding = {
  code: "OP-VALUE-NOT-POSITIVE",
  severity: "blocking",
  message: "Replacement value `0` for `modifiers.sif_user_value.value` must be greater than zero to remain physically meaningful.",
  remediation: "Provide a positive value for geometric, modifier, and stiffness quantities.",
  affected_refs: ["component:C-110"]
};
const other: ApplyFinding = { ...sif, code: "OP-OTHER", message: "Another reason.", remediation: "Do the other thing." };
const warning: ApplyFinding = { ...sif, code: "OP-WARN", severity: "warning", message: "Check this.", remediation: "" };
const change: ApplyPlace = { at: "change", label: "SIF user value" };
const words = (outcome: ApplyOutcome, place: ApplyPlace = change) => applyOutcomeSaid(outcome, place);
const applied = (extra: Partial<Extract<ApplyOutcome, { kind: "applied" }>> = {}): ApplyOutcome => ({ kind: "applied", warnings: [], resultsCleared: false, notice: null, ...extra });
const refused = (findings: ApplyFinding[], step: { number: number; label: string } | null = null): ApplyOutcome => ({ kind: "refused", findings, step, ranStep: false });

describe("P1 and P1w: applied", () => {
  it("says Applied, the thing created at the viewport, and the results sentence only where results were held", () => {
    expect(words(applied())?.line).toBe("Applied.");
    expect(words(applied({ resultsCleared: true }))?.line).toBe("Applied. The solve results were cleared; run the model again.");
    expect(words(applied(), { at: "viewport", what: "pipe P-900" })?.line).toBe("Applied: pipe P-900.");
    expect(words(applied({ resultsCleared: true }), { at: "viewport", what: "node N-200" })?.line).toBe("Applied: node N-200. The solve results were cleared; run the model again.");
    expect(words(applied())?.code).toBeNull();
  });
  it("with warnings: the count, one or several, and every warning behind Details word for word", () => {
    const one = words(applied({ warnings: [warning] }))!;
    expect(one.line).toBe("Applied, with 1 warning from the engine.");
    expect(one.details).toEqual(["OP-WARN (warning): Check this. Affected: component:C-110."]);
    const two = words(applied({ warnings: [warning, { ...warning, code: "OP-WARN-2" }], resultsCleared: true }), { at: "viewport", what: "pipe P-900" })!;
    expect(two.line).toBe("Applied, with 2 warnings from the engine. The solve results were cleared; run the model again.");
    expect(two.details).toHaveLength(2);
  });
});

describe("P2 and P3: refused by the engine", () => {
  it("one finding: built from the label and the engine's remediation, its code last; the message whole behind Details", () => {
    const one = words(refused([sif, warning]))!;
    expect(one.line).toBe("Not applied: the engine refused the change to SIF user value. Provide a positive value for geometric, modifier, and stiffness quantities.");
    expect(one.code).toBe("OP-VALUE-NOT-POSITIVE");
    // The path stays word for word behind Details (as the band's Details keep a service's words, PR 687's commit 14),
    // and the line never carries the engine's message.
    expect(one.details[0]).toBe("OP-VALUE-NOT-POSITIVE (blocking): Replacement value `0` for `modifiers.sif_user_value.value` must be greater than zero to remain physically meaningful. Provide a positive value for geometric, modifier, and stiffness quantities. Affected: component:C-110.");
    expect(one.line).not.toContain("modifiers.");
    expect(one.details).toHaveLength(2);
  });
  it("one finding with no remediation, and a refusal with no finding: the line alone", () => {
    expect(words(refused([{ ...sif, remediation: "" }]))!.line).toBe("Not applied: the engine refused the change to SIF user value.");
    const none = words(refused([]))!;
    expect(none.line).toBe("Not applied: the engine refused the change to SIF user value.");
    expect(none.code).toBeNull();
  });
  it("several: the count of the findings that refused it, no code on the line, every finding behind Details", () => {
    const several = words(refused([sif, other, warning]))!;
    expect(several.line).toBe("Not applied: the engine refused the change to SIF user value for 2 reasons.");
    expect(several.code).toBeNull();
    expect(several.details).toHaveLength(3);
  });
  it("a batch, at its step; and refused as a whole (the second ruling)", () => {
    const step = words(refused([{ ...sif, step: 1 }], { number: 1, label: "SIF user value" }), { at: "batch" })!;
    expect(step.line).toBe("Not applied: the engine refused step 1, SIF user value, and none of the batch was applied. Provide a positive value for geometric, modifier, and stiffness quantities.");
    expect(step.code).toBe("OP-VALUE-NOT-POSITIVE");
    expect(step.details[0]).toMatch(/^Step 1: OP-VALUE-NOT-POSITIVE \(blocking\): /);
    expect(words(refused([sif, other], { number: 2, label: "Wall" }), { at: "batch" })!.line).toBe("Not applied: the engine refused step 2 for 2 reasons, and none of the batch was applied.");
    const whole = words(refused([{ ...sif, code: "OP-BATCH-SOURCE-MODEL-HASH-MISMATCH", remediation: "Regenerate the plan." }]), { at: "batch" })!;
    expect(whole.line).toBe("Not applied: the engine refused the batch, and none of it was applied. Regenerate the plan.");
    expect(whole.code).toBe("OP-BATCH-SOURCE-MODEL-HASH-MISMATCH");
    expect(words(refused([sif, other]), { at: "batch" })!.line).toBe("Not applied: the engine refused the batch for 2 reasons, and none of it was applied.");
  });
  it("a batch's findings each keep their own step, and one whose step is not known has no prefix (round one, should-fix 3)", () => {
    const said = words(refused([{ ...warning, step: 1 }, { ...sif, step: 2 }, other], { number: 2, label: "Wall" }), { at: "batch" })!;
    expect(said.details[0]).toMatch(/^Step 1: OP-WARN \(warning\): /);
    expect(said.details[1]).toMatch(/^Step 2: OP-VALUE-NOT-POSITIVE \(blocking\): /);
    expect(said.details[2]).toMatch(/^OP-OTHER \(blocking\): /);
  });
  it("the viewport: at Add, Not added; at Apply, the change to the thing", () => {
    expect(words(refused([sif]), { at: "add", what: "pipe P-900" })!.line).toBe("Not added: the engine refused pipe P-900. Provide a positive value for geometric, modifier, and stiffness quantities.");
    expect(words(refused([sif, other]), { at: "add", what: "pipe P-900" })!.line).toBe("Not added: the engine refused the draft for 2 reasons.");
    expect(words(refused([sif]), { at: "viewport", what: "pipe P-900" })!.line).toMatch(/^Not applied: the engine refused the change to pipe P-900\. /);
  });
});

describe("P4: failed to run", () => {
  it("by place, the code where the failure carries one, the failure behind Details", () => {
    const coded = words({ kind: "failed", failure: "Error: NATIVE-MEMORY-POOL-REFUSED: Refused by the native memory pool: too large" })!;
    expect(coded.line).toBe("Not applied: SWBPIPE could not run this change, and the model is unchanged. Apply again.");
    expect(coded.code).toBe("NATIVE-MEMORY-POOL-REFUSED");
    expect(coded.details).toEqual(["Error: NATIVE-MEMORY-POOL-REFUSED: Refused by the native memory pool: too large"]);
    const plainFailure = words({ kind: "failed", failure: "The model hash could not be computed." })!;
    expect(plainFailure.code).toBeNull();
    expect(words({ kind: "failed", failure: "x" }, { at: "add", what: "pipe P-900" })!.line).toBe("Not added: SWBPIPE could not check this draft. Add again.");
    expect(words({ kind: "failed", failure: "x" }, { at: "batch" })!.line).toBe("Not applied: SWBPIPE could not run this batch, and the model is unchanged. Apply it again.");
  });
});

describe("P5, busy and P6", () => {
  it("overtaken: Apply again at a change; the batch's rename; nothing new for a retired or cleared batch or at the viewport", () => {
    expect(words({ kind: "overtaken", by: "model" })!.line).toBe("Not applied: the model changed while this change was being checked. Apply again.");
    expect(words({ kind: "overtaken", by: "renamed" }, { at: "batch" })!.line).toBe("Not applied: the project changed while this batch was being applied. Apply it again.");
    expect(words({ kind: "overtaken", by: "retired" }, { at: "batch" })).toBeNull();
    expect(words({ kind: "overtaken", by: "cleared", control: "changes-and-batches" }, { at: "batch" })).toBeNull();
    // The viewport's Apply overtaken by a Clear names the control that ran (Agent 0's third ruling).
    expect(words({ kind: "overtaken", by: "cleared", control: "changes-and-batches" }, { at: "viewport", what: "pipe P-900" })!.line)
      .toBe("Not applied: pending changes and batches were cleared after this draft was reviewed. Add again.");
    expect(words({ kind: "overtaken", by: "cleared", control: "operations" }, { at: "viewport", what: "pipe P-900" })!.line)
      .toBe("Not applied: pending operations were cleared after this draft was reviewed. Add again.");
    expect(words({ kind: "overtaken", by: "cleared", control: "operations" }, { at: "add", what: "pipe P-900" })).toBeNull();
    // The Inspector's or a cell's Apply overtaken by a Clear (Agent 0's fourth ruling): Apply again.
    expect(words({ kind: "overtaken", by: "cleared", control: "changes-and-batches" })!.line)
      .toBe("Not applied: pending changes and batches were cleared while this was being applied. Apply again.");
    expect(words({ kind: "overtaken", by: "cleared", control: "operations" })!.line)
      .toBe("Not applied: pending operations were cleared while this was being applied. Apply again.");
    expect(words({ kind: "overtaken", by: "model" }, { at: "viewport", what: "pipe P-900" })).toBeNull();
    expect(words({ kind: "overtaken", by: "model" }, { at: "add", what: "pipe P-900" })).toBeNull();
  });
  it("busy: the cell's own sentence at every place that applies, and at Add, Add again (round one, should-fix 4)", () => {
    for (const place of [change, { at: "batch" } as const, { at: "viewport", what: "x" } as const]) {
      expect(words({ kind: "busy" }, place)!.line).toBe("Another operation is running. Apply again when it finishes.");
    }
    expect(words({ kind: "busy" }, { at: "add", what: "x" })!.line).toBe("Another operation is running. Add again when it finishes.");
  });
  it("the window's state: the ruled short form, no code element, the edit's own native sentence behind Details and nothing else (Agent 0's ruling on commit 17)", () => {
    for (const place of [change, { at: "batch" } as const, { at: "add", what: "x" } as const, { at: "viewport", what: "x" } as const]) {
      const said = words({ kind: "window", failure: "Error: INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: the body must be raw", sentence: "INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: the body must be raw" }, place)!;
      expect(said.line).toBe("This window can no longer check or apply a change to the model. Reload the window or restart SWBPIPE.");
      expect(said.code).toBeNull();
      expect(said.details).toEqual(["INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: the body must be raw"]);
    }
  });
  it("R9: queued, and not queued with the batch panel named as it is shown", () => {
    expect(words({ kind: "routed", changeKind: "reconnect_pipe_run", queued: true })!.line).toBe("Reconnect is applied through batch review; it has been queued there.");
    expect(words({ kind: "routed", changeKind: "insert_bend_at_corner", queued: false })!.line).toBe("insert_bend_at_corner is applied through batch review after a preview; it was not queued there, and Batch review says why.");
  });
});

function Harness({ initial, gone = false }: { initial: ShownOutcome; gone?: boolean }) {
  const button = useRef<HTMLButtonElement>(null);
  const [shown, setShown] = useState<ShownOutcome | null>(initial);
  const [disabled, setDisabled] = useState(true);
  return <div>
    <button type="button" data-testid="other">Other</button>
    {gone ? null : <button type="button" ref={button} disabled={disabled} data-testid="pressed">Apply</button>}
    <button type="button" data-testid="enable" onClick={() => setDisabled(false)}>enable</button>
    <button type="button" data-testid="again" onClick={() => setShown(shownOutcome(words(refused([sif]))!, true))}>again</button>
    {shown ? <ApplyOutcomeRegion shown={shown} control={() => button.current} onClose={() => setShown(null)} testId="region" /> : null}
  </div>;
}

describe("the region: the band's form, its role, and focus never on the body", () => {
  it("an alert with its code last and the findings behind Details; a status for applied", () => {
    const refusal = shownOutcome(words(refused([sif]))!, true);
    const { unmount } = render(<Harness initial={refusal} />);
    const region = screen.getByTestId("region");
    expect(region.querySelector("[role=alert]")?.textContent).toBe("Not applied: the engine refused the change to SIF user value. Provide a positive value for geometric, modifier, and stiffness quantities. OP-VALUE-NOT-POSITIVE");
    expect(screen.getByTestId("region-details").textContent).toContain("modifiers.sif_user_value.value");
    unmount();
    render(<Harness initial={shownOutcome(words(applied())!, false)} />);
    expect(screen.getByTestId("region").querySelector("[role=status]")?.textContent).toBe("Applied.");
    expect(screen.queryByTestId("region-details")).toBeNull();
  });
  it("focus goes to the region while the pressed control is disabled, back to the control once it can take it", () => {
    render(<Harness initial={shownOutcome(words(refused([sif]))!, true)} />);
    expect(document.activeElement).toBe(screen.getByTestId("region"));
    act(() => { fireEvent.click(screen.getByTestId("enable")); });
    expect(document.activeElement).toBe(screen.getByTestId("pressed"));
  });
  it("focus goes to the region when the pressed control is gone, and a focus the person moved is left alone", () => {
    const { unmount } = render(<Harness initial={shownOutcome(words({ kind: "failed", failure: "x" })!, true)} gone />);
    expect(document.activeElement).toBe(screen.getByTestId("region"));
    expect(document.activeElement).not.toBe(document.body);
    unmount();
    const other = document.createElement("button");
    document.body.append(other);
    other.focus();
    render(<Harness initial={shownOutcome(words({ kind: "failed", failure: "x" })!, true)} />);
    expect(document.activeElement).toBe(other);
    other.remove();
  });
  it("brought into view by the smallest scroll once focus is placed, once for each press, never on a re-render (Agent 0's ruling on the region in view)", () => {
    const watch = watchScrollIntoView();
    try {
      render(<Harness initial={shownOutcome(words(refused([sif]))!, true)} />);
      const region = screen.getByTestId("region");
      expect(watch.of(region).map((call) => call.options)).toEqual([{ block: "nearest", inline: "nearest" }]);
      // Focus was placed first (here on the region, the control being disabled), and the scroll does not move it.
      expect(watch.of(region)[0].focused).toBe(region);
      expect(document.activeElement).toBe(region);
      // A re-render without a new press: focus goes back to the control, and no second scroll.
      act(() => { fireEvent.click(screen.getByTestId("enable")); });
      expect(document.activeElement).toBe(screen.getByTestId("pressed"));
      expect(watch.of(region)).toHaveLength(1);
      // A new press's outcome: brought into view again.
      act(() => { fireEvent.click(screen.getByTestId("again")); });
      expect(watch.of(screen.getByTestId("region"))).toHaveLength(2);
    } finally { watch.restore(); }
  });
  it("Close closes the region and returns focus to the pressed control", () => {
    render(<Harness initial={shownOutcome(words(refused([sif]))!, true)} />);
    act(() => { fireEvent.click(screen.getByTestId("enable")); });
    act(() => { fireEvent.click(screen.getByTestId("region-close")); });
    expect(screen.queryByTestId("region")).toBeNull();
    expect(document.activeElement).toBe(screen.getByTestId("pressed"));
  });
});

describe("every control a sentence names is there, as it is named (the rule of the words module's controls test)", () => {
  it("the two Clear controls by their labels as rendered, and Batch review by its heading", async () => {
    const { BatchReviewPanel } = await import("../toolkit/BatchReviewPanel");
    const { OperationLedgerPanel } = await import("../operations/OperationLedgerPanel");
    const { loadPreviewModel } = await import("../../services/previewService");
    const { CLEAR_CONTROLS } = await import("./applyOutcome");
    const { BATCH_REVIEW_PANEL } = await import("./outcomeWords");
    const view = render(<BatchReviewPanel batches={[]} outcomes={{}} receipts={[]} revision={1} busy={false} message={null}
      onClear={() => {}} onValidate={() => {}} onApply={async () => ({ kind: "busy" })} />);
    expect(screen.getByRole("heading", { level: 3 }).textContent).toBe(BATCH_REVIEW_PANEL);
    expect(screen.getByTestId("clear-pending-batches").textContent?.trim()).toBe(CLEAR_CONTROLS["changes-and-batches"]);
    view.unmount();
    // The ledger's Clear is shown once it holds a record: one queued change.
    const queued = {
      queue_id: "editor-intent-1", operation_id: "op:1", operation_kind: "modify", operation_status: "proposed", author_type: "user",
      target: { object_type: "Node", ref: "node:N-100" },
      change: { change_id: "change:1", change_kind: "set_field", field_label: "Label", field_path: "label", before: "a", after: "b", unit: "none", dimension: "dimensionless", source_note: "test" },
      validation: { schema_validation: "not_run", constraint_validation: "not_run", unit_validation: "not_required_dimensionless", diff_preview_status: "not_generated", application_status: "not_applied" }
    } as unknown as import("../../types").EditorOperationIntent;
    render(<OperationLedgerPanel model={await loadPreviewModel()} analysisRun={null} editorIntents={[queued]} proposal={null} selectedReviewTarget={null} onClearReviewQueue={() => {}} />);
    expect(screen.getByTestId("clear-operation-review-queue").textContent?.trim()).toBe(CLEAR_CONTROLS.operations);
  });
});

describe("round two, A2 (Agent 0's words): where the Property shown changed since the press, the outcome names the property it was for", () => {
  const moved = { at: "change", label: "SIF user value", moved: true } as const;
  it("each not-applied outcome names it and says to enter the value again; refused and the window's state are as before", () => {
    expect(words({ kind: "failed", failure: "Error: invented" }, moved)!.line)
      .toBe("Not applied: SWBPIPE could not run the change to SIF user value, and the model is unchanged. Choose SIF user value and enter the value again to apply it.");
    expect(words({ kind: "overtaken", by: "model" }, moved)!.line)
      .toBe("Not applied: the model changed while the change to SIF user value was being checked. Choose SIF user value and enter the value again to apply it.");
    expect(words({ kind: "overtaken", by: "cleared", control: "operations" }, moved)!.line)
      .toBe("Not applied: pending operations were cleared while the change to SIF user value was being applied. Choose SIF user value and enter the value again to apply it.");
    expect(words({ kind: "overtaken", by: "cleared", control: "changes-and-batches" }, moved)!.line)
      .toBe("Not applied: pending changes and batches were cleared while the change to SIF user value was being applied. Choose SIF user value and enter the value again to apply it.");
    expect(words({ kind: "refused", findings: [sif], step: null, ranStep: false } as ApplyOutcome, moved)!.line)
      .toBe("Not applied: the engine refused the change to SIF user value. Provide a positive value for geometric, modifier, and stiffness quantities.");
    expect(words(WINDOW, moved)!.line).toBe(words(WINDOW)!.line);
  });
  it("applied: the change named, with its warnings counted in the comma form", () => {
    expect(words(applied(), moved)!.line).toBe("Applied: the change to SIF user value.");
    expect(words(applied({ warnings: [warning] }), moved)!.line)
      .toBe("Applied: the change to SIF user value, with 1 warning from the engine.");
    expect(words(applied({ warnings: [warning, { ...warning, code: "OP-WARN-2" }] }), moved)!.line)
      .toBe("Applied: the change to SIF user value, with 2 warnings from the engine.");
  });
});
