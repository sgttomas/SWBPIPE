/** DEL-12-02 AC-011 and REQ-017: the TypeScript control's own answers, written as vectors that the
 * native route rule (`core/security/export_control`) is held equal to by its tests. Nothing here
 * changes or decides anything: every answer is computed by this module's real exports
 * (`classifyExportItem`, `controlRouteExport`, `controlUserReleasedReportPackageRequest`,
 * `enforceLocalFirstRoute`) on committed invented inputs.
 *
 * One file is written, compared byte for byte with the committed file (stale fails;
 * `OPENPIPESTRESS_WRITE_EXPORT_CONTROL_VECTORS=1` writes it instead):
 * `fixtures/redaction_export_controls/native_parity_vectors.json`: the route catalogue; route
 *   admission for every route, context and intent; every corpus item through the item
 *   classifier in every context with and without intent, through the generic route and through
 *   the user-release projector; every expanded statement case and raw case through the route in
 *   every setting, route 010 included; a held document's one-leaf decision; special payloads
 *   (the redaction marker as a value, an admitted null, a removed intent member, keys whose
 *   UTF-16 and byte orders differ, a format route's structural projection); and whole-request
 *   parity on every committed report witness: the inventory enumerates every file under its
 *   search roots (`SEARCH_ROOTS`) and takes each render input, package request (with its model)
 *   and report document by its shape at any depth, and fails on a file it neither takes nor
 *   names in `EXCLUDED` with a reason. Each is written as its summary, its blocked and withheld
 *   outcome, its admission evidence, the count of each action and reason, the SHA-256 of its
 *   whole decision list, and its payload.
 *
 * A decision list is digested as its decisions, each the JSON text of `[path, field_class,
 * privacy_classification, redistribution_status, review_status, export_context, action,
 * reason_code, source_metadata_present]`, sorted by JavaScript's string order and joined by
 * newlines. All data is invented. */
import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import {
  CONTROL_EXPORT_CONTEXTS,
  GOVERNED_LOCAL_FIRST_ROUTE_IDS,
  LOCAL_PRIVATE_ONLY_ROUTE_IDS,
  classifyExportItem,
  controlRouteExport,
  controlUserReleasedReportPackageRequest,
  enforceLocalFirstRoute,
  type ControlExportContext,
  type ControlledRouteExport,
  type RedactionDecision,
  type RedactionExportContext
} from "./redactionExportControls";

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../../../..");
const read = (relative: string): Json => JSON.parse(readFileSync(path.join(root, relative), "utf8"));
const PARITY = "fixtures/redaction_export_controls/native_parity_vectors.json";
const WRITE = process.env.OPENPIPESTRESS_WRITE_EXPORT_CONTROL_VECTORS === "1";
const TIMEOUT_MS = 600_000;

/** The five contexts of the generic route, local_private with and without the wrapper's intent. */
const SETTINGS: [RedactionExportContext, boolean][] = [
  ["public_report", false],
  ["public_example", false],
  ["shared_model", false],
  ["downstream_tool", false],
  ["local_private", false],
  ["local_private", true]
];

const REPORTS = "fixtures/reports";
const WITNESS_INPUTS = "validation/witness/inputs";
/** Where the inventory looks: every file under each of these folders, at any depth. The report
 * fixtures, and the headless runner's witness inputs (the DEL-10-05 export-results witness holds
 * a package request and its render input). */
const SEARCH_ROOTS = [REPORTS, WITNESS_INPUTS];
/** The model a committed request that carries no sibling `model` was derived with, named by
 * whatever wrote it, keyed by the request's file and JSON pointer:
 * - the runner refusal request is the first user-release derivation vector's request
 *   (`core/reporting/report_package/tests/user_release_package.rs`,
 *   `the_committed_runner_refusal_request_is_the_derivation`);
 * - the export-results witness's request was built from the model its generator names
 *   (`core/runner/headless/tests/del1005_package_witness.rs`, `MODEL`). */
const NAMED_REQUEST_MODELS: Record<string, () => string> = {
  [`${REPORTS}/invented/user_release_runner_refusal_request.json []`]: () =>
    read(`${REPORTS}/invented/user_release_derivation_vectors.json`).vectors[0].model_fixture,
  [`${WITNESS_INPUTS}/del1005_export_results_success_input.json ["export_results"]`]: () => "fixtures/model_operations/precision_connected_ui_model.json"
};
/** Every committed file under the search roots that the inventory does not take as a route
 * payload, with the reason. The writer fails on a file it neither takes nor names here, and on a
 * name here that it takes or that does not exist. */
