import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { PreviewModel } from "../../types";
import { normalSourceDofs, SupportConfigurationForm } from "./SupportConfigurationForm";
import sourceKinds from "../../../../../fixtures/model_document/friction_normal_source_kinds.json";

vi.mock("../../services/hashService", () => ({ canonicalJsonString: vi.fn(async (value: unknown) => JSON.stringify(value)) }));
afterEach(cleanup);

const support = (id: string, restraints: string[], nonlinear?: Record<string, unknown>) =>
  ({ id, label: id, node: "node:a", restraints, provenance: "invented", ...(nonlinear ? { nonlinear } : {}) });

/** Invented model: a friction support whose normal is derived from `source`. */
function model(source: ReturnType<typeof support>, dof: string): PreviewModel {
  return {
    schema_version: "test", document_kind: "test", data_boundary: {},
    project: { id: "project:test", name: "Invented", description: "Synthetic test data", units: {} },
    analysis_status: { mechanics: "not_run", rule_check: "not_run", professional_acceptance: "not_run" },
    nodes: [{ id: "node:a", label: "A", provenance: "invented", position: { x: 0, y: 0, z: 0 } }],
    supports: [source, support("support:f", [], {
      behavior: "friction", dof: "UX", initial_state: "sticking", friction_coefficient: { value: 0.3, unit: "1" },
      normal_reaction_source: { support_ref: source.id, dof }
    })],
    materials: [], pipe_segments: [], components: [], diagnostics: [], load_cases: []
  } as unknown as PreviewModel;
}

describe("friction normal source (DEL-04-04 REQ-012)", () => {
  it("admits a linear support's restrained translational DOFs, or a one-way or lift-off support's own translational DOF", () => {
    expect(normalSourceDofs(support("s", ["UY", "RX", "UZ"]))).toEqual(["UY", "UZ"]);
    expect(normalSourceDofs(support("s", [], { behavior: "one_way", dof: "UZ" }))).toEqual(["UZ"]);
    expect(normalSourceDofs(support("s", [], { behavior: "lift_off", dof: "UY" }))).toEqual(["UY"]);
    expect(normalSourceDofs(support("s", [], { behavior: "one_way", dof: "RZ" }))).toEqual([]);
    expect(normalSourceDofs(support("s", [], { behavior: "gap", dof: "UZ" }))).toEqual([]);
    expect(normalSourceDofs(support("s", [], { behavior: "friction", dof: "UZ" }))).toEqual([]);
  });

  /** The one table of kinds that the engine's own tests read too
   *  (core/product_physics/tests/support_law_gate.rs a_friction_normal_is_drawn_only_from_a_rigid_or_bearing_source,
   *  the applier's rich_authoring.rs a_friction_normal_source_rigidly_restrains_or_bears_as_the_solve_rules):
   *  the form offers an entry's DOF exactly when the engine admits it. */
  it("offers exactly the sources the engine admits, kind for kind", () => {
    const kinds = sourceKinds.kinds;
    expect(kinds.some(entry => entry.admitted)).toBe(true);
    expect(kinds.some(entry => !entry.admitted)).toBe(true);
    for (const entry of kinds)
      expect([entry.kind, normalSourceDofs({ ...entry.record }).includes(entry.source_dof)]).toEqual([entry.kind, entry.admitted]);
  });

  it("says what is admitted and queues a one-way source on its own DOF", async () => {
    const queue = vi.fn();
    render(<SupportConfigurationForm model={model(support("support:w", [], { behavior: "one_way", dof: "UZ", initial_state: "active", active_when: "positive_reaction" }), "UZ")}
      selection={{ type: "support", id: "support:f" }} onQueueIntent={queue} />);
    expect(screen.getByText(/Choose a degree of freedom that a support rigidly restrains \(an anchor, guide, line stop or vertical support\), or a one-way or lift-off support’s\./)).toBeInTheDocument();
    fireEvent.click(screen.getByText("Queue support configuration"));
    await waitFor(() => expect(queue).toHaveBeenCalledOnce());
    expect(JSON.parse(queue.mock.calls[0][0].change.after).nonlinear.normal_reaction_source).toEqual({ support_ref: "support:w", dof: "UZ" });
  });

  it("refuses a gap support as the source", async () => {
    const queue = vi.fn();
    render(<SupportConfigurationForm model={model(support("support:g", [], { behavior: "gap", dof: "UZ", initial_state: "inactive" }), "UZ")}
      selection={{ type: "support", id: "support:f" }} onQueueIntent={queue} />);
    fireEvent.click(screen.getByText("Queue support configuration"));
    expect(await screen.findByText("Select a support that rigidly restrains the degree of freedom (an anchor, guide, line stop or vertical support), or a one-way or lift-off support, as the normal’s source.")).toBeInTheDocument();
    expect(queue).not.toHaveBeenCalled();
  });
});
