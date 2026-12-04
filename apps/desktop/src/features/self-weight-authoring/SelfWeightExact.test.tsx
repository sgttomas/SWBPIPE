// Cleanup C1 (PR 703 round one, Astra's finding 3): on an exact-route document the self-weight plan's new case states
// its empty pressure-region list in the same batch (one Apply, one Undo), so the solve's precondition check does not
// refuse it (EXACT_PRESSURE_REGIONS_REQUIRED). The cantilever is the native smoke's W-4 model, invented test input.
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { SelfWeightPlanPanel } from "./SelfWeightPlanPanel";
import { applyOperationBatch, type OperationBatch } from "../../services/operationBatchService";
import { computeModelHash } from "../../services/hashService";
import { buildBlankModelDocument } from "../../services/projectService";
import { runModelChecks } from "../diagnostics/modelChecks";
import { chooseVirtualMultiTarget } from "../../test-support/workspaceTestControls";
import type { PreviewModel } from "../../types";

afterEach(() => { cleanup(); vi.restoreAllMocks(); });
const P = "invented_synthetic_test_input";
const CASE = "load:C1-weight";

function exactCantilever(): PreviewModel {
  const model = buildBlankModelDocument(new Date("2026-12-04T00:00:00Z"));
  model.nodes = [
    { id: "node:W4-A", label: "Anchor", position: { x: 0, y: 0, z: 0 }, provenance: P },
    { id: "node:W4-B", label: "Free end", position: { x: 3, y: 0, z: 0 }, provenance: P }
  ];
  model.materials = [{ id: "material:w4-steel", label: "Invented steel", constitutive_basis: "homogeneous_isotropic_E_nu_v1",
    elastic_modulus: { value: 200e9, unit: "Pa" }, poisson_ratio: { value: 0.2987012987012987, unit: "1" }, provenance: P }];
  model.pipe_segments = [{ id: "pipe:W4-1", label: "Cantilever", from: "node:W4-A", to: "node:W4-B", material: "material:w4-steel",
    section: { outside_diameter: { value: 0.168, unit: "m" }, wall_thickness: { value: 0.007, unit: "m" },
      mill_tolerance: { value: 0, unit: "m" }, corrosion_allowance: { value: 0, unit: "m" }, material_density: { value: 7800, unit: "kg/m^3" } },
    y_reference: { x: 0, y: 0, z: 1 }, provenance: P }];
  model.supports = [{ id: "support:W4-A", label: "Anchor support", node: "node:W4-A", restraints: ["UX", "UY", "UZ", "RX", "RY", "RZ"], provenance: P }];
  return model;
}
const enter = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });

describe("the self-weight case on an exact-route document", () => {
  it("is queued with its empty region list in the same batch, and the applied case passes the solve's region check", async () => {
    const model = exactCantilever();
    const queue = vi.fn<(batch: OperationBatch) => void>();
    render(<SelfWeightPlanPanel model={model} selection={{ type: "project", id: model.project.id }} onQueueBatch={queue} />);
    enter("Self-weight case ID", CASE); enter("Self-weight case label", "Invented self-weight");
    enter("Gravity value", "-9.81"); enter("Gravity unit", "m/s^2"); enter("Gravity direction", "global_y");
    enter("Self-weight provenance", P); chooseVirtualMultiTarget("self-weight-pipes", "pipe:W4-1");
    fireEvent.click(screen.getByRole("button", { name: "Generate self-weight plan" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Queue complete self-weight plan" })).toBeEnabled());
    const counted = screen.getByText(/proposed changes for/).textContent;
    const listed = JSON.parse(screen.getByText(/"change_kind"/).textContent!) as Array<{ change_kind: string; target_ref: string; field_path: string }>;
    fireEvent.click(screen.getByRole("button", { name: "Queue complete self-weight plan" }));
    await waitFor(() => expect(queue).toHaveBeenCalledOnce());
    const batch = queue.mock.calls[0][0];
    const kinds = batch.operations.map((operation) => [operation.change.change_kind, operation.target.ref, operation.change.field_path]);
    expect(kinds.slice(0, 2)).toEqual([["create_load_case", CASE, "load_cases"], ["update_load", CASE, "pressure_regions"]]);
    expect(batch.operations[1].change).toMatchObject({ before: "not_present", after: "[]" });

    // PR 703 round two (Astra's should-fix): the preview listed and counted what is queued, the region list included.
    expect(counted).toBe(`${batch.operations.length} proposed changes for 1 selected pipes.`);
    expect(listed.map((change) => [change.change_kind, change.target_ref, change.field_path]))
      .toEqual(batch.operations.map((operation) => [operation.change.change_kind, operation.target.ref, operation.change.field_path]));

    const applied = await applyOperationBatch(model, batch, await computeModelHash(model));
    expect(applied.validation.application_status, JSON.stringify(applied.diagnostics)).toBe("applied_to_session_model");
    const weighted = applied.applied_model as PreviewModel;
    expect(weighted.load_cases.find((loadCase) => loadCase.id === CASE)!.pressure_regions).toEqual([]);
    const checks = await runModelChecks(weighted);
    expect(checks.findings.map((finding) => finding.diagnostic.code)).not.toContain("EXACT_PRESSURE_REGIONS_REQUIRED");
  });
});