const EXCLUDED: Record<string, string> = {
  [`${REPORTS}/exact_report_statements.json`]: "the exact route's statement texts, which the renderer reads; not a route payload",
  [`${REPORTS}/exact_route_limitations.json`]: "the exact route's limitation texts, which the renderer reads; not a route payload",
  [`${REPORTS}/numerical_vocabulary.json`]: "the numerical vocabulary's tags, which the renderer reads; not a route payload",
  [`${REPORTS}/standing_statements.json`]: "the standing statement texts, which the renderer reads; not a route payload",
  [`${REPORTS}/invented/component_provenance_cross_layer_projection.json`]: "expected outputs of the component-provenance projection; not a route payload",
  [`${REPORTS}/invented/del1005_analysis_record.json`]: "an analysis-record fixture with its hashing rule; records are carried inside the listed requests",
  [`${REPORTS}/invented/del1005_input_manifest.json`]: "an input-manifest fixture; manifests are carried inside the listed requests",
  [`${REPORTS}/invented/exact_report_package_requests/pressure_2_straight_substitute.overlay.json`]: "an overlay of edits to a listed request (its base); the edited request is not committed",
  [`${REPORTS}/invented/exact_report_sections_parity.json`]: "parity vectors of the exact section builder; their outputs are members of the listed inputs",
  [`${REPORTS}/invented/exact_report_witness_inputs/pressure_2_connector-sparse_interactive.raw.json`]: "a solver result, the source a listed request derives from and carries",
  [`${REPORTS}/invented/exact_report_witness_inputs/pressure_2_connector.request.json`]: "a solve request (model and materials), not a report payload",
  [`${REPORTS}/invented/exact_report_witness_inputs/pressure_2_connector_combinations-sparse_interactive.raw.json`]: "a solver result, the source a listed request derives from and carries",
  [`${REPORTS}/invented/exact_report_witness_inputs/pressure_2_connector_combinations.request.json`]: "a solve request (model and materials), not a report payload",
  [`${REPORTS}/invented/exact_report_witness_inputs/pressure_2_realized_bend-sparse_interactive.raw.json`]: "a solver result, the source a listed request derives from and carries",
  [`${REPORTS}/invented/exact_report_witness_inputs/pressure_2_realized_bend.request.json`]: "a solve request (model and materials), not a report payload",
  [`${REPORTS}/invented/report_composition_families.json`]: "the composition's section families; not a route payload",
  [`${REPORTS}/invented/report_composition_vectors.json`]: "parity vectors of the composition; their outputs are members of the listed inputs",
  [`${REPORTS}/invented/report_diagnostics_parity.json`]: "parity vectors of the diagnostics builder; their outputs are members of the listed inputs",
  [`${REPORTS}/invented/report_model_input_vectors.json`]: "parity vectors of the model input tables; their outputs are members of the listed inputs",
  [`${REPORTS}/invented/report_quantity_display_parity.json`]: "parity vectors of the quantity display rule; not a route payload",
  [`${REPORTS}/invented/report_result_rows_parity.json`]: "parity vectors of the result-row builder; their outputs are members of the listed inputs",
  [`${REPORTS}/invented/report_sections_provenance_records.json`]: "provenance records of the report sections builder; their outputs are members of the listed inputs",
  [`${REPORTS}/invented/report_standing_witnesses/coupled_friction.request.json`]: "a solve request (model and materials), not a report payload",
  [`${REPORTS}/invented/report_standing_witnesses/pressure_3_coupled_friction_sensitive-sparse_interactive.raw.json`]: "a solver result, the source of a listed render input",
  [`${REPORTS}/invented/report_standing_witnesses/pressure_3_coupled_friction_sensitive.frame_statements.json`]: "the frame statements a listed render input's renderer reads; not a route payload",
  [`${REPORTS}/invented/report_standing_witnesses/pressure_3_coupled_friction_sensitive.package.json`]: "hashes and the release record of the package built from a listed render input; it holds no request",
  [`${REPORTS}/invented/report_standing_witnesses/pressure_3_gap_unresolved-sparse_interactive.raw.json`]: "a solver result, the source of a listed render input",
  [`${REPORTS}/invented/report_standing_witnesses/pressure_3_gap_unresolved.frame_statements.json`]: "the frame statements a listed render input's renderer reads; not a route payload",
  [`${REPORTS}/invented/report_standing_witnesses/pressure_3_gap_unresolved.package.json`]: "hashes and the release record of the package built from a listed render input; it holds no request",
  [`${REPORTS}/invented/state_comparison_handoff_desktop_parity.json`]: "parity vectors of the handoff sections builder; their outputs are members of the listed requests",
  [`${REPORTS}/invented/report_by_handle_vectors/desktop_refusals.json`]: "the desktop's refusal codes for changed sessions (records, manifests and sources); it holds no report route input",
  [`${REPORTS}/invented/report_by_handle_vectors/witness_run_records.json`]: "the run records the desktop builds for the standing witnesses; it holds no report route input",
  [`${REPORTS}/invented/user_release_record.json`]: "the user-release record, carried inside the listed route 010 requests",
  [`${WITNESS_INPUTS}/del1005_export_results_alias_overlay.json`]: "an overlay of edits to the listed export-results witness (its base); the edited input is not committed",
  [`${WITNESS_INPUTS}/del1005_export_results_missing_payload_input.json`]: "a runner request whose export-results payload is missing; it holds no report route input",
  [`${WITNESS_INPUTS}/del1005_payload_binding_benchmark_multi_case_input.json`]: "a runner request with benchmark cases; it holds no report route input",
  [`${WITNESS_INPUTS}/del1005_payload_binding_benchmark_payload_missing_input.json`]: "a runner request whose benchmark payload is missing; it holds no report route input",
  [`${WITNESS_INPUTS}/del1005_payload_binding_benchmark_single_case_input.json`]: "a runner request with a benchmark case; it holds no report route input",
  [`${WITNESS_INPUTS}/del1005_payload_binding_regression_full_suite_input.json`]: "a runner request with a regression suite; it holds no report route input",
  [`${WITNESS_INPUTS}/del1005_payload_binding_regression_payload_missing_input.json`]: "a runner request whose regression payload is missing; it holds no report route input",
  [`${WITNESS_INPUTS}/tp_runner_015_final_cli_benchmark_stub_input.json`]: "a runner request for the benchmark stub; it holds no report route input",
  [`${WITNESS_INPUTS}/tp_runner_015_final_cli_solve_input.json`]: "a runner solve request (model and materials); it holds no report route input",
  [`${WITNESS_INPUTS}/tp_runner_015_final_cli_validation_blocking_input.json`]: "a runner validation request; it holds no report route input",
  [`${WITNESS_INPUTS}/generate_del1005_export_results_inputs.py`]: "the script deriving the export-results failure inputs; not JSON",
  [`${WITNESS_INPUTS}/generate_del1005_payload_binding_inputs.py`]: "the script writing the payload-binding inputs; not JSON",
  [`${WITNESS_INPUTS}/generate_tp_runner_015_inputs.py`]: "the script writing the runner CLI inputs; not JSON"
};

