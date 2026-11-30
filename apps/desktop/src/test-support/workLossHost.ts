// A native host for the work-loss guard's tests (DEL-07-11 VER-006): the commands a replacing
// command, a save and a close reach, with replies a test can hold back. A save's reply is the one
// a correct store gives: the request's own model and editor intents with hashes computed over them,
// so the session verifies it as it verifies a real store's.
import { configure } from "@testing-library/react";
import type { Mock } from "vitest";
import { computeModelHash, computeProjectEnvelopeHash } from "../services/hashService";
import type { LocalProjectEnvelope, PreviewModel } from "../types";

// The guard family's asynchronous wait (every file that loads this host, and through guardHarness every guard file):
// what these tests wait for follows a host round trip and a render (a native close request's acknowledgement above
// all), well under 1 s here and over it on a loaded hosted runner (PR 644, run 46378314537). 5 s, as the family's long
// single waits; a wait only ends sooner when its condition holds, and a test that asserts something has not happened
// reads it synchronously, so no test's meaning changes. Testing Library's configuration is per test file (vitest
// isolates each file's modules), so this reaches only the files that load this host.
configure({ asyncUtilTimeout: 5_000 });

export type Deferred<T = unknown> = { promise: Promise<T>; resolve: (value: T) => void; reject: (error: unknown) => void };
export function deferred<T = unknown>(): Deferred<T> {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}

/** A store's verified reply to a save of `model` with `editorIntents`. */
export async function verifiedSaveReply(model: PreviewModel, editorIntents: unknown[], message: string): Promise<LocalProjectEnvelope> {
  const modelHash = await computeModelHash(model);
  const envelopeHash = await computeProjectEnvelopeHash({
    model, editor_intents: editorIntents as never, proposal: null, selected_review_target: null,
    mechanics_result: null, analysis_run: null, model_hash: modelHash
  });
  return {
    summary: { project_id: model.project.id, project_name: model.project.name, message },
    model, editor_intents: editorIntents, proposal: null, selected_review_target: null,
    mechanics_result: null, analysis_run: null, model_hash: modelHash, project_envelope_hash: envelopeHash, model_document_version: null
  } as unknown as LocalProjectEnvelope;
}

export function storedEnvelope(model: PreviewModel, message = "Opened local SQLite project snapshot."): LocalProjectEnvelope {
  return {
    summary: { project_id: model.project.id, project_name: model.project.name, message },
    model, editor_intents: [], proposal: null, selected_review_target: null, mechanics_result: null,
    analysis_run: null, model_hash: null, project_envelope_hash: null, model_document_version: null
  } as unknown as LocalProjectEnvelope;
}

export type WorkLossHost = {
  /** Every save request's editor intents, in order. */
  saves: unknown[][];
  /** Answers to close requests. */
  resolutions: Array<{ requestId: number; proceed: boolean }>;
  /** Held replies: set before the command, resolve to release it. */
  pendingSave: Deferred | null;
  pendingOpen: Deferred<LocalProjectEnvelope | null> | null;
  pendingDocument: Deferred<unknown> | null;
  pendingState: Deferred<unknown> | null;
  /** What Open Model Document reads when nothing is held (default: the panel is cancelled). */
  document: unknown;
  /** The other stored project the open commands find. */
  other: PreviewModel;
  /** The saved states Open State lists. */
  states: unknown[];
};

export function installWorkLossHost(invokeMock: Mock, other: PreviewModel): WorkLossHost {
  const host: WorkLossHost = { saves: [], resolutions: [], pendingSave: null, pendingOpen: null, pendingDocument: null, pendingState: null, document: { outcome: "cancelled" }, other, states: [] };
  const entry = (model: PreviewModel) => ({ project_id: model.project.id, project_name: model.project.name, created_at_unix: 1760000000, updated_at_unix: 1760086400, storage_mode: "local_sqlite", revision: "rev:other", saved_state_count: 0 });
  invokeMock.mockImplementation(async (command: string, args: Record<string, unknown> = {}) => {
    switch (command) {
      case "sync_native_shell_state": return null;
      case "list_model_states": return host.states;
      case "list_analysis_runs": case "check_model_library_refs": return [];
      case "find_local_project": return null;
      case "list_local_projects": return [entry(host.other)];
      case "get_autosave_settings": return { settings: { autosave_minutes: 0, backup_folder: null, backup_keep: null }, source: "default", status: null };
      case "list_project_autosaves": return { outcome: "listed", entries: [], not_listed: 0 };
      case "write_project_backup": return { outcome: "off" };
      case "acknowledge_close_request": return true;
      case "resolve_close_request": host.resolutions.push(args as { requestId: number; proceed: boolean }); return null;
      case "save_local_project": {
        const request = args.request as { model: PreviewModel; editor_intents: unknown[] };
        host.saves.push(request.editor_intents);
        const reply = await verifiedSaveReply(request.model, request.editor_intents, "Saved current project model snapshot without external file copies.");
        if (host.pendingSave) await host.pendingSave.promise;
        return reply;
      }
      case "create_local_project": {
        const request = args as { model: PreviewModel; editorIntents: unknown[] };
        host.saves.push(request.editorIntents);
        return verifiedSaveReply(request.model, request.editorIntents, "Created local SQLite project snapshot without external file copies.");
      }
      case "open_local_project": return host.pendingOpen ? host.pendingOpen.promise : storedEnvelope(host.other);
      case "open_model_document_file": return host.pendingDocument ? host.pendingDocument.promise : host.document;
      case "read_model_state": return host.pendingState ? host.pendingState.promise : Promise.reject(new Error("no state read held"));
      default: throw new Error(`Unexpected command ${command}`);
    }
  });
  return host;
}
