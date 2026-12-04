// Cleanup C1: what the exact-route blank asks where a model is authored, through the session and the engine.
// - New case is one batch (its create and an empty region list): one Apply, one undo checkpoint that removes the
//   case whole (Agent 0's condition), and the case states that it carries no pressure.
// - The Materials grid's Poisson's ratio edits the material's constitutive properties, admitted by the engine.
// Every value is invented test input.
import { act, renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import * as previewService from "../../services/previewService";
import { applyModelOperation } from "../../services/operationService";
import { computeModelHash } from "../../services/hashService";
import { BLANK_PRESSURE_CONTRACT, buildBlankModelDocument } from "../../services/projectService";
import { buildGridOperationIntent } from "./table/modelTableAdapter";
import { exactMaterialGridColumns } from "../model-tree/ModelTree";
import { loadCaseAuthoringPaths } from "../load-cases/LoadCaseManagerPanel";
import { useWorkspaceSession } from "./workspaceSession";
import type { PreviewModel } from "../../types";

const AT = new Date("2026-11-04T00:00:00Z");

describe("New case on the exact-route blank", () => {
  it("applies as one batch with an empty region list, and one Undo removes the case whole", async () => {
    vi.spyOn(previewService, "loadPreviewModel").mockResolvedValue(buildBlankModelDocument(AT));
    const { result } = renderHook(() => useWorkspaceSession());
    await waitFor(() => expect(result.current.model.model?.pressure_contract).toEqual(BLANK_PRESSURE_CONTRACT));
    const basis = result.current.model.model!;
    const { defaultLoadCaseDraft, buildCreateLoadCaseIntent, newExactLoadCaseBatch } = loadCaseAuthoringPaths;
    const batch = newExactLoadCaseBatch(buildCreateLoadCaseIntent({ model: basis, draft: defaultLoadCaseDraft("load:C1-new") }));
    expect(batch.operations.map((operation) => [operation.change.change_kind, operation.change.field_path, operation.change.before, operation.change.after]))
      .toEqual([["create_load_case", "load_cases", "not_present", expect.any(String)], ["update_load", "pressure_regions", "not_present", "[]"]]);
    let key: string | null = null;
    await act(async () => { key = await result.current.operations.registerOperationBatch(batch); });
    const entry = result.current.operations.queuedBatches.find((queued) => queued.key === key)!;
    await act(async () => { await result.current.operations.handleRunOperationBatch(entry, true); });
    await waitFor(() => expect(result.current.model.model?.load_cases).toHaveLength(1));
    expect(result.current.model.model!.load_cases[0]).toMatchObject({ id: "load:C1-new", pressure_regions: [] });
    expect(result.current.operations.undoStack).toHaveLength(1);
    act(() => result.current.operations.handleUndoSessionModelEdit());
    await waitFor(() => expect(result.current.model.model?.load_cases).toEqual([]));
    expect(result.current.model.model).toEqual(basis);
    act(() => result.current.operations.handleRedoSessionModelEdit());
    await waitFor(() => expect(result.current.model.model?.load_cases[0]).toMatchObject({ id: "load:C1-new", pressure_regions: [] }));
  });
});

describe("the Materials grid on the exact-route blank", () => {
  function withMaterial(): PreviewModel {
    const model = buildBlankModelDocument(AT);
    model.materials = [{ id: "material:C1", label: "Invented", constitutive_basis: "homogeneous_isotropic_E_nu_v1",
      elastic_modulus: { value: 200, unit: "GPa" }, poisson_ratio: { value: 0.3, unit: "1" }, provenance: "invented" }];
    return model;
  }
  const row = (model: PreviewModel) => ({ id: "material:C1", label: "Invented", type: "material" as const, searchText: "", raw: model.materials![0] });

  it("shows ν and the derived G (in E's unit), and edits ν through the constitutive properties the engine admits", async () => {
    const model = withMaterial();
    const poisson = exactMaterialGridColumns.poisson();
    const derived = exactMaterialGridColumns.derivedShear();
    expect(poisson.value(row(model))).toBe("0.3");
    expect([derived.value(row(model)), derived.unit(row(model)), derived.readonly]).toEqual(["76.9230769231 GPa", "GPa", true]);
    const intent = buildGridOperationIntent({ column: poisson, model, row: row(model), sequence: 1, value: "0.25", interaction: "cell" });
    expect(intent.change).toMatchObject({ change_kind: "set_field", field_path: "constitutive_properties", unit: "none", dimension: "dimensionless" });
    const outcome = await applyModelOperation(model, intent, await computeModelHash(model));
    expect(outcome.diagnostics.filter((item) => item.severity === "blocking")).toEqual([]);
    const applied = (outcome.applied_model as PreviewModel).materials![0];
    expect(applied.poisson_ratio).toEqual({ value: 0.25, unit: "1" });
    expect(applied.shear_modulus).toBeUndefined();
    expect(applied.elastic_modulus).toEqual({ value: 200, unit: "GPa" });
  });

  it("refuses ν outside the engine's range by its own check", async () => {
    const model = withMaterial();
    const intent = buildGridOperationIntent({ column: exactMaterialGridColumns.poisson(), model, row: row(model), sequence: 1, value: "0.5", interaction: "cell" });
    const outcome = await applyModelOperation(model, intent, await computeModelHash(model));
    expect(outcome.diagnostics.some((item) => item.severity === "blocking")).toBe(true);
  });
});
