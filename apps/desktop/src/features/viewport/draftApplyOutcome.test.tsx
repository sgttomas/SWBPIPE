// DEL-07-11 REQ-002 (the silent Apply), at the viewport's Route review: the outcome of its Add and of its Apply is said in
// the review's region (Agent 0's words, the thing by its identifier); what was entered stays in the form after any
// outcome at Add, and the review is kept after any outcome at Apply that did not apply; a Clear names the control that
// ran; the view's own commit says P1, never "The model changed" (V7); warnings at Add are listed in the review; focus is
// never left on the body.
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { OperationOutcome, PreviewModel } from "../../types";
import { DisplayUnitsProvider } from "../display-units";
import type { ApplyOutcome } from "../workspace/applyOutcome";
import { APPLIED, expectBroughtIntoViewOnce, expectWindowDetailsByKeyboard, finding, refusedWith, watchScrollIntoView, WINDOW } from "../../test-support/applyOutcomes";
import { chooseCompactOption, chooseVirtualTarget } from "../../test-support/workspaceTestControls";
import { PipeViewport } from "./PipeViewport";
import type { AddDraftResult, DraftSubmission, FrozenDraftReview } from "./routeDraft";

afterEach(cleanup);

const projectRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../../../..");
const demo = () => JSON.parse(readFileSync(path.join(projectRoot, "fixtures/product_preview/invented_demo_model.json"), "utf8")) as PreviewModel;

let finishAdd!: (result: AddDraftResult) => void;
let finishApply!: (outcome: ApplyOutcome) => void;
let lastSubmission!: DraftSubmission;
let lastGeneration = 0;
const review = (warnings: ReturnType<typeof finding>[] = []): FrozenDraftReview => ({
  reviewId: "viewport-draft-review-1", generation: lastGeneration, basisRevision: 1, basisEpoch: 1, basisHash: { value: "sha256:x" } as never, submission: lastSubmission,
  outcome: { mode: "validate_only", diff_preview: [], diagnostics: warnings.map((item) => ({ ...item, id: item.code, source: "engine" })) } as unknown as OperationOutcome
});

function Harness() {
  const [model, setModel] = useState(demo);
  const [token, setToken] = useState<string | null>(null);
  return <DisplayUnitsProvider initialPreference="SI">
    <button type="button" data-testid="swap-model" onClick={() => setModel(demo())}>swap</button>
    <PipeViewport model={model} modelCommitToken={token} selection={{ type: "node", id: "node:N-110" }} onSelect={vi.fn()} onQueueIntent={vi.fn()}
      onAddDraft={(submission, generation) => { lastSubmission = submission; lastGeneration = generation; return new Promise<AddDraftResult>((resolve) => { finishAdd = resolve; }); }}
      onApplyDraft={(pressed) => new Promise<ApplyOutcome>((resolve) => { finishApply = (outcome) => {
        // The session publishes the model with the review's own token before it returns an applied outcome.
        if (outcome.kind === "applied") { setModel((current) => ({ ...current, nodes: [...current.nodes] })); setToken(pressed.reviewId); }
        resolve(outcome);
      }; })} />
  </DisplayUnitsProvider>;
}

const byId = (testId: string) => screen.getByTestId(testId);
function fillNode() {
  fireEvent.change(byId("viewport-create-node-id"), { target: { value: "N-900" } });
  fireEvent.change(byId("viewport-create-node-label"), { target: { value: "Invented node" } });
  fireEvent.change(byId("viewport-create-node-x"), { target: { value: "1" } });
  fireEvent.change(byId("viewport-create-node-y"), { target: { value: "2" } });
  fireEvent.change(byId("viewport-create-node-z"), { target: { value: "3" } });
  fireEvent.change(byId("viewport-create-node-provenance"), { target: { value: "invented" } });
}
async function add(result: (() => AddDraftResult) | AddDraftResult) {
  render(<Harness />);
  fillNode();
  const button = byId("queue-explicit-node-intent");
  button.focus();
  // The control is disabled while the request runs, and a disabled control loses focus to the body (a browser does
  // this; jsdom does not, so it is done here before the press).
  act(() => { button.blur(); });
  expect(document.activeElement).toBe(document.body);
  fireEvent.click(button);
  await act(async () => finishAdd(typeof result === "function" ? result() : result));
}
async function apply(outcome: ApplyOutcome) {
  await add(() => ({ kind: "reviewed", review: review() }));
  const button = byId("apply-reviewed-draft");
  button.focus();
  // The control is disabled while the request runs, and a disabled control loses focus to the body (a browser does
  // this; jsdom does not, so it is done here before the press).
  act(() => { button.blur(); });
  expect(document.activeElement).toBe(document.body);
  fireEvent.click(button);
  await act(async () => finishApply(outcome));
}
const line = () => byId("viewport-draft-outcome-line").textContent;
const message = () => screen.queryByTestId("viewport-draft-review-message")?.textContent ?? null;