const isObject = (value: unknown): value is Record<string, Json> => typeof value === "object" && value !== null && !Array.isArray(value);
const isReport = (value: unknown) => isObject(value) && isObject(value.calculation_report) && "report_title" in value;
const isPackageRequest = (value: unknown) => isObject(value) && isReport(value.report) && Array.isArray(value.result_documents);
/** A report document: an object with a calculation report and no title (a render input has one). */
const isReportDocument = (value: unknown) => isObject(value) && isObject(value.calculation_report) && !isReport(value);

type Pointer = (string | number)[];
type Taken = {
  renderInputs: [string, Pointer][];
  packageRequests: { file: string; pointer: Pointer; model: { file: string; pointer: Pointer } }[];
  reportJson: [string, Pointer][];
  /** Inputs found again elsewhere, each with the first place it was taken from. */
  duplicates: { kind: string; file: string; pointer: Pointer; same_as: { file: string; pointer: Pointer } }[];
  files: number;
};

function walkFiles(relative: string): string[] {
  return readdirSync(path.join(root, relative), { withFileTypes: true })
    .flatMap((entry) => (entry.isDirectory() ? walkFiles(`${relative}/${entry.name}`) : [`${relative}/${entry.name}`]))
    .sort();
}

/** Every report route input committed under the search roots, found by its shape at any depth of
 * any JSON file: a render input (an object with a report title and a calculation report), a
 * package request (an object whose `report` is a render input and which carries result documents;
 * its model is the one `NAMED_REQUEST_MODELS` names for it, else its sibling `model`), and a
 * report document (an object with a calculation report and no title). Each distinct input is
 * taken once, the first place it is found: a render input or a report document by the SHA-256 of
 * its canonical JSON, a package request by that of the request and of its model together. A file
 * that holds none must be named in `EXCLUDED` with a reason, and a file that is not JSON too. */
function inventory(): Taken {
  const taken: Taken = { renderInputs: [], packageRequests: [], reportJson: [], duplicates: [], files: 0 };
  const firstOf = new Map<string, { file: string; pointer: Pointer }>();
  const unaccounted: string[] = [];
  const once = (kind: string, value: unknown, file: string, pointer: Pointer, model?: unknown): boolean => {
    const key = `${kind}:${sha256(canonical(value))}${model === undefined ? "" : `:${sha256(canonical(model))}`}`;
    const first = firstOf.get(key);
    if (first !== undefined) {
      taken.duplicates.push({ kind, file, pointer, same_as: first });
      return false;
    }
    firstOf.set(key, { file, pointer });
    return true;
  };
  for (const file of SEARCH_ROOTS.flatMap(walkFiles)) {
    taken.files += 1;
    if (!file.endsWith(".json")) {
      if (EXCLUDED[file] === undefined) unaccounted.push(file);
      continue;
    }
    const data = read(file);
    let holds = false;
    const visit = (node: unknown, pointer: Pointer, parent: unknown): void => {
      if (isReport(node)) {
        holds = true;
        if (once("render", node, file, pointer)) taken.renderInputs.push([file, pointer]);
      }
      if (isPackageRequest(node)) {
        holds = true;
        let model: { file: string; pointer: Pointer };
        const named = NAMED_REQUEST_MODELS[`${file} ${JSON.stringify(pointer)}`];
        if (named !== undefined) {
          model = { file: named(), pointer: [] };
        } else {
          expect(pointer[pointer.length - 1] === "request" && isObject(parent) && isObject(parent.model), `${file} ${JSON.stringify(pointer)}: a request names its model or carries it beside it`).toBe(true);
          model = { file, pointer: [...pointer.slice(0, -1), "model"] };
        }
        if (once("package", node, file, pointer, at(read(model.file), model.pointer))) taken.packageRequests.push({ file, pointer, model });
      }
      if (isReportDocument(node)) {
        holds = true;
        if (once("report_json", node, file, pointer)) taken.reportJson.push([file, pointer]);
      }
      if (Array.isArray(node)) node.forEach((item, index) => visit(item, [...pointer, index], node));
      else if (isObject(node)) for (const [key, item] of Object.entries(node)) visit(item, [...pointer, key], node);
    };
    visit(data, [], null);
    if (holds) expect(EXCLUDED[file], `${file} holds a report route input and is excluded`).toBeUndefined();
    else if (EXCLUDED[file] === undefined) unaccounted.push(file);
  }
  expect(unaccounted, "files under the search roots that hold no report route input and are not excluded with a reason").toEqual([]);
  for (const name of Object.keys(NAMED_REQUEST_MODELS)) {
    expect(taken.packageRequests.some(({ file, pointer }) => `${file} ${JSON.stringify(pointer)}` === name), `${name} names a model for a request that is not taken`).toBe(true);
  }
  for (const file of Object.keys(EXCLUDED)) expect(existsSync(path.join(root, file)), `${file} is excluded but absent`).toBe(true);
  return taken;
}

