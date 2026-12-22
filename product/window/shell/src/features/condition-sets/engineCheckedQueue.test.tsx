// Round two of #649 (reader C, finding 3): the shared queue dropped an outcome already shown when the model or
// the record changed, but a reply still in flight was then published beside the next record. The rule: an outcome
// belongs to the model and the record it was pressed on, and is shown only while both are still what the editor
// shows. The change itself is still queued or refused as before. The engine's reply is deferred here; everything
// else is the hook as the forms use it. Invented values.
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { EditorOperationIntent, OperationOutcome, OperationOutcomeDiagnostic, PreviewModel } from "../../types";
import { EngineFeedback, useEngineCheckedQueue } from "./engineCheckedQueue";
import { HandOverContext, createHandOvers } from "../workspace/handOvers";

const reply = vi.hoisted(() => ({ release: null as null | ((outcome: Partial<OperationOutcome>) => void) }));
vi.mock("../../services/operationService", () => ({
  validateModelOperation: () => new Promise((resolve) => { reply.release = resolve; })
}));
vi.mock("../../services/hashService", async (original) => ({
  ...await original<typeof import("../../services/hashService")>(),
  computeModelHash: async () => "sha256:invented"
}));
afterEach(() => { cleanup(); reply.release = null; });

const finding: OperationOutcomeDiagnostic = { id: "d:1", code: "INVENTED_WARNING", severity: "warning", message: "an invented warning", remediation: "An invented remediation.", affected_refs: ["record:A"], source: "test" };
const intentFor = (record: string): EditorOperationIntent => ({
  operation_id: `op:${record}`, target: { object_type: "Load", ref: record }, change: { field_path: "f", field_label: `Invented change of ${record}` }
} as unknown as EditorOperationIntent);
const modelA = { project: { id: "project:A" } } as unknown as PreviewModel;
const modelB = { project: { id: "project:B" } } as unknown as PreviewModel;

function Form({ model, record, onQueueIntent }: { model: PreviewModel; record: string; onQueueIntent: (intent: EditorOperationIntent) => void }) {
  const queue = useEngineCheckedQueue({ model, onQueueIntent }, undefined, record);
  return <>
    <button type="button" data-testid="press" onClick={() => void queue.submit(() => intentFor(record))}>Queue</button>
    <EngineFeedback error={queue.error} notice={queue.notice} diagnostics={queue.diagnostics} testId="form" />
  </>;
}
const shown = () => ({
  notice: screen.queryByTestId("form-notice")?.textContent ?? null,
  error: screen.queryByTestId("form-error")?.textContent ?? null,
  findings: screen.queryAllByTestId(/^form-diagnostic-/).length
});

describe("the shared queue shows an outcome only beside the model and the record it was pressed on", () => {
  it("shows the reply when nothing changed while it was in flight", async () => {
    const onQueueIntent = vi.fn();
    render(<Form model={modelA} record="record:A" onQueueIntent={onQueueIntent} />);
    fireEvent.click(screen.getByTestId("press"));
    await vi.waitFor(() => expect(reply.release).not.toBeNull());
    await act(async () => reply.release!({ diagnostics: [finding] }));
    expect(shown()).toEqual({ notice: "Invented change of record:A checked by the operation engine and queued for Review/Apply.", error: null, findings: 1 });
    expect(onQueueIntent).toHaveBeenCalledTimes(1);
  });

  it("does not show a reply that arrives after the record changed; the change is still queued", async () => {
    const onQueueIntent = vi.fn();
    const view = render(<Form model={modelA} record="record:A" onQueueIntent={onQueueIntent} />);
    fireEvent.click(screen.getByTestId("press"));
    await vi.waitFor(() => expect(reply.release).not.toBeNull());
    view.rerender(<Form model={modelA} record="record:B" onQueueIntent={onQueueIntent} />);
    await act(async () => reply.release!({ diagnostics: [finding] }));
    expect(shown()).toEqual({ notice: null, error: null, findings: 0 });
    expect(onQueueIntent).toHaveBeenCalledTimes(1);
    expect(onQueueIntent.mock.calls[0][0].target.ref).toBe("record:A");
  });

  it("does not show a refusal that arrives after the record changed; nothing is queued", async () => {
    const onQueueIntent = vi.fn();
    const view = render(<Form model={modelA} record="record:A" onQueueIntent={onQueueIntent} />);
    fireEvent.click(screen.getByTestId("press"));
    await vi.waitFor(() => expect(reply.release).not.toBeNull());
    view.rerender(<Form model={modelA} record="record:B" onQueueIntent={onQueueIntent} />);
    await act(async () => reply.release!({ diagnostics: [{ ...finding, severity: "blocking" }] }));
    expect(shown()).toEqual({ notice: null, error: null, findings: 0 });
    expect(onQueueIntent).not.toHaveBeenCalled();
  });

  it("does not show a reply that arrives after the model changed; nothing is queued, as before", async () => {
    const onQueueIntent = vi.fn();
    const view = render(<Form model={modelA} record="record:A" onQueueIntent={onQueueIntent} />);
    fireEvent.click(screen.getByTestId("press"));
    await vi.waitFor(() => expect(reply.release).not.toBeNull());
    view.rerender(<Form model={modelB} record="record:A" onQueueIntent={onQueueIntent} />);
    await act(async () => reply.release!({ diagnostics: [finding] }));
    expect(shown()).toEqual({ notice: null, error: null, findings: 0 });
    expect(onQueueIntent).not.toHaveBeenCalled();
  });
});