describe("the viewport's Add, said in the Route review", () => {
  it.each([
    ["refused, one finding", refusedWith(finding("OP-CONNECT-PIPE-ORIENTATION-DEGENERATE", "The y-reference is parallel to the chord.", "Choose a y-reference that is not parallel to the pipe.")),
      "Not added: the engine refused node N-900. Choose a y-reference that is not parallel to the pipe.", "OP-CONNECT-PIPE-ORIENTATION-DEGENERATE"],
    ["refused, several", refusedWith(finding("A", "a"), finding("B", "b")), "Not added: the engine refused the draft for 2 reasons.", null],
    ["failed to run", { kind: "failed", failure: "Error: x" } as ApplyOutcome, "Not added: SWBPIPE could not check this draft. Add again.", null],
    ["the window's state", WINDOW,
      "This window can no longer check or apply a change to the model. Reload the window or restart SWBPIPE.", null],
    ["busy", { kind: "busy" } as ApplyOutcome, "Another operation is running. Add again when it finishes.", null]
  ])("%s: an alert in the review, what was entered kept, focus back on Add", async (_name, outcome, expected, code) => {
    await add(outcome);
    expect(byId("viewport-draft-outcome").querySelector("[role=alert]")).not.toBeNull();
    expect(line()).toBe(expected);
    expect(screen.queryByTestId("viewport-draft-outcome-code")?.textContent ?? null).toBe(code);
    expect(byId("viewport-create-node-id")).toHaveValue("N-900");
    expect(byId("viewport-create-node-x")).toHaveValue("1");
    expect(message()).toBeNull();
    expect(document.activeElement).toBe(byId("queue-explicit-node-intent"));
  });

  it.each(["Add", "Apply"] as const)("at %s, the Route review's region is brought into view by the smallest scroll, focus left on the pressed control (Agent 0's ruling on the region in view)", async (at) => {
    const watch = watchScrollIntoView();
    try {
      if (at === "Add") await add(refusedWith(finding("A", "a"))); else await apply(refusedWith(finding("A", "a")));
      expectBroughtIntoViewOnce(watch, "viewport-draft-outcome", byId(at === "Add" ? "queue-explicit-node-intent" : "apply-reviewed-draft"));
    } finally { watch.restore(); }
  });

  it.each(["Add", "Apply"] as const)("the window's state at %s: the edit's own native sentence behind Details, reached and opened by keyboard (Agent 0's ruling on commit 17)", async (at) => {
    if (at === "Add") await add(WINDOW); else await apply(WINDOW);
    expectWindowDetailsByKeyboard("viewport-draft-outcome");
  });

  it("overtaken by a Clear at Add: V2, for that path only (Agent 0)", async () => {
    await add({ kind: "overtaken", by: "cleared", control: "changes-and-batches" });
    expect(message()).toBe("The draft was not validated. Review the current inputs and Add again.");
    expect(screen.queryByTestId("viewport-draft-outcome")).toBeNull();
  });

  it("a validation with warnings only passes to its review, the warnings listed there word for word", async () => {
    await add(() => ({ kind: "reviewed", review: review([finding("OP-WARN", "Check the elevation.", "Confirm it.", "warning")]) }));
    expect(message()).toBe("Validation passed. Review the exact operations and diff, then Apply.");
    expect(byId("viewport-draft-review-warnings")).toHaveTextContent("OP-WARN (warning): Check the elevation. Confirm it.");
    expect(byId("apply-reviewed-draft")).toBeEnabled();
  });
});