/** Payloads whose controlled copy equals them though a decision redacts (the marker itself, at
 * the root and nested), an admitted null, an intent member's removal, and a format route's
 * structural projection, each on its route in every setting, lossless and not. */
const PCF_PAYLOAD = {
  document_kind: "openpipestress.technical_preview.conservative_pcf_export_package",
  deliverable_id: "DEL-17-07",
  scope_items: ["invented-scope-item"],
  export_profile: { profile_id: "invented-profile", unit_policy: "invented-policy", source_basis_refs: [{ object_type: "invented", ref: "invented-ref" }] },
  conversion_witnesses: [{ witness_id: "invented-witness", target_quantity: { target_field: "invented-field" }, conversion_factor_to_target: 1 }]
};
const SPECIAL_PAYLOADS: [string, unknown][] = [
  ["DREP-IPC-003", null],
  ["DREP-IPC-003", "[REDACTED]"],
  ["DREP-IPC-003", { note: "[REDACTED]" }],
  ["DREP-IPC-003", ["[REDACTED]", "invented"]],
  ["DREP-IPC-003", { record: { value: "[REDACTED]", privacy_classification: "redacted", redistribution_status: "private_only" } }],
  ["DREP-IPC-003", { record: { value: "[REDACTED]", privacy_classification: "private_project_data", redistribution_status: "private_only" } }],
  ["DREP-IPC-003", { record: { value: "[REDACTED]", field_class: "note", text: "[REDACTED]" } }],
  ["DREP-IPC-003", { record: { value: "[REDACTED]", field_class: "note", text: { value: "[REDACTED]", field_class: "note" } } }],
  ["DREP-IPC-003", { record: { value: "[REDACTED]", concrete_path_present: true, note: "[REDACTED]" } }],
  ["DREP-IPC-003", { holder: { local_private_intent: true, note: "[REDACTED]" } }],
  ["DREP-IPC-003", { "\uE000": { professional_claim: true }, "\u{10000}": { professional_claim: true } }],
  ["DOTH-FORMAT-003", PCF_PAYLOAD],
  // A member whose name is a flattened allowlisted path: the rule's path tests read the written
  // path, so the TypeScript decides it as it decides the nested member.
  ["DOTH-FORMAT-003", { ...PCF_PAYLOAD, "export_profile.profile_id": "invented-flattened" }]
];
/** Payloads given as JSON text, read by JSON.parse as the TypeScript control reads them: an
 * integer beyond 2^53 (read as the nearest double), a negative zero, exponent forms and a number
 * with more digits than a double holds. */
const SPECIAL_PAYLOAD_TEXTS: [string, string][] = [
  ["DREP-IPC-003", "9007199254740993"],
  ["DREP-IPC-003", '{"big":9007199254740993,"negative_zero":-0,"exponent":1E+3,"small":-1.5e-7,"long":0.12345678901234567890123}'],
  ["DREP-IPC-003", '{"record":{"value":9007199254740993,"privacy_classification":"public","redistribution_status":"public_permissive"},"rows":[18446744073709551615,-0.0,2.5E-324]}']
];
/** Counted members whose names make the written path of one node equal another's: a dot, a
 * bracket, a quote, the projector's key prefix and the empty name, at several depths. Each is
 * given as payload, the member in the member-path syntax and its segments; the TypeScript is run on
 * the payload and on it with the member emptied, and the difference is what lies in the member. */
