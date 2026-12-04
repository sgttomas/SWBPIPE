// Cleanup C1 (PR 703 round one, Astra's findings 1 and 5): the Materials grid on an exact-route document. A cleared or
// unadmitted Poisson's ratio is refused with the ruled sentence and nothing is queued (it never becomes 0); the derived
// G is shown with its unit, in the cell and in its accessible name. Every value is invented test input.
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { buildBlankModelDocument } from "../../services/projectService";
import { POISSON_RATIO_REFUSAL } from "../../services/exactModelWords";
import type { EditorOperationIntent, PreviewModel } from "../../types";
import { ModelTree } from "./ModelTree";

const ID = "material:C1";
function exactMaterialModel(): PreviewModel {
  const model = buildBlankModelDocument(new Date("2026-12-04T00:00:00Z"));
  model.materials = [{ id: ID, label: "Invented", constitutive_basis: "homogeneous_isotropic_E_nu_v1",
    elastic_modulus: { value: 200, unit: "GPa" }, poisson_ratio: { value: 0.3, unit: "1" }, provenance: "invented" }];
  return model;
}

beforeEach(() => {
  // The grid virtualises its rows: give the layout a size jsdom does not have.
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue({ x: 0, y: 0, left: 0, top: 0, right: 400, bottom: 250, width: 400, height: 250, toJSON: () => ({}) });
  vi.spyOn(HTMLElement.prototype, "getClientRects").mockReturnValue([{ width: 400, height: 250 }] as unknown as DOMRectList);
});
afterEach(() => { cleanup(); vi.restoreAllMocks(); });

function mountGrid() {
  const model = exactMaterialModel();
  const queue = vi.fn<(intent: EditorOperationIntent) => void>();
  render(<ModelTree model={model} selection={{ type: "material", id: ID }} onSelect={vi.fn()} onQueueIntent={queue} />);
  fireEvent.click(screen.getByTestId("layout-mode-grid"));
  return queue;
}
function reviewPoisson(value: string) {
  fireEvent.click(screen.getByTestId("material-grid-review-disclosure"));
  fireEvent.doubleClick(screen.getByTestId(`review-cell-${ID}-poisson`));
  const field = document.querySelector(`input[aria-label="${ID} Poisson"]`)!;
  fireEvent.change(field, { target: { value } });
  fireEvent.click(screen.getByTestId("queue-entity-grid-intents"));
}

describe("the Materials grid on an exact-route document", () => {
  it.each([["cleared", ""], ["out of range", "0.5"], ["not a number", "abc"]])(
    "a %s Poisson's ratio is refused with the ruled sentence, and nothing is queued", (_case, value) => {
      const queue = mountGrid();
      reviewPoisson(value);
      expect(queue).not.toHaveBeenCalled();
      expect(screen.getAllByText(POISSON_RATIO_REFUSAL).length).toBeGreaterThan(0);
    });

  it("an admitted Poisson's ratio is queued as the material's constitutive properties with that ν", () => {
    const queue = mountGrid();
    reviewPoisson("0.25");
    expect(queue).toHaveBeenCalledOnce();
    expect(JSON.parse(queue.mock.calls[0][0].change.after).poisson_ratio).toEqual({ value: 0.25, unit: "1" });
  });

  it("shows the derived G with its unit in the cell and in its accessible name", () => {
    mountGrid();
    const cell = screen.getByTestId(`table-cell-${ID}-shear-derived`);
    expect(cell).toHaveTextContent("76.9230769231 GPa");
    expect(cell).toHaveAttribute("aria-label", `${ID} Shear (derived): 76.9230769231 GPa`);
  });
});