describe("the viewport's Apply, said in the Route review", () => {
  it.each([
    ["refused", refusedWith(finding("OP-X", "x", "Do y.")), "Not applied: the engine refused the change to node N-900. Do y.", "OP-X"],
    ["failed to run", { kind: "failed", failure: "Error: x" } as ApplyOutcome, "Not applied: SWBPIPE could not run this change, and the model is unchanged. Apply again.", null],
    ["busy", { kind: "busy" } as ApplyOutcome, "Another operation is running. Apply again when it finishes.", null]
  ])("%s: an alert, the review kept and Apply offered again, focus back on Apply", async (_name, outcome, expected, code) => {
    await apply(outcome);
    expect(byId("viewport-draft-outcome").querySelector("[role=alert]")).not.toBeNull();
    expect(line()).toBe(expected);
    expect(screen.queryByTestId("viewport-draft-outcome-code")?.textContent ?? null).toBe(code);
    expect(byId("viewport-draft-review-preview")).toBeInTheDocument();
    expect(byId("apply-reviewed-draft")).toBeEnabled();
    expect(document.activeElement).toBe(byId("apply-reviewed-draft"));
  });

  it.each([["changes-and-batches", "pending changes and batches"], ["operations", "pending operations"]] as const)(
    "overtaken by %s's Clear: the control that ran is named, the review goes, focus on the region", async (control, words) => {
      await apply({ kind: "overtaken", by: "cleared", control });
      expect(line()).toBe(`Not applied: ${words} were cleared after this draft was reviewed. Add again.`);
      expect(screen.queryByTestId("viewport-draft-review-preview")).toBeNull();
      expect(document.activeElement).toBe(byId("viewport-draft-outcome"));
    });

  it("applied: P1 as a status naming the node, never V7 for its own commit, focus on the region, never the body", async () => {
    await apply({ ...APPLIED, resultsCleared: true } as ApplyOutcome);
    expect(byId("viewport-draft-outcome").querySelector("[role=status]")).not.toBeNull();
    expect(line()).toBe("Applied: node N-900. The solve results were cleared; run the model again.");
    expect(message()).not.toBe("The model changed. Add again to review the current draft.");
    expect(document.activeElement).toBe(byId("viewport-draft-outcome"));
  });

  it("applied with warnings: P1w, the warnings behind Details", async () => {
    await apply({ ...APPLIED, warnings: [finding("OP-WARN", "Check the elevation.", "", "warning")] } as ApplyOutcome);
    expect(line()).toBe("Applied, with 1 warning from the engine.");
    expect(byId("viewport-draft-outcome-details")).toHaveTextContent("OP-WARN (warning): Check the elevation.");
  });
});

describe("round one, B3 and should-fix 1", () => {
  it("B3: the viewport's Apply overtaken by the model with no change this view saw: V7 said in place, the review goes, focus on the Route review", async () => {
    await apply({ kind: "overtaken", by: "model" });
    expect(message()).toBe("The model changed. Add again to review the current draft.");
    expect(byId("apply-reviewed-draft")).toBeDisabled();
    expect(screen.queryByTestId("viewport-draft-outcome")).toBeNull();
    expect(document.activeElement).toBe(byId("viewport-draft-review"));
  });
  it("B3: a hash not computed at Apply is failed: the review kept, Apply offered again, focus on Apply", async () => {
    await apply({ kind: "failed", failure: "The model's hash could not be computed." });
    expect(line()).toBe("Not applied: SWBPIPE could not run this change, and the model is unchanged. Apply again.");
    expect(byId("apply-reviewed-draft")).not.toBeDisabled();
    expect(document.activeElement).toBe(byId("apply-reviewed-draft"));
  });
  it("should-fix 1: an outcome is not left beside V7 once the model changes", async () => {
    await add(refusedWith(finding("OP-X", "Bad.", "Fix.")));
    expect(line()).toBe("Not added: the engine refused node N-900. Fix.");
    fireEvent.click(byId("swap-model"));
    expect(message()).toBe("The model changed. Add again to review the current draft.");
    expect(screen.queryByTestId("viewport-draft-outcome")).toBeNull();
  });
});