const COUNTED_CASES: { payload: Record<string, unknown>; member: string; segments: (string | number)[]; also?: string[] }[] = [
  { payload: { group: { rows: [1, 2] }, "group.rows": [3] }, member: "$.group.rows", segments: ["group", "rows"] },
  { payload: { group: { rows: [1, 2] }, "group.rows": [3] }, member: '$["group.rows"]', segments: ["group.rows"] },
  { payload: { group: [{ rows: [1, 2] }], "group[0].rows": [3] }, member: "$.group[0].rows", segments: ["group", 0, "rows"] },
  { payload: { group: [{ rows: [1, 2] }], "group[0].rows": [3] }, member: '$["group[0].rows"]', segments: ["group[0].rows"] },
  { payload: { 'a"b': { x: [1, 2] }, a: { '"b': { x: [3] } } }, member: '$["a\\"b"].x', segments: ['a"b', "x"] },
  { payload: { "": { rows: [1, 2] }, rows: [3], ".rows": [4] }, member: '$[""].rows', segments: ["", "rows"] },
  { payload: { outer: { group: { rows: [1, 2] }, "group.rows": [3] }, "outer.group": { rows: [4] } }, member: "$.outer.group.rows", segments: ["outer", "group", "rows"] },
  { payload: { x: [{ "y.z": [1], y: { z: [2, 3] } }] }, member: "$.x[0].y.z", segments: ["x", 0, "y", "z"] },
  { payload: { "__route_key__a": [1], a: [2] }, member: "$.a", segments: ["a"] },
  { payload: { rows: [{ note: "invented", contains_payload: true }, { note: "invented" }], "rows[0]": { note: "x" } }, member: "$.rows", segments: ["rows"] },
  // Overlapping members: the member and members inside it are counted together; what lies in
  // both is counted under the enclosing member.
  { payload: { section: { rows: [10, 20] } }, member: "$.section", segments: ["section"], also: ["$.section.rows"] },
  { payload: { a: { b: [{ c: 1, note: "invented" }, 2], d: "invented" }, e: [3] }, member: "$.a", segments: ["a"], also: ["$.a.b[0]", "$.a.b"] }
];

/** Held documents: invented text, including the forms the leaf rule reads as unknown or not. */
const HELD_DOCUMENTS = ["<!doctype html><html><body><p>Invented report</p></body></html>", "TBD", "", "tbd", " TBD", "<p>TBD</p>"];

/** The value at `pointer` (member names and list indices); a missing step fails. */
const at = (value: Json, pointer: (string | number)[]): Json =>
  pointer.reduce((node, key) => {
    if (typeof key === "number") {
      if (!Array.isArray(node) || key >= node.length) throw new Error(`no entry ${key} at ${JSON.stringify(pointer)}`);
      return node[key];
    }
    if (!isObject(node) || !Object.prototype.hasOwnProperty.call(node, key)) throw new Error(`no member ${key} at ${JSON.stringify(pointer)}`);
    return node[key];
  }, value);

const digestLine = (decision: RedactionDecision): string =>
  JSON.stringify([
    decision.path,
    decision.field_class,
    decision.privacy_classification,
    decision.redistribution_status,
    decision.review_status,
    decision.export_context,
    decision.action,
    decision.reason_code,
    decision.source_metadata_present
  ]);
const sha256 = (text: string): string => createHash("sha256").update(text, "utf8").digest("hex");
const digest = (lines: string[]): string => sha256([...lines].sort().join("\n"));

/** RFC 8785 canonical JSON of a decoded value: members in UTF-16 code unit order, strings and
 * numbers as JSON.stringify writes them (the scheme's own serialisation). */
function canonical(value: unknown): string {
  if (value === null || typeof value !== "object") return JSON.stringify(value);
  if (Array.isArray(value)) return `[${value.map(canonical).join(",")}]`;
  const object = value as Record<string, unknown>;
  return `{${Object.keys(object)
    .sort()
    .map((key) => `${JSON.stringify(key)}:${canonical(object[key])}`)
    .join(",")}}`;
}
/** The SHA-256 of a controlled payload's canonical JSON, or null for a null payload. */
const payloadDigest = (payload: unknown): string | null => (payload === null ? null : sha256(canonical(payload)));

/** The count of each [action, reason_code], sorted. */
function tally(decisions: RedactionDecision[]): [string, string, number][] {
  const counts = new Map<string, number>();
  for (const decision of decisions) {
    const key = JSON.stringify([decision.action, decision.reason_code]);
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  return [...counts.entries()].map(([key, count]) => [...(JSON.parse(key) as [string, string]), count] as [string, string, number]).sort((a, b) => (JSON.stringify(a) < JSON.stringify(b) ? -1 : 1));
}

const summaryOf = (controlled: ControlledRouteExport) => ({
  decision_count: controlled.summary.decision_count,
  finding_count: controlled.summary.finding_count,
  redacted_count: controlled.summary.redacted_count,
  omitted_count: controlled.summary.omitted_count,
  warning_count: controlled.summary.warning_count,
  blocking_count: controlled.summary.blocking_count
});

/** Deep equality of decoded JSON values. */
function jsonEqual(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a !== "object" || typeof b !== "object" || a === null || b === null) return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  const ak = Object.keys(a as object);
  const bk = Object.keys(b as object);
  if (ak.length !== bk.length) return false;
  return ak.every((key) => Object.prototype.hasOwnProperty.call(b, key) && jsonEqual((a as Json)[key], (b as Json)[key]));
}

