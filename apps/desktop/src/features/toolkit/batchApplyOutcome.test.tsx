// DEL-07-11 REQ-002 (the silent Apply), at Batch review's Apply entire batch: the outcome is said on the entry that was
// pressed (Agent 0's words and the second ruling), never only at the panel's top; a retired entry's own notice is the
// statement and a cleared one is gone; an applied entry leaves with nothing added; focus is never left on the body.
// B4: "Temporary changes were rolled back" only where a step ran.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it } from "vitest";
import type { OperationBatchOutcome } from "../../services/operationBatchService";
import type { ModelHashEvidence, PreviewModel } from "../../types";
import type { ApplyOutcome } from "../workspace/applyOutcome";
import { APPLIED, expectBroughtIntoViewOnce, expectWindowDetailsByKeyboard, finding, watchScrollIntoView, WINDOW } from "../../test-support/applyOutcomes";
import { BatchReviewPanel, type QueuedBatch } from "./BatchReviewPanel";

const hash = { value: "sha256:basis" } as ModelHashEvidence;
const entry = (key: string): QueuedBatch => ({
  key, basisRevision: 1, basisHash: hash, basisModel: {} as PreviewModel,
  batch: { batch_id: `batch:${key}`, operations: [{ change: { change_kind: "set_field" } }, { change: { change_kind: "set_field" } }] as never }
});

let finish!: (outcome: ApplyOutcome) => void;
type After = "none" | "leave" | "retire" | "clear";
function Harness({ after = "none" }: { after?: After }) {
  const [batches, setBatches] = useState([entry("a"), entry("b")]);
  const [busy, setBusy] = useState(false);
  const [receipts, setReceipts] = useState<import("./BatchReviewPanel").BatchReceipt[]>([]);
  return <BatchReviewPanel batches={batches} outcomes={{}} receipts={receipts} revision={1} busy={busy} message={null}
    onClear={() => {}} onValidate={() => {}} onDismiss={() => {}}
    onApply={() => { setBusy(true); return new Promise<ApplyOutcome>((resolve) => { finish = (outcome) => {
      setBusy(false);
      if (after === "leave" || after === "clear") setBatches((current) => current.filter((item) => item.key !== "a"));
      if (after === "leave") setReceipts((current) => [...current, { batch: entry("a").batch, outcome: { validation: { application_status: "applied_to_session_model" }, diagnostics: [], operation_outcomes: [] } as unknown as OperationBatchOutcome }]);
      if (after === "retire") setBatches((current) => current.map((item) => item.key === "a" ? { ...item, retired: "Prepared on an earlier model and withdrawn. Prepare it again." } : item));
      resolve(outcome);
    }; }); }} />;
}
async function press(outcome: ApplyOutcome, after: After = "none") {
  render(<Harness after={after} />);
  const button = screen.getByTestId("apply-batch-a");
  button.focus();
  // The control is disabled while the request runs, and a disabled control loses focus to the body (a browser does
  // this; jsdom does not, so it is done here before the press).
  act(() => { button.blur(); });
  expect(document.activeElement).toBe(document.body);
  fireEvent.click(button);
  await act(async () => finish(outcome));
}
const line = () => screen.getByTestId("batch-apply-outcome-a-line").textContent;
const sif = finding("OP-VALUE-NOT-POSITIVE", "Replacement value `0` for `modifiers.sif_user_value.value` must be greater than zero.", "Provide a positive value.");

