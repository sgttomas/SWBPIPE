// The pressure-free (PF) blank as New Blank Project built it before cleanup C1, unchanged, for the tests that
// still use it as a convenient model until C2 converts them. The product builds only the exact-route blank
// (projectService `buildBlankModelDocument`); nothing outside tests imports this file.
import { MODEL_SCHEMA_VERSION } from "../services/modelSchemaVersion";
import { PROJECT_UNIT_KEYS, SI_PROJECT_UNITS, type ProjectUnitMap } from "../services/projectService";
import type { PreviewModel } from "../types";

/** The blank's one diagnostic. It names the one engineering setting a blank states, its shear model. */
export const PRESSURE_FREE_BLANK_MESSAGE =
  "Blank local model document is intentionally incomplete; no fixture entities, hidden loads or engineering values were inserted. Its one stated setting is shear deformation in straight members, included (Timoshenko), which the person can change.";
/** The shear model a new pressure-free document states (owner D-6). */
export const NEW_DOCUMENT_SHEAR_MODEL = "timoshenko_annulus_energy_v1";

export function buildBlankLocalModelDocument(
  createdAt: Date = new Date(),
  units: Readonly<ProjectUnitMap> = SI_PROJECT_UNITS
): PreviewModel {
  const stamp = createdAt.toISOString().replace(/\.\d{3}Z$/, "Z");
  const token = stamp.replace(/[^0-9TZ]/g, "").toLowerCase();
  const projectId = `project:blank-local-${token}`;
  return {
    schema_version: MODEL_SCHEMA_VERSION,
    document_kind: "openpipestress.product_preview.model",
    data_boundary: {
      public_examples_policy: "blank_user_created_local_document_no_bundled_engineering_values",
      protected_source_policy: "no_protected_standards_content_inserted",
      private_data_policy: "local_user_document_not_committed_to_repository",
      professional_boundary: "human_review_required_no_software_approval_claim"
    },
    project: {
      id: projectId,
      name: "Blank Local Model",
      description:
        "User-created local blank model document. Add explicit nodes, pipe runs, supports, materials, loads, and combinations through structured editors before solving.",
      units: Object.fromEntries(PROJECT_UNIT_KEYS.map((key) => {
        const symbol = units[key];
        if (typeof symbol !== "string" || !symbol) throw new Error(`PROJECT-UNITS-INCOMPLETE: a new project needs project.units.${key}`);
        return [key, symbol];
      }))
    },
    analysis_status: {
      mechanics: "MODEL_INCOMPLETE",
      rule_check: "RULE_INPUTS_INCOMPLETE",
      professional_acceptance: "NOT_PROVIDED"
    },
    // A new document states shear deformation in straight members as included (owner D-6):
    // Timoshenko, which Model settings changes. A document that states no choice reads as
    // Euler–Bernoulli; nothing writes this into an existing document.
    model_settings: { shear_model: NEW_DOCUMENT_SHEAR_MODEL },
    materials: [],
    sections: [],
    nodes: [],
    pipe_segments: [],
    supports: [],
    components: [],
    load_cases: [],
    combinations: [],
    diagnostics: [
      {
        id: "diagnostic:blank-project:authoring-target",
        code: "BLANK_PROJECT_AUTHORING_TARGET",
        severity: "blocking",
        source: "apps/desktop/src/services/projectService.ts",
        affected_refs: [projectId],
        message: PRESSURE_FREE_BLANK_MESSAGE
      }
    ]
  };
}