/** One controlled export as a vector: everything a native caller relies on, and the digest of the
 * whole decision list. */
function outcome(controlled: ControlledRouteExport, input: unknown) {
  return {
    summary: summaryOf(controlled),
    blocked: controlled.blocked,
    materialization_withheld: controlled.summary.materialization_withheld,
    local_first: controlled.summary.local_first ?? null,
    tally: tally(controlled.decisions),
    decisions_sha256: digest(controlled.decisions.map(digestLine)),
    // A blocked export returns no payload; one that is not blocked returns its payload, which may
    // be JSON null (an admitted null, or a root the walk omits).
    payload: controlled.blocked ? "absent" : controlled.payload === null ? "null" : jsonEqual(controlled.payload, input) ? "input" : "other",
    payload_sha256: payloadDigest(controlled.payload)
  };
}

// --- The corpus and the statement cases, expanded as redactionExportControls.test.ts expands them.
const corpus = read("fixtures/redaction_export_controls/cases.json");
const statementSpec = corpus.statement_cases;
function defineMember(object: Record<string, unknown>, key: string, value: unknown): void {
  Object.defineProperty(object, key, { value, enumerable: true, writable: true, configurable: true });
}
function withStatement(value: unknown, members: Record<string, unknown>): unknown {
  if (Array.isArray(value)) return value.map((item) => withStatement(item, members));
  if (typeof value !== "object" || value === null) return value;
  const output: Record<string, unknown> = {};
  for (const [key, item] of Object.entries(value)) {
    if (key === "@statement") {
      for (const [member, memberValue] of Object.entries(structuredClone(members))) defineMember(output, member, memberValue);
    } else defineMember(output, key, withStatement(item, members));
  }
  return output;
}
function statementPayloads(): [string, unknown][] {
  const cases: [string, unknown][] = [];
  for (const position of statementSpec.positions) {
    for (const statement of statementSpec.statements) cases.push([`${position.name}/${statement.name}`, withStatement(position.payload, statement.members)]);
    if (position.expected_decisions !== undefined) {
      for (const other of statementSpec.non_statements) cases.push([`${position.name}/${other.name}`, withStatement(position.payload, other.members)]);
    }
  }
  for (const named of statementSpec.named_cases) cases.push([named.case_id, named.payload]);
  for (const raw of statementSpec.raw_cases) cases.push([raw.case_id, raw.payload]);
  return cases;
}

const ITEM_SETTINGS: [ControlExportContext, boolean, boolean][] = [
  ...SETTINGS.map(([context, intent]): [ControlExportContext, boolean, boolean] => [context, intent, false]),
  ["user_released_report", false, false],
  ["user_released_report", false, true]
];

/** Taken once, after the digest helpers it uses are defined. */
const TAKEN = inventory();