describe("Apply entire batch, said on its entry", () => {
  it.each([
    ["refused at a step, one finding", { kind: "refused", findings: [sif], step: { number: 1, label: "SIF user value" }, ranStep: false } as ApplyOutcome,
      "Not applied: the engine refused step 1, SIF user value, and none of the batch was applied. Provide a positive value.", "OP-VALUE-NOT-POSITIVE"],
    ["refused at a step, several", { kind: "refused", findings: [sif, finding("B", "b")], step: { number: 2, label: "Wall" }, ranStep: true } as ApplyOutcome,
      "Not applied: the engine refused step 2 for 2 reasons, and none of the batch was applied.", null],
    ["refused as a whole", { kind: "refused", findings: [finding("OP-BATCH-SOURCE-MODEL-HASH-MISMATCH", "The generated plan source model is stale; regenerate and review the plan")], step: null, ranStep: false } as ApplyOutcome,
      "Not applied: the engine refused the batch, and none of it was applied.", "OP-BATCH-SOURCE-MODEL-HASH-MISMATCH"],
    ["failed to run", { kind: "failed", failure: "Error: The batch did not return a complete application receipt; the model was not changed." } as ApplyOutcome,
      "Not applied: SWBPIPE could not run this batch, and the model is unchanged. Apply it again.", null],
    ["overtaken by Save as New's rename", { kind: "overtaken", by: "renamed" } as ApplyOutcome,
      "Not applied: the project changed while this batch was being applied. Apply it again.", null],
    ["the window's state", WINDOW,
      "This window can no longer check or apply a change to the model. Reload the window or restart SWBPIPE.", null],
    ["busy", { kind: "busy" } as ApplyOutcome, "Another operation is running. Apply again when it finishes.", null]
  ])("%s: on the pressed entry, as an alert, focus back on its Apply", async (_name, outcome, expected, code) => {
    await press(outcome);
    const region = screen.getByTestId("batch-apply-outcome-a");
    expect(screen.getByTestId("batch-a").contains(region)).toBe(true);
    expect(region.querySelector("[role=alert]")).not.toBeNull();
    expect(line()).toBe(expected);
    expect(screen.queryByTestId("batch-apply-outcome-a-code")?.textContent ?? null).toBe(code);
    expect(screen.queryByTestId("batch-apply-outcome-b")).toBeNull();
    expect(document.activeElement).toBe(screen.getByTestId("apply-batch-a"));
  });

  it("the entry's region is brought into view by the smallest scroll, focus left on its Apply (Agent 0's ruling on the region in view)", async () => {
    const watch = watchScrollIntoView();
    try {
      await press({ kind: "refused", findings: [sif], step: { number: 1, label: "SIF user value" }, ranStep: false });
      expectBroughtIntoViewOnce(watch, "batch-apply-outcome-a", screen.getByTestId("apply-batch-a"));
    } finally { watch.restore(); }
  });

  it("the window's state: the edit's own native sentence behind Details, reached and opened by keyboard (Agent 0's ruling on commit 17)", async () => {
    await press(WINDOW);
    expectWindowDetailsByKeyboard("batch-apply-outcome-a");
  });

  it("the findings word for word behind Details, by step", async () => {
    await press({ kind: "refused", findings: [{ ...sif, step: 1 }], step: { number: 1, label: "SIF user value" }, ranStep: false });
    expect(screen.getByTestId("batch-apply-outcome-a-details")).toHaveTextContent("Step 1: OP-VALUE-NOT-POSITIVE (blocking): Replacement value `0` for `modifiers.sif_user_value.value` must be greater than zero. Provide a positive value.");
  });

  it("a precondition: the entry's own line as today, no second sentence, focus back on Apply", async () => {
    await press({ kind: "precondition", reason: "The run changed." });
    expect(screen.queryByTestId("batch-apply-outcome-a")).toBeNull();
    expect(document.activeElement).toBe(screen.getByTestId("apply-batch-a"));
  });

  it("retired by a model publication: the entry's own notice is the statement, focus on its Dismiss", async () => {
    await press({ kind: "overtaken", by: "retired" }, "retire");
    expect(screen.queryByTestId("batch-apply-outcome-a")).toBeNull();
    expect(screen.getByTestId("retired-batch-a")).toHaveTextContent("Prepared on an earlier model and withdrawn. Prepare it again.");
    expect(document.activeElement).toBe(screen.getByTestId("dismiss-batch-a"));
  });

  it.each([["applied", APPLIED, "leave"], ["cleared", { kind: "overtaken", by: "cleared", control: "changes-and-batches" } as ApplyOutcome, "clear"]] as const)(
    "%s: the entry is gone, nothing is added, focus goes to the panel, never the body", async (_name, outcome, after) => {
      await press(outcome, after);
      expect(screen.queryByTestId("batch-a")).toBeNull();
      expect(screen.queryByTestId("batch-apply-outcome-a")).toBeNull();
      expect(document.activeElement).toBe(document.getElementById("batch-review"));
    });
});

describe("an applied batch's warnings (item 5)", () => {
  it("stay above its receipt until Close or another entry's Apply", async () => {
    await press({ ...APPLIED, warnings: [finding("OP-WARN", "Check it.", "", "warning")] } as ApplyOutcome, "leave");
    const region = screen.getByTestId("batch-receipt-outcome");
    expect(region.querySelector("[role=status]")?.textContent).toBe("Applied, with 1 warning from the engine.");
    expect(region.nextElementSibling?.getAttribute("data-testid")).toBe("batch-receipt");
    expect(document.activeElement).toBe(region);
    fireEvent.click(screen.getByTestId("apply-batch-b"));
    expect(screen.queryByTestId("batch-receipt-outcome")).toBeNull();
  });
});