describe("round one's second reader: B4' and SF1 at the viewport's Add", () => {
  // The Add's reply is held, as a person's Add waits on the engine, while the selection or the model changes.
  const held = () => { let resolve!: (result: AddDraftResult) => void; const promise = new Promise<AddDraftResult>((r) => { resolve = r; }); return { promise, resolve }; };
  const view = (model: PreviewModel, selection: { type: "node"; id: string }, onAddDraft: () => Promise<AddDraftResult>, tool: "node" | "pipe") =>
    <DisplayUnitsProvider initialPreference="SI"><PipeViewport model={model} armedCreationTool={tool} selection={selection} onSelect={vi.fn()} onQueueIntent={vi.fn()}
      onAddDraft={onAddDraft} onApplyDraft={async () => refusedWith(finding("A", "a"))} /></DisplayUnitsProvider>;
  it("B4': a selection change during Add leaves the form usable once the Add returns", async () => {
    const model = demo(), reply = held();
    const shown = render(view(model, { type: "node", id: model.nodes[0].id }, () => reply.promise, "node"));
    fillNode();
    fireEvent.click(byId("queue-explicit-node-intent"));
    shown.rerender(view(model, { type: "node", id: model.nodes[1].id }, () => reply.promise, "node"));
    await act(async () => reply.resolve({ kind: "overtaken", by: "model" }));
    expect(message()).toBe("The affected selection changed. Add again to review the current draft.");
    expect(byId("queue-explicit-node-intent")).not.toBeDisabled();
    expect(byId("viewport-create-node-id")).toHaveValue("N-900");
  });
  it("B4': a publication to the same project during Add keeps the pipe entered (P-900 and its label); V7 is said", async () => {
    const model = demo(), reply = held(), selection = { type: "node" as const, id: model.nodes[0].id };
    const shown = render(view(model, selection, () => reply.promise, "pipe"));
    chooseVirtualTarget("viewport-create-pipe-from", model.nodes[0].id);
    chooseVirtualTarget("viewport-create-pipe-to", model.nodes[1].id);
    chooseVirtualTarget("viewport-create-pipe-material", model.materials![0].id);
    for (const [key, value] of Object.entries({ id: "P-900", label: "Example pipe", od: "0.168", wall: "0.007", "yref-x": "0", "yref-y": "0", "yref-z": "1", provenance: "invented" })) {
      fireEvent.change(byId(`viewport-create-pipe-${key}`), { target: { value } });
    }
    if (byId("viewport-create-pipe-length-unit").getAttribute("data-value") !== "m") chooseCompactOption(byId("viewport-create-pipe-length-unit"), "m");
    fireEvent.click(byId("queue-explicit-pipe-intent"));
    const changed = structuredClone(model);
    changed.nodes[changed.nodes.length - 1].label = "An unrelated edit";
    shown.rerender(view(changed, selection, () => reply.promise, "pipe"));
    await act(async () => reply.resolve({ kind: "overtaken", by: "model" }));
    expect(message()).toBe("The model changed. Add again to review the current draft.");
    expect(byId("viewport-create-pipe-id")).toHaveValue("P-900");
    expect(byId("viewport-create-pipe-label")).toHaveValue("Example pipe");
  });
  it("SF1: Add says its overtaking by the returned cause: the model, V7; a Clear, V2", async () => {
    await add({ kind: "overtaken", by: "model" });
    expect(message()).toBe("The model changed. Add again to review the current draft.");
  });
});


