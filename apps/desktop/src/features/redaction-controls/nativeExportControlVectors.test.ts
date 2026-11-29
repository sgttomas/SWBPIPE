/** DEL-12-02 AC-011 and REQ-017: the TypeScript control's own answers, written as vectors that the
 * native route rule (`core/security/export_control`) is held equal to by its tests. Nothing here
 * changes or decides anything: every answer is computed by this module's real exports
 * (`classifyExportItem`, `controlRouteExport`, `controlUserReleasedReportPackageRequest`,
 * `enforceLocalFirstRoute`) on committed invented inputs.
 *
 * Two files are written, each compared byte for byte with the committed file (stale fails;
 * `OPENPIPESTRESS_WRITE_EXPORT_CONTROL_VECTORS=1` writes them instead):
 * - `fixtures/redaction_export_controls/native_parity_vectors.json`: the route catalogue; route
 *   admission for every route, context and intent; every corpus item through the item
 *   classifier in every context with and without intent, through the generic route and through
 *   the user-release projector; every expanded statement case and raw case through the route in
 *   every setting; a held document's one-leaf decision; and whole-request parity on every
 *   committed report witness (render inputs, package requests, user-release requests), each as
 *   its summary, its blocked and withheld outcome, its admission evidence, the count of each
 *   action and reason, and the SHA-256 of its whole decision list.
 * - `fixtures/redaction_export_controls/native_member_count_vectors.json`: for every committed
 *   render input and setting, `controlRouteExport(full) − controlRouteExport(skeleton)`, the
 *   skeleton being the input with the three row-scale members (`result_rows`,
 *   `calculation_report.result_export_refs`, `report_sections.diagnostics`) emptied.
 *
 * A decision list is digested as its decisions, each the JSON text of `[path, field_class,
 * privacy_classification, redistribution_status, review_status, export_context, action,
 * reason_code, source_metadata_present]`, sorted by JavaScript's string order and joined by
 * newlines. All data is invented. */
import { createHash } from "node:crypto";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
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
const MEMBERS = "fixtures/redaction_export_controls/native_member_count_vectors.json";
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

const INVENTED = "fixtures/reports/invented";
/** Every committed report witness, as [file, JSON pointer segments]. Each directory's files are
 * listed explicitly, and the test below fails if a directory gains one that is not listed. */
const RENDER_INPUTS: [string, string[]][] = [
  [`${INVENTED}/report_standing_witnesses/pressure_3_gap_unresolved.render.json`, ["input"]],
  [`${INVENTED}/report_standing_witnesses/pressure_3_coupled_friction_sensitive.render.json`, ["input"]],
  [`${INVENTED}/report_standing_witnesses/pressure_3_coupled_friction_sensitive.app_render_request.json`, ["input"]],
  [`${INVENTED}/pf_timoshenko_not_eligible/sensitive_torsion.app_render_request.json`, ["input"]],
  ...[
    "coordinate_system_not_text",
    "coordinate_systems_order_and_trim",
    "empty_rows",
    "exact_unknown_kind_units",
    "section_basis_nel_alone",
    "section_basis_trim",
    "session_diagnostics_after_results"
  ].map((name): [string, string[]] => [`${INVENTED}/report_members_vectors/${name}.json`, ["report"]]),
  ...[
    "pressure_2_connector",
    "pressure_2_connector_combinations",
    "pressure_2_load_reference_states",
    "pressure_2_realized_bend",
    "pressure_2_straight",
    "pressure_source_1"
  ].map((name): [string, string[]] => [`${INVENTED}/exact_report_package_requests/${name}.json`, ["request", "report"]]),
  ...["pressure_2_straight", "pressure_source_1"].map((name): [string, string[]] => [`${INVENTED}/user_release_exact/${name}.json`, ["request", "report"]])
];
/** The committed whole package requests, with the model each was built for. */
const PACKAGE_REQUESTS: string[] = [
  ...[
    "pressure_2_connector",
    "pressure_2_connector_combinations",
    "pressure_2_load_reference_states",
    "pressure_2_realized_bend",
    "pressure_2_straight",
    "pressure_source_1"
  ].map((name) => `${INVENTED}/exact_report_package_requests/${name}.json`),
  ...["pressure_2_straight", "pressure_source_1"].map((name) => `${INVENTED}/user_release_exact/${name}.json`)
];
/** The row-scale members the native side places (DEL-08-01 report by handle). */
const ROW_MEMBERS: string[][] = [["result_rows"], ["calculation_report", "result_export_refs"], ["report_sections", "diagnostics"]];
/** Held documents: invented text, including the forms the leaf rule reads as unknown or not. */
const HELD_DOCUMENTS = ["<!doctype html><html><body><p>Invented report</p></body></html>", "TBD", "", "tbd", " TBD", "<p>TBD</p>"];