describe("B4: what a blocked batch's record says", () => {
  const blocked = (ran: boolean) => ({
    batch_id: "batch:a", mode: "apply", validation: { application_status: "blocked" }, simulation_disposition: "rolled_back_no_model_published", diagnostics: [],
    operation_outcomes: ran
      ? [{ index: 0, target_ref: "n", diff_preview: [], diagnostics: [], simulation_status: "validated_on_temporary_state" }, { index: 1, target_ref: "n", diff_preview: [], diagnostics: [], simulation_status: "blocked" }]
      : []
  }) as unknown as OperationBatchOutcome;
  it.each([[true, "Blocked. Temporary changes were rolled back. The model was not changed."], [false, "Blocked. The model was not changed."]])(
    "a step ran: %s", (ran, expected) => {
      render(<BatchReviewPanel batches={[entry("a")]} outcomes={{ a: blocked(ran) }} receipts={[]} revision={1} busy={false} message={null}
        onClear={() => {}} onValidate={() => {}} onApply={async () => APPLIED} />);
      expect(screen.getByText(expected)).toBeInTheDocument();
    });
});

describe("round one, B2 (Agent 0's word): info findings at the batch entry, and a refusal unchanged by them", () => {
  const info = finding("OP-INFO", "Noted for the record.", "", "info");
  const warn = finding("OP-WARN", "Check the support spacing.", "", "warning");
  it.each([
    ["info only", [], [info], "Applied.", ["OP-INFO (info): Noted for the record."]],
    ["warnings only", [warn], [], "Applied, with 1 warning from the engine.", ["OP-WARN (warning): Check the support spacing."]],
    ["both", [warn], [info], "Applied, with 1 warning from the engine.", ["OP-WARN (warning): Check the support spacing.", "OP-INFO (info): Noted for the record."]]
  ] as const)("%s: kept above the receipt, warnings first", async (_name, warnings, infos, line, details) => {
    await press({ ...APPLIED, warnings: [...warnings], info: [...infos] } as ApplyOutcome, "leave");
    const region = screen.getByTestId("batch-receipt-outcome");
    expect(region.querySelector("[role=status]")?.textContent).toBe(line);
    expect([...screen.getByTestId("batch-receipt-outcome-details").querySelectorAll("p")].map((item) => item.textContent)).toEqual(details);
  });
  it("a refusal with an info finding: the first line counts the reasons only, and every finding is behind Details as before", async () => {
    await press({ kind: "refused", findings: [{ ...sif, step: 1 }, { ...info, step: 1 }], step: { number: 1, label: "SIF user value" }, ranStep: false });
    expect(line()).toBe("Not applied: the engine refused step 1, SIF user value, and none of the batch was applied. Provide a positive value.");
    expect([...screen.getByTestId("batch-apply-outcome-a-details").querySelectorAll("p")].map((item) => item.textContent)).toEqual([
      "Step 1: OP-VALUE-NOT-POSITIVE (blocking): Replacement value `0` for `modifiers.sif_user_value.value` must be greater than zero. Provide a positive value.",
      "Step 1: OP-INFO (info): Noted for the record."]);
  });
});

describe("round three, R3 (Astra): a receipt takes only its own outcome", () => {
  it("a later receipt with the same batch id does not take the earlier one's warnings", async () => {
    const receipt = (diagnostics: unknown[]) => ({ batch: entry("a").batch, outcome: { validation: { application_status: "applied_to_session_model" }, diagnostics, operation_outcomes: [] } as never });
    let finishHere!: (outcome: ApplyOutcome) => void;
    function Later() {
      const [receipts, setReceipts] = useState<import("./BatchReviewPanel").BatchReceipt[]>([]);
      return <>
        <button type="button" data-testid="later-receipt" onClick={() => setReceipts((current) => [...current, receipt([])])}>later</button>
        <BatchReviewPanel batches={[entry("a")]} outcomes={{}} receipts={receipts} revision={1} busy={false} message={null}
          onClear={() => {}} onValidate={() => {}} onDismiss={() => {}}
          onApply={() => new Promise<ApplyOutcome>((resolve) => { finishHere = (outcome) => { setReceipts((current) => [...current, receipt([finding("OP-WARN", "Check this.", "", "warning")])]); resolve(outcome); }; })} />
      </>;
    }
    render(<Later />);
    fireEvent.click(screen.getByTestId("apply-batch-a"));
    await act(async () => finishHere({ ...APPLIED, warnings: [finding("OP-WARN", "Check this.", "", "warning")] } as ApplyOutcome));
    const first = screen.getAllByTestId("batch-receipt")[0];
    expect(screen.getByTestId("batch-receipt-outcome").nextElementSibling).toBe(first);
    // Another apply records a later receipt under the same batch id, without warnings (Astra: a route's batch).
    fireEvent.click(screen.getByTestId("later-receipt"));
    expect(screen.getAllByTestId("batch-receipt")).toHaveLength(2);
    expect(screen.getByTestId("batch-receipt-outcome").nextElementSibling).toBe(screen.getAllByTestId("batch-receipt")[0]);
  });
});
