// The self-weight plan makes a new case and adds weight to no existing case (the generator refuses
// an existing case ID). Where a person asks it for an existing case, the panel says first what to do
// instead, then the generator's own refusal. Actual candidate wasm services; invented data.
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { SelfWeightPlanPanel, existingCaseWords } from "./SelfWeightPlanPanel";
import { loadPreviewModel } from "../../services/previewService";

afterEach(cleanup);
const enter = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });

describe("a self-weight plan asked for an existing case", () => {
  it("leads the generator's refusal with the way to a case's own generated weight", async () => {
    const model = structuredClone(await loadPreviewModel());
    const existing = model.load_cases[0].id;
    render(<SelfWeightPlanPanel model={model} selection={{ type: "project", id: model.project.id }} onQueueBatch={vi.fn()}
      selectedPipeRefs={[model.pipe_segments[0].id]} />);
    enter("Self-weight case ID", existing);
    enter("Self-weight case label", "Invented weight");
    enter("Gravity value", "-9.80665");
    enter("Gravity unit", "m/s^2");
    fireEvent.change(screen.getByLabelText("Gravity direction"), { target: { value: "global_y" } });
    enter("Self-weight provenance", "Invented explicit inputs only");
    fireEvent.click(screen.getByRole("button", { name: "Use selected pipes" }));
    fireEvent.click(screen.getByRole("button", { name: "Generate self-weight plan" }));
    const alert = await waitFor(() => screen.getByRole("alert"));
    expect(alert).toHaveTextContent(existingCaseWords(existing, model));
    expect(alert).toHaveTextContent("The existing case keeps what it holds until it is deleted.");
    expect(alert).toHaveTextContent("removes everything it holds");
    expect(alert).toHaveTextContent("SELF_WEIGHT_INPUT_INVALID");
    expect(alert.textContent!.indexOf("start it here under a new case ID")).toBeLessThan(alert.textContent!.indexOf("SELF_WEIGHT_INPUT_INVALID"));
  });
});
