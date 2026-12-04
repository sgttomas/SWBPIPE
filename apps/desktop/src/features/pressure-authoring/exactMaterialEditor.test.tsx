// Cleanup C1 (PR 703 round one, Astra's finding 4): the alternate exact-material editor ("Create explicit E/nu
// material", whose inputs also serve the Inspector's constitutive editor) uses the ruled C8 sentences: the derived-G
// line, the pending line and the Poisson's ratio refusal, shown exactly, without "Error:"; a ν given a unit other than
// 1 is refused in place, before queueing; the derived line waits for E's unit (PR 703 round two) and for ν's unit to
// be 1 (round three). Every value is invented test input.
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { buildBlankModelDocument } from "../../services/projectService";
import { DERIVED_SHEAR_MODULUS_PENDING, POISSON_RATIO_REFUSAL } from "../../services/exactModelWords";
import { MaterialConstitutiveForm, PressureAuthoringPanel } from "./PressureAuthoringPanel";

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

  it.each([["out of range", "0.5", "1"], ["cleared", "", "1"], ["given a stress unit", "0.25", "MPa"], ["given no unit", "0.25", ""]])(
    "refuses a %s ν in place with exactly the ruled sentence and queues nothing", async (_case, value, unit) => {
      const { details, change, queue } = mountForm();
      change("Elastic modulus E value", "200"); change("Elastic modulus E unit", "GPa");
      change("Poisson ratio nu value", value); change("Poisson ratio nu unit", unit);
      fireEvent.click(screen.getByRole("button", { name: "Queue exact material" }));
      await waitFor(() => expect(details.querySelector('[role="alert"]')?.textContent).toBe(POISSON_RATIO_REFUSAL));
      expect(queue).not.toHaveBeenCalled();
    });

  it("keeps the pending line while E has no unit", () => {
    const { details, change } = mountForm();
    change("Elastic modulus E value", "200"); change("Poisson ratio nu value", "0.25"); change("Poisson ratio nu unit", "1");
    expect(screen.getByTestId("exact-material-derived-shear")).toHaveTextContent(DERIVED_SHEAR_MODULUS_PENDING);
    change("Elastic modulus E unit", "GPa");
    expect(details).toHaveTextContent("Shear modulus G = E / (2(1 + ν)): 80 GPa, derived from E and ν; not entered.");
  });

  // PR 703 round three (Astra's 2; Gemini): ν is a pure number, so no G is shown for a ν whose unit is not 1; the form
  // refuses that pair on Queue, and the line does not report a value for it meanwhile.
  it.each([["no unit", ""], ["a stress unit", "MPa"]])("keeps the pending line while ν has %s, and derives G once it is 1", (_case, unit) => {
    const { change } = mountForm();
    change("Elastic modulus E value", "200"); change("Elastic modulus E unit", "GPa");
    change("Poisson ratio nu value", "0.25"); change("Poisson ratio nu unit", unit);
    expect(screen.getByTestId("exact-material-derived-shear").textContent).toBe(DERIVED_SHEAR_MODULUS_PENDING);
    change("Poisson ratio nu unit", "1");
    expect(screen.getByTestId("exact-material-derived-shear").textContent).toBe("Shear modulus G = E / (2(1 + ν)): 80 GPa, derived from E and ν; not entered.");
  });
});

describe("the Inspector's constitutive editor for an exact-route material", () => {
  function mountEditor() {
    const model = buildBlankModelDocument(new Date("2026-12-04T00:00:00Z"));
    model.materials = [{ id: "material:C1", label: "Invented", constitutive_basis: "homogeneous_isotropic_E_nu_v1",
      elastic_modulus: { value: 200, unit: "GPa" }, poisson_ratio: { value: 0.3, unit: "1" }, provenance: "invented" }];
    const queue = vi.fn();
    render(<MaterialConstitutiveForm model={model} selection={{ type: "material", id: "material:C1" }} onQueueIntent={queue} />);
    const section = screen.getByRole("region", { name: "Exact material constitutive inputs" });
    const change = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });
    return { section, change, queue };
  }

  it.each([["given a stress unit", "0.25", "MPa"], ["cleared", "", "1"]])(
    "refuses a %s ν in place with exactly the ruled sentence and queues nothing", async (_case, value, unit) => {
      const { section, change, queue } = mountEditor();
      change("Poisson ratio nu value", value); change("Poisson ratio nu unit", unit);
      fireEvent.click(screen.getByRole("button", { name: "Queue constitutive properties" }));
      await waitFor(() => expect(section.parentElement!.querySelector('[role="alert"]')?.textContent).toBe(POISSON_RATIO_REFUSAL));
      expect(queue).not.toHaveBeenCalled();
    });

  it.each([["no unit", ""], ["a stress unit", "MPa"]])("keeps the pending line while ν has %s (PR 703 round three)", (_case, unit) => {
    const { change } = mountEditor();
    change("Elastic modulus E value", "200"); change("Poisson ratio nu value", "0.25"); change("Poisson ratio nu unit", unit);
    expect(screen.getByTestId("exact-material-derived-shear").textContent).toBe(DERIVED_SHEAR_MODULUS_PENDING);
    change("Poisson ratio nu unit", "1");
    expect(screen.getByTestId("exact-material-derived-shear").textContent).toBe("Shear modulus G = E / (2(1 + ν)): 80 GPa, derived from E and ν; not entered.");
  });

  it("keeps the pending line once E's unit is cleared", () => {
    const { change } = mountEditor();
    expect(screen.getByTestId("exact-material-derived-shear")).toHaveTextContent("76.9230769231 GPa");
    change("Elastic modulus E unit", "");
    expect(screen.getByTestId("exact-material-derived-shear")).toHaveTextContent(DERIVED_SHEAR_MODULUS_PENDING);
  });
});
