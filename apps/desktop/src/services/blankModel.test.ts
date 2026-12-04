import { act, renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import {
  BLANK_CREATED_MESSAGE, BLANK_PRESSURE_CONTRACT, BLANK_PROJECT_MESSAGE, buildBlankModelDocument, createLocalProject,
  openLocalProject, MODEL_SCHEMA_VERSION
} from "./projectService";
import { canonicalSha256Hex, computeModelHash } from "./hashService";
import { validateModelOperation } from "./operationService";
import { makeRichIntent } from "../features/rich-authoring/formSupport";
import { useWorkspaceSession } from "../features/workspace/workspaceSession";
import type { PreviewModel } from "../types";

const AT = new Date("2026-06-12T00:00:00Z");
// sha256 (RFC 8785) of the former pressure-free blank at AT (`buildBlankLocalModelDocument`, now
// test-support/pressureFreeBlank.ts), as pinned before cleanup C1: it stated its shear model in
// `model_settings.shear_model` and carried the message below. The one blank, given that record and that
// message in place of its pressure contract and its message, hashes to it, so nothing else changed.
const FORMER_BLANK_SHA256 = "2ef27b28582fa6d15148b832fa6268ad0ee7347e2f1cab34f7be75c1c2942e22";
const FORMER_BLANK_MESSAGE = "Blank local model document is intentionally incomplete; no fixture entities, hidden loads or engineering values were inserted. Its one stated setting is shear deformation in straight members, included (Timoshenko), which the person can change.";

// Cleanup C1: New Blank Project makes one blank, an ordinary exact-route (EX) document.
describe("the one blank model (cleanup C1)", () => {
  it("is the current version with the exact contract (Timoshenko), no model settings and no reference configurations; nothing else changed", async () => {
    const blank = buildBlankModelDocument(AT);
    expect(blank.schema_version).toBe(MODEL_SCHEMA_VERSION);
    expect(blank.pressure_contract).toEqual({ version: "3.0.0", mode: "exact_pressure_v3", shear_model: "timoshenko_annulus_energy_v1" });
    expect(BLANK_PRESSURE_CONTRACT).toEqual(blank.pressure_contract);
    for (const key of ["model_settings", "reference_configurations", "rule_packs", "library_refs"]) expect(Object.hasOwn(blank, key), key).toBe(false);
    for (const key of ["materials", "sections", "nodes", "pipe_segments", "supports", "components", "load_cases", "combinations"] as const)
      expect(blank[key]).toEqual([]);
    expect(blank.project.name).toBe("Blank Local Model");
    expect(blank.diagnostics.map(d => d.message)).toEqual([BLANK_PROJECT_MESSAGE]);
    const { pressure_contract: contract, ...rest } = blank;
    const former = {
      ...rest,
      model_settings: { shear_model: contract!.shear_model },
      diagnostics: rest.diagnostics.map(d => ({ ...d, message: FORMER_BLANK_MESSAGE }))
    };
    expect(await canonicalSha256Hex(former)).toBe(FORMER_BLANK_SHA256);
  });

  it("says what it is in one set of words", () => {
    expect(BLANK_PROJECT_MESSAGE).toBe("Blank local model document is intentionally incomplete; no fixture entities, hidden loads or engineering values were inserted. Its one stated setting is shear deformation in straight members, included (Timoshenko), which the person can change in Loads › Analysis settings.");
    expect(BLANK_CREATED_MESSAGE).toBe("Created blank local model document without fixture entities, engineering values or external file copies.");
    // The native smoke and the agent journey wait for this prefix.
    expect(BLANK_CREATED_MESSAGE.startsWith("Created blank local model document")).toBe(true);
  });

  it("persists and reopens as a current browser document, byte-for-byte", async () => {
    const model = buildBlankModelDocument(AT);
    const created = await createLocalProject(model);
    expect(JSON.stringify(created.model)).toBe(JSON.stringify(model));
    const opened = await openLocalProject();
    expect(JSON.stringify(opened?.model)).toBe(JSON.stringify(model));
    expect(opened?.model_document_version?.status).toBe("current");
  });

  it("admits a first reference configuration list, so the person can make it a load/reference-state document", async () => {
    const fresh: PreviewModel = buildBlankModelDocument(AT);
    const intent = makeRichIntent({ object_type: "Model", ref: fresh.project.id }, "set_field", "reference_configurations", "not_present", [], "Reference configurations");
    const outcome = await validateModelOperation(fresh, intent, await computeModelHash(fresh));
    expect(outcome.diagnostics.filter(d => d.severity === "blocking")).toEqual([]);
  });

  it("is what the session's New Blank creates, with its one message", async () => {
    const hook = renderHook(() => useWorkspaceSession());
    await waitFor(() => expect(hook.result.current.model.model).not.toBeNull());
    await act(async () => { await hook.result.current.project.handleCreateBlankProject(); });
    await waitFor(() => expect(hook.result.current.model.model?.project.name).toBe("Blank Local Model"));
    const created = hook.result.current.model.model!;
    expect(created.schema_version).toBe(MODEL_SCHEMA_VERSION);
    expect(created.pressure_contract).toEqual(BLANK_PRESSURE_CONTRACT);
    expect(Object.hasOwn(created, "model_settings")).toBe(false);
    expect(Object.hasOwn(created, "reference_configurations")).toBe(false);
    expect(hook.result.current.project.projectMessage).toBe(BLANK_CREATED_MESSAGE);
    expect(hook.result.current.project.projectOperation).toBe("create_blank");
    hook.unmount();
  });
});