function parityVectors() {
  const decisionRow = (decision: RedactionDecision) => [
    decision.action,
    decision.reason_code,
    decision.source_metadata_present,
    decision.field_class,
    decision.privacy_classification,
    decision.redistribution_status,
    decision.review_status
  ];
  const corpusItems = corpus.cases.map((parityCase: Json) => ({
    case_id: parityCase.case_id,
    classify: ITEM_SETTINGS.map(([context, local, release]) =>
      decisionRow(classifyExportItem(parityCase.item, { exportContext: context, explicitLocalPrivateIntent: local, explicitUserReleaseIntent: release }))
    ),
    route: SETTINGS.map(([context, intent]) => {
      const controlled = controlRouteExport({ item: parityCase.item }, { routeId: "DREP-JSON-002", exportContext: context, explicitLocalPrivateIntent: intent });
      const { payload, payload_sha256 } = outcome(controlled, { item: parityCase.item });
      return { decisions: controlled.decisions.map(digestLine).sort(), blocked: controlled.blocked, payload, payload_sha256 };
    }),
    user_release: [false, true].map((intent) => {
      const controlled = controlUserReleasedReportPackageRequest({ item: parityCase.item }, {}, intent);
      const { payload, payload_sha256 } = outcome(controlled, { item: parityCase.item });
      return {
        decisions: controlled.decisions.map(digestLine).sort(),
        blocked: controlled.blocked,
        materialization_withheld: controlled.summary.materialization_withheld,
        payload,
        payload_sha256
      };
    })
  }));
  const statements = statementPayloads().map(([caseId, payload]) => ({
    case_id: caseId,
    route: SETTINGS.map(([context, intent]) =>
      outcome(controlRouteExport(payload, { routeId: statementSpec.route_id, exportContext: context, explicitLocalPrivateIntent: intent }), payload)
    ),
    user_release: [false, true].map((intent) => outcome(controlUserReleasedReportPackageRequest(payload, {}, intent), payload))
  }));
  const routes = [...GOVERNED_LOCAL_FIRST_ROUTE_IDS].sort();
  const admission: unknown[] = [];
  for (const routeId of [...routes, "DOTH-UNKNOWN-999", ""]) {
    for (const context of [...CONTROL_EXPORT_CONTEXTS, "invented_context", ""]) {
      for (const local of [false, true]) {
        for (const release of [null, false, true]) {
          admission.push({
            route_id: routeId,
            export_context: context,
            local,
            release,
            evidence: enforceLocalFirstRoute({ routeId, exportContext: context, explicitLocalPrivateIntent: local, ...(release === null ? {} : { explicitUserReleaseIntent: release }) })
          });
        }
      }
    }
  }
  const held = HELD_DOCUMENTS.map((text) => ({
    text,
    route: SETTINGS.map(([context, intent]) => {
      const controlled = controlRouteExport(text, { routeId: "DREP-HTML-SAVE-005", exportContext: context, explicitLocalPrivateIntent: intent, requireLosslessMaterialization: true });
      return { ...outcome(controlled, text), decisions: controlled.decisions.map(digestLine) };
    })
  }));
  const special = SPECIAL_PAYLOADS.map(([routeId, payload]) => ({
    route_id: routeId,
    payload,
    settings: SETTINGS.flatMap(([context, intent]) =>
      [false, true].map((lossless) => {
        const controlled = controlRouteExport(payload, { routeId, exportContext: context, explicitLocalPrivateIntent: intent, requireLosslessMaterialization: lossless });
        return {
          lossless,
          ...outcome(controlled, payload),
          decisions: controlled.decisions.map(digestLine).sort(),
          // Whether the controlled copy equals the payload, where a copy is returned.
          copy_equals: controlled.blocked ? null : controlled.payload === null ? payload === null : jsonEqual(controlled.payload, payload)
        };
      })
    )
  }));
  const specialTexts = SPECIAL_PAYLOAD_TEXTS.map(([routeId, text]) => {
    const payload = JSON.parse(text) as unknown;
    return {
      route_id: routeId,
      payload_text: text,
      settings: SETTINGS.flatMap(([context, intent]) =>
        [false, true].map((lossless) => {
          const controlled = controlRouteExport(payload, { routeId, exportContext: context, explicitLocalPrivateIntent: intent, requireLosslessMaterialization: lossless });
          return { lossless, ...outcome(controlled, payload), decisions: controlled.decisions.map(digestLine).sort() };
        })
      )
    };
  });
  const emptied = (payload: unknown, segments: (string | number)[]): unknown => {
    const copy = structuredClone(payload) as Json;
    const parent = at(copy, segments.slice(0, -1));
    const last = segments[segments.length - 1];
    parent[last] = Array.isArray(parent[last]) ? [] : {};
    return copy;
  };
  const counted = COUNTED_CASES.map(({ payload, member, segments, also }) => {
    const bare = emptied(payload, segments);
    return {
      payload,
      member,
      segments,
      ...(also === undefined ? {} : { also }),
      route: SETTINGS.map(([context, intent]) => {
        const options = { routeId: "DREP-IPC-003", exportContext: context, explicitLocalPrivateIntent: intent };
        const full = controlRouteExport(payload, options);
        return { full: outcome(full, payload), emptied_tally: tally(controlRouteExport(bare, options).decisions) };
      }),
      user_release: [false, true].map((intent) => {
        const full = controlUserReleasedReportPackageRequest(payload, {}, intent);
        return { full: outcome(full, payload), emptied_tally: tally(controlUserReleasedReportPackageRequest(bare, {}, intent).decisions) };
      })
    };
  });
  const reportJson = TAKEN.reportJson.map(([file, pointer]) => {
    const input = at(read(file), pointer);
    return {
      file,
      pointer,
      route_id: "DREP-UI-001/DREP-JSON-002",
      settings: SETTINGS.map(([context, intent]) =>
        outcome(controlRouteExport(input, { routeId: "DREP-UI-001/DREP-JSON-002", exportContext: context, explicitLocalPrivateIntent: intent }), input)
      )
    };
  });
  const renderInputs = TAKEN.renderInputs.map(([file, pointer]) => {
    const input = at(read(file), pointer);
    return {
      file,
      pointer,
      route_id: "DREP-IPC-003",
      settings: SETTINGS.map(([context, intent]) =>
        outcome(controlRouteExport(input, { routeId: "DREP-IPC-003", exportContext: context, explicitLocalPrivateIntent: intent, requireLosslessMaterialization: true }), input)
      )
    };
  });
  const packageRequests = TAKEN.packageRequests.map(({ file, pointer, model }) => {
    const request = at(read(file), pointer);
    const modelValue = at(read(model.file), model.pointer);
    return {
      file,
      pointer,
      model,
      route_id: "DREP-PACKAGE-SAVE-009",
      settings: SETTINGS.map(([context, intent]) =>
        outcome(
          controlRouteExport(request, { routeId: "DREP-PACKAGE-SAVE-009", exportContext: context, explicitLocalPrivateIntent: intent, requireLosslessMaterialization: true }),
          request
        )
      ),
      user_release: [false, true].map((intent) => outcome(controlUserReleasedReportPackageRequest(request, modelValue, intent), request))
    };
  });
  return {
    description:
      "DEL-12-02: the TypeScript control's answers, which the native route rule (core/security/export_control) is held equal to. Written by apps/desktop/src/features/redaction-controls/nativeExportControlVectors.test.ts from the real TypeScript control; stale fails. Settings are [context, wrapper local-private intent]; item settings add the wrapper's user-release intent. A decision line is the JSON text of [path, field_class, privacy_classification, redistribution_status, review_status, export_context, action, reason_code, source_metadata_present]; decisions_sha256 is the SHA-256 of a decision list's lines sorted by JavaScript's string order and joined by newlines. payload is absent (the export is blocked and returns no payload), null (it returns JSON null), input (the controlled copy equals the input) or other; payload_sha256 is the SHA-256 of the controlled payload's RFC 8785 canonical JSON, over the value as JavaScript reads it (every number a double), null for a null or absent payload; every entry for which the TypeScript returns a payload carries it. special_payload_texts give their payload as the JSON text the TypeScript parsed. counted_cases give, per setting, the whole control and the tally of the same payload with the member emptied; also names members inside the member counted with it. Every value is invented.",
    deliverable_id: "DEL-12-02",
    settings: SETTINGS,
    item_settings: ITEM_SETTINGS,
    catalogue: { governed: routes, local_private_only: [...LOCAL_PRIVATE_ONLY_ROUTE_IDS].sort() },
    admission,
    corpus_items: corpusItems,
    statement_cases: statements,
    held_documents: held,
    special_payloads: special,
    special_payload_texts: specialTexts,
    counted_cases: counted,
    inventory: { files: TAKEN.files, excluded: EXCLUDED, duplicates: TAKEN.duplicates },
    report_json: reportJson,
    render_inputs: renderInputs,
    package_requests: packageRequests
  };
}

