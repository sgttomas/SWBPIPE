// Cleanup C1 (PR 703 round one, Astra's finding 4): the alternate exact-material editor ("Create explicit E/nu
// material", whose inputs also serve the Inspector's constitutive editor) uses the ruled C8 sentences: the derived-G
// line, the pending line and the Poisson's ratio refusal. Every value is invented test input.
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { buildBlankModelDocument } from "../../services/projectService";
import { DERIVED_SHEAR_MODULUS_PENDING, POISSON_RATIO_REFUSAL } from "../../services/exactModelWords";
import { PressureAuthoringPanel } from "./PressureAuthoringPanel";

afterEach(cleanup);

function mountForm() {
  const model = buildBlankModelDocument(new Date("2026-12-04T00:00:00Z"));
  const queue = vi.fn();
  const { container } = render(<PressureAuthoringPanel model={model} selection={{ type: "project", id: model.project.id }} onQueueIntent={queue} />);
  const details = [...container.querySelectorAll("details")].find((item) => item.querySelector("summary")?.textContent === "Create explicit E/nu material")!;
  details.open = true;
  const change = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });
  change("Constitutive basis", "homogeneous_isotropic_E_nu_v1");
  change("Exact material ID", "material:form"); change("Exact material label", "Invented");
  change("Constitutive provenance", "invented");
  return { details, change, queue };
}

describe("the alternate exact-material editor", () => {
  it("shows the pending line, then the derived G with E's unit once E and ν are entered", () => {
    const { details, change } = mountForm();
    expect(details).toHaveTextContent(DERIVED_SHEAR_MODULUS_PENDING);
    change("Elastic modulus E value", "200"); change("Elastic modulus E unit", "GPa");
    change("Poisson ratio nu value", "0.3"); change("Poisson ratio nu unit", "1");
    expect(details).toHaveTextContent("Shear modulus G = E / (2(1 + ν)): 76.9230769231 GPa, derived from E and ν; not entered.");
  });

  it.each([["out of range", "0.5"], ["cleared", ""]])("refuses a %s ν with the ruled sentence and queues nothing", async (_case, value) => {
    const { details, change, queue } = mountForm();
    change("Elastic modulus E value", "200"); change("Elastic modulus E unit", "GPa");
    change("Poisson ratio nu value", value); change("Poisson ratio nu unit", "1");
    fireEvent.click(screen.getByRole("button", { name: "Queue exact material" }));
    await waitFor(() => expect(details).toHaveTextContent(POISSON_RATIO_REFUSAL));
    expect(details).not.toHaveTextContent("Poisson ratio requires unit 1");
    expect(queue).not.toHaveBeenCalled();
  });
});
