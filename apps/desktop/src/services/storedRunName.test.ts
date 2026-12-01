/** DEL-02-05 REQ-028: the stored run's name in what the webview sends and reads. Every project write the
 * window can send carries the name of the stored run its session held (`held_run` on the plain save,
 * `heldRun` on the create and the native saves) only when it is given one, so every other request is
 * unchanged; the native save's reply names the run the store holds after it (`stored_run_name`, the
 * actual command's reply in `native_persistence_replies.json`), and a name of another form is refused. */
import { afterEach, describe, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));
import {
  decodeNativeProjectSave,
  NATIVE_PROJECT_SAVE_MALFORMED,
  NATIVE_SAVE_PROJECT_COMMAND,
  NATIVE_SAVE_RESTORED_PROJECT_COMMAND,
  saveNativeLocalProject,
  saveRestoredLocalProject,
  type NativePersistenceRequest
} from "./nativePersistence";
import { createLocalProject, saveLocalProject, saveLocalProjectKeepingStoredProposal } from "./projectService";
import type { PreviewModel, StoredRunName } from "../types";
import type { RestoredRun } from "./nativeReopen";

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any
const replies = JSON.parse(readFileSync(resolve(__dirname, "../test-support/native-replay/native_persistence_replies.json"), "utf8")) as { scenarios: Json[] };
const saveReplies = replies.scenarios.filter((scenario) => scenario.command === NATIVE_SAVE_PROJECT_COMMAND).map((scenario) => scenario.reply.value);

const NAME: StoredRunName = { result_sha256: "a".repeat(64), record_sha256: "b".repeat(64) };
const MODEL = { project: { id: "project:invented", name: "Invented" } } as unknown as PreviewModel;
const REQUEST: NativePersistenceRequest = {
  jobId: "job-1",
  inputManifest: { manifest_ref: { object_type: "InputManifest", ref: "input-manifest:x" }, manifest_sha256: "1".repeat(64), canonical_bytes: "{}" },
  ruleCheckAggregate: null,
  rulePackExclusions: [],
  expectedRecord: { run_id: "run:x", record_sha256: "2".repeat(64), received_sha256: "3".repeat(64) },
  intakeText: '{"project":{"id":"project:invented","name":"Invented"}}'
};
const FIELDS = { mode: "save" as const, model: MODEL, editorIntents: [], proposal: null, selectedReviewTarget: null, modelHash: null, confirmedRevision: null, expectedBase: "sha256:base" };

afterEach(() => {
  invokeMock.mockReset();
  delete (window as Json).__TAURI_INTERNALS__;
});

describe("the native save's reply names the stored run", () => {
  it("reads the name of a saved run, none after a model-only save, and refuses a name of another form", () => {
    const [saved, unsaved] = saveReplies.map(decodeNativeProjectSave);
    expect(saved.result.outcome).toBe("saved");
    expect(saved.stored_run_name).toEqual({ result_sha256: expect.stringMatching(/^[0-9a-f]{64}$/), record_sha256: expect.stringMatching(/^[0-9a-f]{64}$/) });
    expect(unsaved.result.outcome).toBe("not_saved");
    expect(unsaved.stored_run_name).toBeUndefined();
    for (const bad of [null, "x", { result_sha256: "A".repeat(64), record_sha256: "b".repeat(64) }, { result_sha256: "a".repeat(64) }, { ...NAME, other: 1 }]) {
      expect(() => decodeNativeProjectSave({ ...saveReplies[0], stored_run_name: bad }), JSON.stringify(bad)).toThrow(NATIVE_PROJECT_SAVE_MALFORMED);
    }
  });
});

describe("every project write carries the held run's name only when it is given one", () => {
  it("the native save and the restored re-save send heldRun", async () => {
    (window as Json).__TAURI_INTERNALS__ = {};
    invokeMock.mockResolvedValue(saveReplies[0]);
    await saveNativeLocalProject(REQUEST, FIELDS);
    await saveNativeLocalProject(REQUEST, { ...FIELDS, heldRun: NAME });
    const [[, plain], [, named]] = invokeMock.mock.calls;
    expect("heldRun" in plain).toBe(false);
    expect(named.heldRun).toEqual(NAME);
    invokeMock.mockReset();
    invokeMock.mockRejectedValue(new Error("invented: not read"));
    const restored = { handle: "restored-1", source: { kind: "saved_project_run", project_id: "project:invented", recording_id: null, result_sha256: NAME.result_sha256, record_sha256: NAME.record_sha256 } } as unknown as RestoredRun;
    const basis = { payload_sha256: null, evidence: null };
    await expect(saveRestoredLocalProject(restored, basis, FIELDS)).rejects.toThrow();
    await expect(saveRestoredLocalProject(restored, basis, { ...FIELDS, heldRun: NAME })).rejects.toThrow();
    const [[command, unnamed], [, withName]] = invokeMock.mock.calls;
    expect(command).toBe(NATIVE_SAVE_RESTORED_PROJECT_COMMAND);
    expect("heldRun" in unnamed).toBe(false);
    expect(withName.heldRun).toEqual(NAME);
  });

  it("the plain save sends held_run, the create heldRun, the kept save held_run", async () => {
    (window as Json).__TAURI_INTERNALS__ = {};
    invokeMock.mockRejectedValue(new Error("invented: not read"));
    await expect(saveLocalProject(MODEL, [], null, null, null, null, null, null, null, "sha256:base")).rejects.toThrow();
    await expect(saveLocalProject(MODEL, [], null, null, null, null, null, null, null, "sha256:base", NAME)).rejects.toThrow();
    await expect(createLocalProject(MODEL, [], null, null, null, null, null, null, "revision")).rejects.toThrow();
    await expect(createLocalProject(MODEL, [], null, null, null, null, null, null, "revision", NAME)).rejects.toThrow();
    await expect(saveLocalProjectKeepingStoredProposal(MODEL, [], null, null, null, null, null, "sha256:base", null, NAME)).rejects.toThrow();
    const [[save, plainSave], [, namedSave], [create, plainCreate], [, namedCreate], [, keptSave]] = invokeMock.mock.calls;
    expect([save, create]).toEqual(["save_local_project", "create_local_project"]);
    expect("held_run" in plainSave.request).toBe(false);
    expect(namedSave.request.held_run).toEqual(NAME);
    expect("heldRun" in plainCreate).toBe(false);
    expect(namedCreate.heldRun).toEqual(NAME);
    expect(keptSave.request).toMatchObject({ keep_stored_proposal: true, held_run: NAME });
  });
});