// Pull request 649's given case, carried by 644 (repair d's route): a refusal whose reply arrives after the person moved
// to another record is shown nowhere in the form, so it is said beside the review queue of the session it was raised
// in; so is a change not queued because the model changed meanwhile. Under the session's hand-overs.
describe("what the form no longer shows is said beside the review queue (649's given case)", () => {
  function inSession() {
    const report = vi.fn();
    const handOvers = createHandOvers(() => false, report, () => 7, () => null);
    const wrap = (model: PreviewModel, record: string, onQueueIntent: (intent: EditorOperationIntent) => void) =>
      <HandOverContext.Provider value={handOvers}><Form model={model} record={record} onQueueIntent={onQueueIntent} /></HandOverContext.Provider>;
    return { report, wrap };
  }
  it("a refusal that arrives after the record changed: nothing queued, nothing shown in the form, said beside the review queue", async () => {
    const onQueueIntent = vi.fn();
    const { report, wrap } = inSession();
    const view = render(wrap(modelA, "record:A", onQueueIntent));
    fireEvent.click(screen.getByTestId("press"));
    await vi.waitFor(() => expect(reply.release).not.toBeNull());
    view.rerender(wrap(modelA, "record:B", onQueueIntent));
    await act(async () => reply.release!({ diagnostics: [{ ...finding, severity: "blocking" }] }));
    expect(shown()).toEqual({ notice: null, error: null, findings: 0 });
    expect(onQueueIntent).not.toHaveBeenCalled();
    expect(report.mock.calls).toEqual([["Not queued: Invented change of record:A was refused by the operation engine. Its findings were not shown, because its form no longer showed that record; queue it again from that record to see them.", 7]]);
  });
  it("control: the same refusal while the form shows its record is said in the form, not beside the queue", async () => {
    const onQueueIntent = vi.fn();
    const { report, wrap } = inSession();
    render(wrap(modelA, "record:A", onQueueIntent));
    fireEvent.click(screen.getByTestId("press"));
    await vi.waitFor(() => expect(reply.release).not.toBeNull());
    await act(async () => reply.release!({ diagnostics: [{ ...finding, severity: "blocking" }] }));
    expect(shown()).toEqual({ notice: null, error: "Invented change of record:A was refused by the operation engine; nothing was queued.", findings: 1 });
    expect(report).not.toHaveBeenCalled();
  });
  it("a reply that arrives after the model changed: nothing queued, said beside the review queue", async () => {
    const onQueueIntent = vi.fn();
    const { report, wrap } = inSession();
    const view = render(wrap(modelA, "record:A", onQueueIntent));
    fireEvent.click(screen.getByTestId("press"));
    await vi.waitFor(() => expect(reply.release).not.toBeNull());
    view.rerender(wrap(modelB, "record:A", onQueueIntent));
    await act(async () => reply.release!({ diagnostics: [finding] }));
    expect(shown()).toEqual({ notice: null, error: null, findings: 0 });
    expect(onQueueIntent).not.toHaveBeenCalled();
    expect(report.mock.calls).toEqual([["Not queued: The model or pending changes changed. Review this draft and queue it again.", 7]]);
  });
});