const at = (value: Json, pointer: string[]): Json => pointer.reduce((node, key) => node[key], value);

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
    payload: controlled.payload === null ? "null" : jsonEqual(controlled.payload, input) ? "input" : "other"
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
      return { decisions: controlled.decisions.map(digestLine).sort(), blocked: controlled.blocked, payload: outcome(controlled, { item: parityCase.item }).payload };
    }),
    user_release: [false, true].map((intent) => {
      const controlled = controlUserReleasedReportPackageRequest({ item: parityCase.item }, {}, intent);
      return { decisions: controlled.decisions.map(digestLine).sort(), blocked: controlled.blocked, materialization_withheld: controlled.summary.materialization_withheld };
    })
  }));
  const statements = statementPayloads().map(([caseId, payload]) => ({
    case_id: caseId,
    route: SETTINGS.map(([context, intent]) =>
      outcome(controlRouteExport(payload, { routeId: statementSpec.route_id, exportContext: context, explicitLocalPrivateIntent: intent }), payload)
    ),
    user_release:
      typeof payload === "object" && payload !== null && !Array.isArray(payload)
        ? [false, true].map((intent) => outcome(controlUserReleasedReportPackageRequest(payload as Record<string, unknown>, {}, intent), payload))
        : null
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
  const renderInputs = RENDER_INPUTS.map(([file, pointer]) => {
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
  const packageRequests = PACKAGE_REQUESTS.map((file) => {
    const fixture = read(file);
    return {
      file,
      pointer: ["request"],
      route_id: "DREP-PACKAGE-SAVE-009",
      settings: SETTINGS.map(([context, intent]) =>
        outcome(
          controlRouteExport(fixture.request, { routeId: "DREP-PACKAGE-SAVE-009", exportContext: context, explicitLocalPrivateIntent: intent, requireLosslessMaterialization: true }),
          fixture.request
        )
      ),
      user_release: [false, true].map((intent) => outcome(controlUserReleasedReportPackageRequest(fixture.request, fixture.model, intent), fixture.request))
    };
  });
  return {
    description:
      "DEL-12-02: the TypeScript control's answers, which the native route rule (core/security/export_control) is held equal to. Written by apps/desktop/src/features/redaction-controls/nativeExportControlVectors.test.ts from the real TypeScript control; stale fails. Settings are [context, wrapper local-private intent]; item settings add the wrapper's user-release intent. A decision line is the JSON text of [path, field_class, privacy_classification, redistribution_status, review_status, export_context, action, reason_code, source_metadata_present]; decisions_sha256 is the SHA-256 of a decision list's lines sorted by JavaScript's string order and joined by newlines. payload is null, input (the controlled copy equals the input) or other. Every value is invented.",
    deliverable_id: "DEL-12-02",
    settings: SETTINGS,
    item_settings: ITEM_SETTINGS,
    catalogue: { governed: routes, local_private_only: [...LOCAL_PRIVATE_ONLY_ROUTE_IDS].sort() },
    admission,
    corpus_items: corpusItems,
    statement_cases: statements,
    held_documents: held,
    render_inputs: renderInputs,
    package_requests: packageRequests
  };
}

function memberVectors() {
  return {
    description:
      "DEL-12-02: for every committed render input and setting, the TypeScript control of the whole input on route DREP-IPC-003 (lossless) and of its skeleton, the same input with the row-scale members (members, by JSON pointer segments) emptied; the difference is what the natively placed members add. Written by apps/desktop/src/features/redaction-controls/nativeExportControlVectors.test.ts; stale fails. member_decisions_sha256 digests the decision lines the whole input has and the skeleton does not, as native_parity_vectors.json digests a list. Every value is invented.",
    deliverable_id: "DEL-12-02",
    members: ROW_MEMBERS,
    settings: SETTINGS,
    inputs: RENDER_INPUTS.map(([file, pointer]) => {
      const input = at(read(file), pointer);
      const skeleton = structuredClone(input);
      const entries = ROW_MEMBERS.map((segments) => {
        const parent = at(skeleton, segments.slice(0, -1));
        const list = parent?.[segments[segments.length - 1]];
        expect(Array.isArray(list), `${file} ${segments.join(".")}`).toBe(true);
        parent[segments[segments.length - 1]] = [];
        return list.length;
      });
      return {
        file,
        pointer,
        entries,
        settings: SETTINGS.map(([context, intent]) => {
          const options = { routeId: "DREP-IPC-003", exportContext: context, explicitLocalPrivateIntent: intent, requireLosslessMaterialization: true };
          const full = controlRouteExport(input, options);
          const bare = controlRouteExport(skeleton, options);
          const remaining = new Map<string, number>();
          for (const line of bare.decisions.map(digestLine)) remaining.set(line, (remaining.get(line) ?? 0) + 1);
          const added: string[] = [];
          for (const line of full.decisions.map(digestLine)) {
            const left = remaining.get(line) ?? 0;
            if (left > 0) remaining.set(line, left - 1);
            else added.push(line);
          }
          expect([...remaining.values()].every((left) => left === 0), `${file} ${context} ${intent}: the skeleton decides nothing the input does not`).toBe(true);
          return {
            full: { summary: summaryOf(full), tally: tally(full.decisions), blocked: full.blocked, materialization_withheld: full.summary.materialization_withheld },
            skeleton: { summary: summaryOf(bare), tally: tally(bare.decisions), blocked: bare.blocked, materialization_withheld: bare.summary.materialization_withheld },
            member_decisions_sha256: digest(added)
          };
        })
      };
    })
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
  it("lists every committed report witness", () => {
    const listed = new Set([...RENDER_INPUTS.map(([file]) => file), ...PACKAGE_REQUESTS]);
    for (const directory of ["exact_report_package_requests", "report_members_vectors", "user_release_exact"]) {
      for (const name of readdirSync(path.join(root, INVENTED, directory))) {
        if (name.endsWith(".overlay.json")) continue;
        expect(listed.has(`${INVENTED}/${directory}/${name}`), `${directory}/${name}`).toBe(true);
      }
    }
  });

  it("writes or holds the parity vectors", () => {
    holdOrWrite(PARITY, vectorText(parityVectors()));
  }, TIMEOUT_MS);

  it("writes or holds the member count vectors", () => {
    holdOrWrite(MEMBERS, vectorText(memberVectors()));
  }, TIMEOUT_MS);
});
