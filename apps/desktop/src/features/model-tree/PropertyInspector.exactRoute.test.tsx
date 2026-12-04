// Cleanup C1 (DEL-07-03 material editor; REQ-010): on the exact-route blank, Create Material asks for E and Poisson's
// ratio and shows G as derived, never entered; a material reads by E, ν and the derived G; Create Section says where
// a pipe's corrosion allowance and mill tolerance are entered. Every value is invented test input.
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { buildBlankModelDocument } from "../../services/projectService";
import type { EditorOperationIntent, EntityRef, PreviewModel } from "../../types";
import { DisplayUnitsProvider } from "../display-units";
import { selectedPropertyRows } from "../model-workspace/modelView";
import { PropertyInspector } from "./PropertyInspector";
import {
  DERIVED_SHEAR_MODULUS_LABEL, DERIVED_SHEAR_MODULUS_PENDING, POISSON_RATIO_LABEL, POISSON_RATIO_REFUSAL, SHARED_SECTION_ALLOWANCE_NOTE
} from "../../services/exactModelWords";

afterEach(cleanup);

function exactModel(): PreviewModel {
  const model = buildBlankModelDocument(new Date("2026-01-01T00:00:00Z"));
  // The material form takes its modulus unit from the project's pressure unit.
  model.project.units = { ...model.project.units, pressure: "MPa", stress: "MPa" };
  return model;
}

function mount(selection: EntityRef, model = exactModel()) {
  const queue = vi.fn<(intent: EditorOperationIntent) => void>();
  render(<DisplayUnitsProvider initialPreference="SI"><PropertyInspector model={model} selection={selection} onQueueIntent={queue} /></DisplayUnitsProvider>);
  return queue;
}
const byId = (testId: string) => screen.getByTestId(testId);
const type = (testId: string, value: string) => fireEvent.change(byId(testId), { target: { value } });

describe("Create Material on an exact-route document", () => {
  it("asks for E and Poisson's ratio, shows G as derived, refuses ν outside the engine's range, and queues the E/ν basis", async () => {
    const queue = mount({ type: "project", id: "project" });
    await waitFor(() => expect(byId("create-material-id")).toHaveValue("material:M-1"));
    expect(screen.queryByTestId("create-material-shear")).toBeNull();
    expect(byId("create-material-poisson").closest("label")).toHaveTextContent(POISSON_RATIO_LABEL);
    expect(byId("create-material-derived-shear")).toHaveTextContent(DERIVED_SHEAR_MODULUS_PENDING);
    const button = byId("queue-create-material-intent");
    type("create-material-elastic", "200000");
    expect(button).toBeDisabled();
    type("create-material-poisson", "0.5");
    expect(byId("create-material-poisson-refusal")).toHaveTextContent(POISSON_RATIO_REFUSAL);
    expect(button).toBeDisabled();
    type("create-material-poisson", "0.3");
    expect(screen.queryByTestId("create-material-poisson-refusal")).toBeNull();
    expect(byId("create-material-derived-shear")).toHaveTextContent(
      "Shear modulus G = E / (2(1 + ν)): 76923.0769231 MPa, derived from E and ν; not entered.");
    expect(button).toBeEnabled();
    fireEvent.click(button);
    const intent = queue.mock.calls.at(-1)![0];
    expect(intent.change).toMatchObject({ change_kind: "create_material", unit: "MPa", dimension: "stress" });
    const after = JSON.parse(intent.change.after);
    expect(after).toMatchObject({ constitutive_basis: "homogeneous_isotropic_E_nu_v1", elastic_modulus: { value: 200000, unit: "MPa" }, poisson_ratio: { value: 0.3, unit: "1" } });
    expect(after).not.toHaveProperty("shear_modulus");
  });

  // PR 703 round two (Astra's finding 4): a ν the person clears is refused in place, as in the grid and the editors;
  // a fresh form, where nothing is entered yet, says nothing.
  it("a cleared ν shows the ruled refusal in place and Queue stays disabled; a fresh form shows none", async () => {
    mount({ type: "project", id: "project" });
    await waitFor(() => expect(byId("create-material-id")).toHaveValue("material:M-1"));
    expect(screen.queryByTestId("create-material-poisson-refusal")).toBeNull();
    type("create-material-elastic", "200000");
    type("create-material-poisson", "0.3");
    expect(byId("queue-create-material-intent")).toBeEnabled();
    type("create-material-poisson", "");
    expect(byId("create-material-poisson-refusal").textContent).toBe(POISSON_RATIO_REFUSAL);
    expect(byId("queue-create-material-intent")).toBeDisabled();
  });

  it("Create Section says a shared section holds OD and wall, and where the allowance is entered", () => {
    mount({ type: "project", id: "project" });
    expect(byId("create-section-allowance-note")).toHaveTextContent(SHARED_SECTION_ALLOWANCE_NOTE);
  });
});

describe("a material on an exact-route document", () => {
  it("reads by E, Poisson's ratio and the derived G, with no shear modulus row", () => {
    const model = exactModel();
    model.materials = [{ id: "material:X", label: "Invented", constitutive_basis: "homogeneous_isotropic_E_nu_v1",
      elastic_modulus: { value: 200000, unit: "MPa" }, poisson_ratio: { value: 0.3, unit: "1" }, provenance: "invented" }];
    const rows = Object.fromEntries(selectedPropertyRows(model, { type: "material", id: "material:X" }).map(([label, value]) => [label, value.text]));
    expect(rows[POISSON_RATIO_LABEL]).toBe("0.3");
    expect(rows[DERIVED_SHEAR_MODULUS_LABEL]).toBe("76923.0769231 MPa");
    expect(rows).not.toHaveProperty("Shear modulus");
  });
});