describe("round two, A3 (Agent 0): a later publication withdraws only the start the Apply armed, never one the person chose", () => {
  const held = <T,>() => { let resolve!: (value: T) => void; const promise = new Promise<T>((r) => { resolve = r; }); return { promise, resolve }; };
  const reviewOf = (submission: DraftSubmission, generation: number): AddDraftResult => ({ kind: "reviewed", review: {
    reviewId: "r2-continued", generation, basisRevision: 1, basisEpoch: 1, basisHash: { value: "sha256:x" } as never, submission,
    outcome: { mode: "validate_only", diff_preview: [], diagnostics: [] } as unknown as OperationOutcome } });
  const from = () => byId("viewport-create-pipe-from").querySelector(".virtual-target-picker-current");
  async function continuedRoute(chooseAgain: boolean) {
    const model = demo(), selection = { type: "node" as const, id: model.nodes[0].id };
    const applied = held<ApplyOutcome>(), secondAdd = held<AddDraftResult>();
    const onAdd = vi.fn((submission: DraftSubmission, generation: number) => Promise.resolve(reviewOf(submission, generation)));
    onAdd.mockImplementationOnce((submission, generation) => Promise.resolve(reviewOf(submission, generation))).mockImplementationOnce(() => secondAdd.promise);
    const view = (shown: PreviewModel, token: string | null) => <DisplayUnitsProvider initialPreference="SI"><PipeViewport model={shown} modelCommitToken={token}
      armedCreationTool="pipe" selection={selection} onSelect={vi.fn()} onQueueIntent={vi.fn()} onAddDraft={onAdd} onApplyDraft={() => applied.promise} /></DisplayUnitsProvider>;
    const screenNow = render(view(model, null));
    chooseVirtualTarget("viewport-create-pipe-from", model.nodes[0].id);
    chooseVirtualTarget("viewport-create-pipe-to", model.nodes[1].id);
    chooseVirtualTarget("viewport-create-pipe-material", model.materials![0].id);
    for (const [key, value] of Object.entries({ id: "P-901", label: "First", od: "0.168", wall: "0.007", "yref-x": "0", "yref-y": "0", "yref-z": "1", provenance: "invented" })) {
      fireEvent.change(byId(`viewport-create-pipe-${key}`), { target: { value } });
    }
    if (byId("viewport-create-pipe-length-unit").getAttribute("data-value") !== "m") chooseCompactOption(byId("viewport-create-pipe-length-unit"), "m");
    fireEvent.click(byId("continue-pipe-after-queue"));
    await act(async () => { fireEvent.click(byId("queue-explicit-pipe-intent")); });
    fireEvent.click(byId("apply-reviewed-draft"));
    // The view's own publication (its review's token) arms the continuation from the route's end.
    const own = structuredClone(model);
    own.nodes[0].label = "own publication";
    screenNow.rerender(view(own, "r2-continued"));
    await act(async () => applied.resolve(APPLIED));
    expect(from()).toHaveTextContent(model.nodes[1].id);
    if (chooseAgain) {
      // The person chooses another start, then the same node again: a choice of their own.
      chooseVirtualTarget("viewport-create-pipe-from", model.nodes[0].id);
      chooseVirtualTarget("viewport-create-pipe-from", model.nodes[1].id);
    }
    fireEvent.click(screen.getByRole("radio", { name: "Existing node" }));
    chooseVirtualTarget("viewport-create-pipe-to", model.nodes[0].id);
    fireEvent.change(byId("viewport-create-pipe-id"), { target: { value: "P-SECOND" } });
    fireEvent.change(byId("viewport-create-pipe-label"), { target: { value: "Second" } });
    fireEvent.click(byId("queue-explicit-pipe-intent"));
    // A later publication, not this view's (another place's change, or an Undo), while the second Add is held.
    const later = structuredClone(own);
    later.nodes[0].label = "a later publication";
    screenNow.rerender(view(later, null));
    await act(async () => secondAdd.resolve({ kind: "overtaken", by: "model" }));
    return model;
  }
  it("a start chosen again by the person, the same node, stays through a held second Add that a later publication overtook", async () => {
    const model = await continuedRoute(true);
    expect(from()).toHaveTextContent(model.nodes[1].id);
    expect(byId("viewport-create-pipe-id")).toHaveValue("P-SECOND");
    expect(byId("viewport-create-pipe-label")).toHaveValue("Second");
  });
  it("a start the Apply armed and the person left is still withdrawn (commit 42)", async () => {
    await continuedRoute(false);
    expect(from()).toHaveTextContent("No target selected");
    expect(byId("continue-pipe-after-queue")).not.toBeChecked();
    expect(byId("viewport-create-pipe-id")).toHaveValue("P-SECOND");
  });
});

describe("round two (Agent 0's nit): a selection change leaves no earlier outcome beside V8", () => {
  it("an Add's refusal said, then the selection changes: V8 alone, the refusal gone", async () => {
    const model = demo();
    const view = (id: string) => <DisplayUnitsProvider initialPreference="SI"><PipeViewport model={model} armedCreationTool="node" selection={{ type: "node", id }}
      onSelect={vi.fn()} onQueueIntent={vi.fn()} onAddDraft={async () => refusedWith(finding("OP-A", "a", "Do b."))}
      onApplyDraft={async () => APPLIED} /></DisplayUnitsProvider>;
    const shown = render(view(model.nodes[0].id));
    fillNode();
    await act(async () => { fireEvent.click(byId("queue-explicit-node-intent")); });
    expect(screen.getByTestId("viewport-draft-outcome-line")).toHaveTextContent(/^Not added: the engine refused/);
    shown.rerender(view(model.nodes[1].id));
    expect(message()).toBe("The affected selection changed. Add again to review the current draft.");
    expect(screen.queryByTestId("viewport-draft-outcome")).toBeNull();
  });
});
