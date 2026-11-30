// DEL-07-03 REQ-017, LIM-052: the self-weight plan generates weight for a new case only. Asked for an
// existing case's id, the panel shows the generator's own refusal, `SELF_WEIGHT_INPUT_INVALID`, as the
// generator returns it, and nothing of its own. Actual candidate wasm services; invented data.
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { SelfWeightPlanPanel } from "./SelfWeightPlanPanel";
import { loadPreviewModel } from "../../services/previewService";

afterEach(cleanup);
const enter = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });

describe("a self-weight plan asked for an existing case", () => {
  it("shows the generator's refusal of the existing case id, and queues nothing", async () => {
    const model = structuredClone(await loadPreviewModel());
    const existing = model.load_cases[0].id;
    const queue = vi.fn();
    render(<SelfWeightPlanPanel model={model} selection={{ type: "project", id: model.project.id }} onQueueBatch={queue}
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
    expect(alert).toHaveTextContent("SELF_WEIGHT_INPUT_INVALID: case identity collides with existing case or primitive load");
    expect(queue).not.toHaveBeenCalled();
  }, 120000);
});