/** One entry per line inside each top-level list, so a change reads in a diff. */
function vectorText(vectors: Record<string, unknown>): string {
  const lines = ["{"];
  const keys = Object.keys(vectors);
  keys.forEach((key, index) => {
    const value = vectors[key];
    const comma = index < keys.length - 1 ? "," : "";
    if (Array.isArray(value) && value.length > 0 && typeof value[0] === "object" && !Array.isArray(value[0])) {
      lines.push(`  ${JSON.stringify(key)}: [`);
      value.forEach((entry, entryIndex) => lines.push(`    ${JSON.stringify(entry)}${entryIndex < value.length - 1 ? "," : ""}`));
      lines.push(`  ]${comma}`);
    } else {
      lines.push(`  ${JSON.stringify(key)}: ${JSON.stringify(value)}${comma}`);
    }
  });
  lines.push("}");
  return `${lines.join("\n")}\n`;
}

function holdOrWrite(relative: string, text: string): void {
  const target = path.join(root, relative);
  if (WRITE) {
    writeFileSync(target, text);
    return;
  }
  const committed = readFileSync(target, "utf8");
  expect(committed === text, `${relative} is stale: run with OPENPIPESTRESS_WRITE_EXPORT_CONTROL_VECTORS=1 and commit it`).toBe(true);
}

describe("DEL-12-02: the native route rule's vectors from the TypeScript control", () => {
  it("takes every committed report fixture or names why not", () => {
    // `inventory` fails on a file that holds no input and is not excluded; these pin what it takes.
    expect(TAKEN.files).toBe(58 + 14);
    expect(TAKEN.renderInputs.length).toBe(27);
    expect(TAKEN.packageRequests.length).toBe(10);
    expect(Object.keys(EXCLUDED).length).toBe(33 + 13);
    // The four embedded render inputs of the derivation vectors; the runner refusal request's
    // report is the first of them, found again.
    expect(TAKEN.renderInputs.filter(([file]) => file.endsWith("user_release_derivation_vectors.json")).length).toBe(4);
    expect(TAKEN.duplicates).toEqual([
      {
        kind: "render",
        file: `${REPORTS}/invented/user_release_runner_refusal_request.json`,
        pointer: ["report"],
        same_as: { file: `${REPORTS}/invented/user_release_derivation_vectors.json`, pointer: ["vectors", 0, "expected", "report"] }
      }
    ]);
    expect(TAKEN.reportJson.map(([file]) => file)).toEqual([`${REPORTS}/invented/calculation_report_fixture.json`]);
    expect(TAKEN.packageRequests.map(({ file }) => file)).toContain(`${REPORTS}/invented/user_release_runner_refusal_request.json`);
    // The headless runner's export-results witness: its package request with the model its
    // generator names, and its render input.
    const witness = `${WITNESS_INPUTS}/del1005_export_results_success_input.json`;
    expect(TAKEN.packageRequests.filter(({ file }) => file === witness)).toEqual([
      { file: witness, pointer: ["export_results"], model: { file: "fixtures/model_operations/precision_connected_ui_model.json", pointer: [] } }
    ]);
    expect(TAKEN.renderInputs.filter(([file]) => file === witness)).toEqual([[witness, ["export_results", "report"]]]);
  });

  it("writes or holds the parity vectors", () => {
    holdOrWrite(PARITY, vectorText(parityVectors()));
  }, TIMEOUT_MS);
});
