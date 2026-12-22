// Use the native validator against the document returned for this exact
// revision. Never save, normalize or update the document in the window.
import {encode} from "../entry/encoding.js";
import type {EntryProps} from "../entry/types.js";
import type {OperationOutcomeDiagnostic} from "../condition-sets/engineCheckedQueue.js";

type Finding = OperationOutcomeDiagnostic & {path?: string};

export async function modelDocumentDiagnostics({read, revision}: EntryProps) {
  const view = await read("read_model", {}) as {revision: number; document?: unknown};
  if (view.revision !== revision || !view.document) throw Error("The model changed before validation.");
  const result = await read("check_document", {scope:"model", text:encode(view.document)}) as {
    scope: string; report: {blocking: boolean; diagnostics: Finding[]};
  };
  if (result?.scope !== "model" || !Array.isArray(result.report?.diagnostics)) {
    throw Error("The model-data slots were not checked.");
  }
  return result.report.diagnostics.map((finding, index) => ({
    ...finding,
    id: `model-document:${finding.code}:${finding.path || "document"}:${index}`,
    message: finding.path ? `${finding.message} (at ${finding.path})` : finding.message
  }));
}
