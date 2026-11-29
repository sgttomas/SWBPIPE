/** DEL-08-01, report by handle: committed vectors from the desktop's real builders for the
 * two runs no other committed input covers, and the run records of the two standing witnesses,
 * which the native side's parity reads (`core/reporting/report_package/tests/report_members_parity.rs`,
 * `by_handle_*`):
 *
 * - `health_lines.json`: a plain (Euler-Bernoulli) pressure-free report input
 *   (`buildRenderableReportInput`) carrying a numerical-health line for each of the five states
 *   after the source rows, with its session (model, delivered bytes, input manifest, run record)
 *   and what the Current builder's result document (`buildCurrentResultExport`) states.
 * - `rule_pack_exclusion.json`, `rule_pack_exclusion_carried.json`: a run whose model references
 *   rule packs the solve left out of the input manifest (one unresolved, one with a checksum
 *   mismatch), as the session records it; in the second the producer itself already carries one
 *   of the two exclusions. Each with its report input and its document's summary.
 * - `witness_run_records.json`: for each standing witness (`reportStandingWitness.test.tsx`) and
 *   the pressure-free Timoshenko render request (`pf_timoshenko_not_eligible/`,
 *   `timoshenkoReportAnyStanding.app.test.tsx`), its run record, whole but for the row-scale
 *   `result_refs`, whose count is given. A standing witness's record built here is shown to be the witness's by
 *   its committed canonical SHA-256 (`<name>.package.json`, `run_record_sha256`); the Timoshenko
 *   request commits no record hash, so its record is shown to be the request's by the derivative
 *   hash its admission binds, which the record's run hashes enter.
 *
 * - `desktop_refusals.json`: the desktop's own answer to changed sessions, as the native facts'
 *   order of checks is held to it. On a plain pressure-free run (the health_lines session) and
 *   an exact run (the pressure replay pair, carried here), each named change of the record, the
 *   manifest, the source or the custody's job id (`changes`, as JSON-pointer operations), applied
 *   alone, and chosen pairs of them, each with the code the desktop's real builder gives:
 *   `buildCurrentResultExport` (purpose `report`) on the plain run, `admitExactReportSource` on
 *   the exact run and the pressure-free Timoshenko run (carried whole), after the
 *   record is re-sealed as the desktop would have it and, where the manifest changed, the manifest
 *   evidence rebuilt and the record re-bound to it. `null` is an admission. The pairs: one change
 *   per distinct code is ordered by the desktop itself (a pair's code is the earlier check's), and
 *   every adjacent pair of that order is committed, with the pairs the reviews reproduced. A
 *   custody fault is the admission's reading of a blank delivered job id (the one function this file
 *   replaces, and only while such a change is applied).
 *
 * Stale fails; `OPENPIPESTRESS_WRITE_REPORT_BY_HANDLE_VECTORS=<dir>` writes them. Unit transport
 * replay of committed producer bytes through mocked IPC; NOT a native UI qualification witness.
 * Every name, rule pack, job id and numerical-health line is invented. Standard claim fence
 * applies (claims taxonomy per DEC-081). */
import { afterEach, describe, expect, it, vi } from "vitest";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { resolve } from "node:path";
const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", async () => ({ invoke: (await import("../../test/nativeIngress")).ingressDecodingInvoke(invokeMock) }));
// A custody fault of the refusals vector: the delivered job's id, blank, as the admission reads it.
const custodyFault = vi.hoisted(() => ({ blankJob: false }));
vi.mock("../../services/previewService", async (importOriginal) => {
  const original = await importOriginal<typeof import("../../services/previewService")>();
  return { ...original, deliveredMechanicsResultJob: (result: Parameters<typeof original.deliveredMechanicsResultJob>[0]) => (custodyFault.blankJob ? " " : original.deliveredMechanicsResultJob(result)) };
});
import type { MechanicsResult, PreviewModel, RulePackReference } from "../../types";
import { createSolveJobTransport, nativeMechanicsReplayPair } from "../../test/nativeMechanicsReplay";
import { hex, inventedEnvelope, inventedReference } from "../../test/inventedRulePacks";
import { buildAnalysisRunPreview, resetSessionResultCustodyForTests, runPreviewMechanics } from "../../services/previewService";
import { buildCurrentSessionInputManifest, inputManifestRef } from "../../services/inputManifestService";
import { analysisRecordProjection } from "../../services/analysisRunCompatibility";
import { deliveredMechanicsResultJob } from "../../services/previewService";
import { admitExactReportSource } from "./exactReportAdmission";
import { createHash } from "node:crypto";
import { resolveModelRulePacks } from "../../services/modelRulePackResolution";
import { RULE_PACK_REF_UNRESOLVED } from "../../services/rulePackRefDiagnostics";
import { canonicalJsonString, canonicalSha256Hex, canonicalSha256HexCheckedV1 } from "../../services/hashService";
import { buildCurrentResultExport, type JsonObject } from "../result-export/resultExportAdapter";
import type { NumericalHealthView } from "../results/numericalHealth";
import type { NumericalHealthState } from "../results/numericalHealthText";
import { buildRenderableReportInput } from "./renderableReportInput";

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any
afterEach(() => {
  invokeMock.mockReset();
  vi.restoreAllMocks();
  resetSessionResultCustodyForTests();
  delete (window as Json).__TAURI_INTERNALS__;
});
const root = resolve(__dirname, "../../../../../");
const text = (path: string) => readFileSync(resolve(root, path), "utf8");
const json = (path: string) => JSON.parse(text(path));
const DIR = "fixtures/reports/invented/report_by_handle_vectors";
const WITNESSES = "fixtures/reports/invented/report_standing_witnesses";
const GENERATOR = "apps/desktop/src/features/report/reportByHandleVectors.test.ts";
const PF_REQUEST = "fixtures/reports/invented/pf_timoshenko_not_eligible/sensitive_torsion.app_render_request.json";
const WRITE = "OPENPIPESTRESS_WRITE_REPORT_BY_HANDLE_VECTORS";

/** The solver settings the desktop records in a session's input manifest
 * (`reportStandingWitness.test.tsx`). */
const DESKTOP_SOLVER_SETTINGS = { nonlinear_iteration_policy: "DEC-046-CV-B-product-preview-active-set-count-v1", sparse_evidence_lane: true };

type Session = { model: PreviewModel; result: MechanicsResult; analysisRun: Json; inputManifest: Json; bytes: string };

/** One native-capture solve of committed producer bytes for `model`, recorded as the session
 * records it, with `active_rule_packs` and the exclusions the solve-time resolution gives. */
async function solve(model: PreviewModel, bytes: string, jobIdPrefix: string, rulePacks: { active: Json[]; excluded: Json[] } = { active: [], excluded: [] }, settings: Json = DESKTOP_SOLVER_SETTINGS): Promise<Session> {
  (window as Json).__TAURI_INTERNALS__ = {};
  const transport = createSolveJobTransport(() => bytes, { jobIdPrefix });
  invokeMock.mockImplementation(transport.invoke);
  const result = await runPreviewMechanics(model, "sparse_interactive");
  const inputManifest = await buildCurrentSessionInputManifest({
    model,
    solver: { solver_name: result.producer!.component_name, solver_version: result.producer!.component_version, solver_build_ref: `${result.producer!.component_name}@${result.producer!.component_version}`, solver_mode: "sparse_interactive", settings },
    active_rule_packs: rulePacks.active,
    external_assets: []
  });
  const analysisRun = await buildAnalysisRunPreview(result, { inputManifest, rulePackExclusions: rulePacks.excluded });
  // The delivered bytes are the source the native side holds.
  expect(await canonicalJsonString(JSON.parse(bytes))).toBe(await canonicalJsonString(result));
  return { model, result, analysisRun, inputManifest, bytes };
}

/** What the vector states of the Current builder's result document: its canonical SHA-256, its
 * derivative hash, its diagnostics and the envelope members a package states. */
async function documentSummary(session: Session): Promise<JsonObject> {
  const { model, result, analysisRun, inputManifest } = session;
  const document = await buildCurrentResultExport({ model, result, analysisRun, inputManifest, purpose: "report" });
  const e = document.result_envelope;
  return {
    sha256: await canonicalSha256Hex(document),
    derivative_sha256: e.reproducibility.derivative_hash.value,
    diagnostics: e.diagnostics,
    solver_version: e.solver_version,
    unit_system_ref: e.unit_system_ref,
    load_basis_refs: e.load_basis_refs,
    model_hash: e.reproducibility.model_hash
  };
}

/** The local-private render input the desktop builds for the session. */
async function reportInput(session: Session, numericalHealth: NumericalHealthView | null = null): Promise<JsonObject> {
  const { model, result, analysisRun, inputManifest } = session;
  return await buildRenderableReportInput({ model, result, analysisRun, projectSummary: null, renderContext: { exportContext: "local_private", generatedAt: null }, inputManifest, numericalHealth }) as JsonObject;
}

/** A generic-route health view with one case per state (the builder reads each case's id, state
 * and integrity diagnostic id): invented case ids, one case with no integrity diagnostic. */
function healthView(): NumericalHealthView {
  const states: NumericalHealthState[] = ["checks_passed", "sensitive", "quality_unresolved", "solve_failed", "not_assessed"];
  const cases = states.map((state, index) => ({
    caseId: `invented-case-${index + 1}`,
    state,
    integrityDiagnosticId: state === "not_assessed" ? null : `diagnostic:numerical-integrity:invented-case-${index + 1}`
  }));
  return { route: "generic", cases } as unknown as NumericalHealthView;
}

function vector(name: string, description: string, session: Session, report: JsonObject, summary: JsonObject): JsonObject {
  return {
    schema_version: "1.0.0",
    generator: GENERATOR,
    description,
    name,
    model: session.model,
    source_text: session.bytes,
    input_manifest: session.inputManifest.manifest,
    run_record: session.analysisRun,
    report,
    document_summary: summary
  };
}

const HELD = inventedReference("invented-pack-held", hex("1"));
const MISSING = inventedReference("invented-pack-missing", hex("2"));
const CHANGED = inventedReference("invented-pack-changed", hex("3"));

/** The preview pair's sparse solve with model rule-pack references, resolved against an invented
 * store holding one pack and one with another checksum; `edit` may change the producer's result. */
async function excludedSession(jobIdPrefix: string, edit?: (source: MechanicsResult) => void): Promise<Session> {
  const pair = nativeMechanicsReplayPair("sparse_interactive", { profile: "preview" });
  const model = structuredClone(pair.model) as PreviewModel;
  model.rule_pack_refs = [HELD, MISSING, CHANGED] as RulePackReference[];
  const store = new Map([
    [HELD.rule_pack_id, inventedEnvelope(model.project.id, HELD.rule_pack_id, hex("1"))],
    [CHANGED.rule_pack_id, inventedEnvelope(model.project.id, CHANGED.rule_pack_id, hex("4"))]
  ]);
  const resolution = await resolveModelRulePacks(model, async (_projectId, id) => ({ route: "tauri_backend", envelope: store.get(id) ?? null }));
  let bytes = pair.bytes;
  if (edit) {
    const source = JSON.parse(bytes) as MechanicsResult;
    edit(source);
    bytes = JSON.stringify(source);
  }
  const session = await solve(model, bytes, jobIdPrefix, { active: resolution.active_rule_packs, excluded: resolution.excluded });
  expect(resolution.excluded.length).toBe(2);
  return session;
}

type Shape = { name: string; rawPath: string; requestPath: string };
const STANDING: readonly Shape[] = [
  { name: "pressure_3_gap_unresolved", rawPath: `${WITNESSES}/pressure_3_gap_unresolved-sparse_interactive.raw.json`, requestPath: "validation/references/rt_a3_s6/requests/c1_gap.json" },
  { name: "pressure_3_coupled_friction_sensitive", rawPath: `${WITNESSES}/pressure_3_coupled_friction_sensitive-sparse_interactive.raw.json`, requestPath: `${WITNESSES}/coupled_friction.request.json` }
];

/** The standing witness's session, exactly as `reportStandingWitness.test.tsx` solves it. */
async function standingSession(item: Shape): Promise<Session> {
  const model = structuredClone(json(item.requestPath).model) as PreviewModel;
  for (const loadCase of model.load_cases) if (loadCase.label === undefined) Object.assign(loadCase, { label: loadCase.id, kind: "invented_test_case", status: "invented_test_status" });
  if (typeof model.project.name !== "string") Object.assign(model.project, { name: `Invented report-standing witness ${item.name}` });
  return solve(model, text(item.rawPath), `invented-standing-${item.name}-job`);
}

/** One JSON-pointer operation of a named change: `value` set at `pointer` in the record, the
 * manifest document or the source result. */
type Op = { target: "record" | "manifest" | "source" | "custody"; pointer: string; value: Json };
type Change = { name: string; ops: Op[] };
const OTHER = "invented-other-value";

function pointerParts(pointer: string): string[] {
  return pointer.split("/").slice(1).map((part) => part.replaceAll("~1", "/").replaceAll("~0", "~"));
}
/** Sets `value` at `pointer`; throws where the path does not exist. */
function setAt(document: Json, pointer: string, value: Json): void {
  const parts = pointerParts(pointer);
  let item = document;
  for (const part of parts.slice(0, -1)) {
    if (item === null || typeof item !== "object" || !(part in item)) throw new Error(`NO_SUCH_MEMBER ${pointer}`);
    item = item[part];
  }
  if (item === null || typeof item !== "object") throw new Error(`NO_SUCH_MEMBER ${pointer}`);
  item[parts[parts.length - 1]] = structuredClone(value);
}
function membersOf(value: Json, prefix: string, skip: readonly string[] = []): string[] {
  return Object.keys(value).map((key) => `${prefix}/${key}`).filter((pointer) => !skip.includes(pointer));
}

/** The changes tried on a session: the targeted faults first (so that each code's first change is
 * a targeted one), then every member of the record (top level, `analysis_run`, its
 * reproducibility, its two checksums, a row reference) and the manifest replaced in turn. */
/** An aggregate numerical quality that contradicts the source's case (the reader refuses it,
 * `NUMERICAL_AGGREGATE_CONTRADICTION`): `sensitive` over checks that passed, or `checks_passed`
 * where the source's aggregate is already `sensitive`, so that the change is one on every run. */
function aggregateContradiction(session: Session): Change {
  const value = session.result.numerical_quality?.status === "sensitive" ? "checks_passed" : "sensitive";
  return { name: `source numerical_quality.status = ${value}`, ops: [{ target: "source", pointer: "/numerical_quality/status", value }] };
}

function catalogue(session: Session): Change[] {
  const record = session.analysisRun, manifest = session.inputManifest.manifest;
  const r = (pointer: string, value: Json): Change => ({ name: `record ${pointer} = ${JSON.stringify(value)}`, ops: [{ target: "record", pointer, value }] });
  const m = (pointer: string, value: Json): Change => ({ name: `manifest ${pointer} = ${JSON.stringify(value)}`, ops: [{ target: "manifest", pointer, value }] });
  const otherMode = manifest.solver_basis.solver_mode === "sparse_interactive" ? "dense_scrutiny" : "sparse_interactive";
  const changes: Change[] = [
    aggregateContradiction(session),
    r("/analysis_run/diagnostics/0/source_annotation/message", "invented changed"),
    r("/analysis_run/load_basis_refs", []),
    r("/analysis_run/professional_boundary/human_review_required", false),
    r("/analysis_run/professional_boundary/software_makes_compliance_claim", true),
    r("/analysis_run/run_id", "run:other-invented-run"),
    r("/analysis_run/analysis_status", ["HUMAN_REVIEW_REQUIRED", "MECHANICS_SOLVED"]),
    r("/analysis_run/analysis_status", ["HUMAN_REVIEW_REQUIRED", "MECHANICS_SOLVED", "RULE_INPUTS_INCOMPLETE", "USER_RULE_CHECKED"]),
    { name: "source results/0/dimension = length", ops: [{ target: "source", pointer: "/results/0/dimension", value: "length" }] },
    r("/analysis_run/result_refs/0/hash_refs/0/value", "0".repeat(64)),
    r(`/analysis_run/hashes/${record.analysis_run.hashes.findIndex((hash: Json) => hash.payload_scope === "received_result")}/value`, "0".repeat(64)),
    r("/analysis_run/result_refs/0/result_ref/object_type", OTHER),
    r("/analysis_run/reproducibility/input_manifest_hashes/0/payload_ref/ref", "input-manifest:invented-other"),
    r("/analysis_run/reproducibility/input_manifest_refs/0/object_type", OTHER),
    m("/solver_basis/solver_mode", otherMode),
    m("/solver_basis/solver_build_ref", ""),
    m("/solver_basis/solver_name", ""),
    m("/model_basis/model_payload/project/name", "Invented other model name"),
    m("/model_basis/model_ref", OTHER),
    m("/solver_basis/solver_mode", ""),
    { name: "custody native_job_id = \" \"", ops: [{ target: "custody", pointer: "/native_job_id", value: " " }] },
    // Both sides lacking a solver member: the native check is stricter there.
    { name: "both sides solver build ref = \"\"", ops: [{ target: "manifest", pointer: "/solver_basis/solver_build_ref", value: "" }, { target: "record", pointer: "/analysis_run/solver_version/build_ref/ref", value: "" }] },
    { name: "both sides solver name = null", ops: [{ target: "source", pointer: "/producer/component_name", value: null }, { target: "manifest", pointer: "/solver_basis/solver_name", value: null }, { target: "record", pointer: "/analysis_run/solver_version/solver_name", value: null }] },
  ];
  for (const pointer of [...membersOf(record, "", ["/analysis_run"]), ...membersOf(record.analysis_run, "/analysis_run", ["/analysis_run/reproducibility"]), ...membersOf(record.analysis_run.reproducibility, "/analysis_run/reproducibility")]) changes.push(r(pointer, OTHER));
  record.analysis_run.hashes.forEach((hash: Json, index: number) => {
    for (const key of Object.keys(hash)) {
      // The record's own checksum value is re-sealed; changing it is no change.
      if (hash.payload_scope === "analysis_run_record" && key === "value") continue;
      changes.push(r(`/analysis_run/hashes/${index}/${key}`, key === "value" ? "0".repeat(64) : OTHER));
    }
  });
  for (const key of ["result_ref", "hash_refs"]) changes.push(r(`/analysis_run/result_refs/0/${key}`, OTHER));
  for (const pointer of [...membersOf(manifest, "", ["/model_basis", "/solver_basis"]), ...membersOf(manifest.model_basis, "/model_basis"), ...membersOf(manifest.solver_basis, "/solver_basis", ["/solver_basis/solver_mode"])]) changes.push(m(pointer, OTHER));
  // A targeted fault the member walk repeats is tried once.
  return changes.filter((change, index) => changes.findIndex((other) => other.name === change.name) === index);
}

/** The desktop's answer to `changes` applied in order to `session`: the code of the refusal its
 * real builder gives (the text before the first colon; an unnamed throw by its error name), or
 * null for an admission. `"conflict"` where one change's pointer no longer exists after another. */
async function desktopAnswer(session: Session, exact: boolean, changes: Change[]): Promise<string | null> {
  const changed = await changedSession(session, changes);
  if (changed === "conflict") return "conflict";
  const { record, evidence, result } = changed;
  custodyFault.blankJob = changes.some((change) => change.ops.some((op) => op.target === "custody"));
  try {
    const inputs = { model: session.model, result, analysisRun: record, inputManifest: evidence, purpose: "report" as const };
    if (exact) await admitExactReportSource(inputs);
    else await buildCurrentResultExport(inputs);
    return null;
  } catch (error) {
    const message = String((error as Error)?.message ?? error);
    const code = message.split(":")[0].trim();
    return /^[A-Z][A-Z0-9_-]+$/.test(code) ? code : (error as Error)?.name ?? "Error";
  } finally {
    custodyFault.blankJob = false;
  }
}

/** `session` with `changes` applied as the desktop would hold it: the source re-solved where
 * it changed, the manifest evidence rebuilt and the record re-bound where the manifest changed,
 * and the record re-sealed. */
async function changedSession(session: Session, changes: Change[]): Promise<{ record: Json; evidence: Json; result: MechanicsResult } | "conflict"> {
  const record = structuredClone(session.analysisRun);
  const evidence = structuredClone(session.inputManifest);
  let result = session.result;
  try {
    const sourceOps = changes.flatMap((change) => change.ops.filter((op) => op.target === "source"));
    if (sourceOps.length) {
      const source = JSON.parse(session.bytes);
      for (const op of sourceOps) setAt(source, op.pointer, op.value);
      try {
        result = (await solve(session.model, JSON.stringify(source), "invented-by-handle-refusal-job")).result;
      } catch (error) {
        // A source the session does not record (its record builder refuses it) is the original
        // record's beside the changed source: replayed without a record of its own.
        const message = String((error as Error)?.message ?? error);
        if (!/^[A-Z][A-Z0-9_-]+/.test(message)) throw error;
        (window as Json).__TAURI_INTERNALS__ = {};
        const transport = createSolveJobTransport(() => JSON.stringify(source), { jobIdPrefix: "invented-by-handle-refusal-job" });
        invokeMock.mockImplementation(transport.invoke);
        result = await runPreviewMechanics(session.model, "sparse_interactive");
      }
    }
    const manifestOps = changes.flatMap((change) => change.ops.filter((op) => op.target === "manifest"));
    for (const op of manifestOps) setAt(evidence.manifest, op.pointer, op.value);
    if (manifestOps.length) {
      // The evidence rebuilt for the changed manifest, and the record re-bound to it.
      evidence.manifest_sha256 = await canonicalSha256Hex(evidence.manifest);
      evidence.canonical_bytes = await canonicalJsonString(evidence.manifest);
      evidence.manifest_ref = { object_type: "InputManifest", ref: inputManifestRef(evidence.manifest.model_basis.model_ref, evidence.manifest_sha256) };
      const reproducibility = record.analysis_run.reproducibility;
      reproducibility.input_manifest_refs[0] = structuredClone(evidence.manifest_ref);
      reproducibility.input_manifest_hashes[0].payload_ref = structuredClone(evidence.manifest_ref);
      reproducibility.input_manifest_hashes[0].value = evidence.manifest_sha256;
    }
    for (const change of changes) for (const op of change.ops) if (op.target === "record") setAt(record, op.pointer, op.value);
  } catch (error) {
    if (String((error as Error).message).startsWith("NO_SUCH_MEMBER")) return "conflict";
    throw error;
  }
  // Re-sealed as the desktop would have it: the record's own checksum over its projection.
  const own = Array.isArray(record.analysis_run?.hashes) ? record.analysis_run.hashes.find((hash: Json) => hash?.payload_scope === "analysis_run_record") : undefined;
  if (own && typeof own === "object") {
    try { own.value = await canonicalSha256HexCheckedV1(analysisRecordProjection(record)); } catch { /* an unsealable record stays as changed */ }
  }
  return { record, evidence, result };
}

/** The desktop refusals vector for one run: every change alone; then one change per distinct
 * code, ordered by the desktop (inserted where its pair with each earlier one says it comes), and
 * every adjacent pair of that order; and the `extra` pairs. */
async function refusalEntries(run: string, session: Session, exact: boolean, extra: Array<[string, string]>) {
  const changes = catalogue(session);
  const byName = new Map(changes.map((change) => [change.name, change]));
  expect(byName.size).toBe(changes.length);
  const entries: JsonObject[] = [];
  const single = new Map<string, string | null>();
  // The render input with the identities every change moves masked: the record's own
  // checksum and the manifest's digest (in its reference too), and the sections' checksum.
  const ownChecksum = (record: Json) => record.analysis_run.hashes.find((hash: Json) => hash.payload_scope === "analysis_run_record")?.value as string;
  const masked = async (input: JsonObject, ids: string[]) => {
    const copy = structuredClone(input);
    for (const entry of copy.calculation_report?.report_section_refs ?? []) if (entry?.checksum) entry.checksum.value = "<sections>";
    let text = await canonicalJsonString(copy);
    for (const id of ids.filter(Boolean)) text = text.replaceAll(id, "<identity>");
    return text;
  };
  const baseIds = [ownChecksum(session.analysisRun), session.inputManifest.manifest_sha256];
  const baseInput = exact ? null : await masked(await reportInput(session), baseIds);
  for (const change of changes) {
    const code = await desktopAnswer(session, exact, [change]);
    single.set(change.name, code);
    const entry: JsonObject = { run, changes: [change.name], code };
    // On the plain run, whether a change the desktop admits reaches its render input
    // (`buildRenderableReportInput`): the web view's builder reads that member.
    if (baseInput !== null && code === null && !change.ops.some((op) => op.target === "custody")) {
      const changed = await changedSession(session, [change]);
      // A builder that throws on the changed member reads it too.
      if (changed !== "conflict") {
        try {
          const ids = [...baseIds, ownChecksum(changed.record), changed.evidence.manifest_sha256];
          entry.web_view_reads = await masked(await reportInput({ ...session, analysisRun: changed.record, inputManifest: changed.evidence, result: changed.result }), ids) !== await masked(await reportInput(session), ids);
        } catch {
          entry.web_view_reads = true;
        }
      }
    }
    entries.push(entry);
  }
  const representatives: string[] = [];
  const seen = new Set<string>();
  for (const change of changes) {
    const code = single.get(change.name)!;
    if (code === null || code === "conflict" || seen.has(code)) continue;
    seen.add(code);
    representatives.push(change.name);
  }
  // Insertion by the desktop's own order: `a` precedes `b` when their pair gives `a`'s code.
  const order: string[] = [];
  for (const name of representatives) {
    let at = order.length;
    for (let index = 0; index < order.length; index += 1) {
      const code = await desktopAnswer(session, exact, [byName.get(name)!, byName.get(order[index])!]);
      if (code === single.get(name)) { at = index; break; }
    }
    order.splice(at, 0, name);
  }
  const pairs: Array<[string, string]> = order.slice(1).map((name, index) => [order[index], name]);
  for (const pair of extra) if (!pairs.some(([a, b]) => (a === pair[0] && b === pair[1]) || (a === pair[1] && b === pair[0]))) pairs.push(pair);
  for (const [a, b] of pairs) entries.push({ run, changes: [a, b], code: await desktopAnswer(session, exact, [byName.get(a)!, byName.get(b)!]) });
  return { changes, entries, order: order.map((name) => single.get(name)) };
}

describe("report by handle vectors (DEL-08-01)", () => {
  it("writes the builders' output for the health lines, the rule-pack exclusions and the witnesses' run records, and the committed vectors are current", async () => {
    const outDir = process.env[WRITE];
    const files: Array<[string, JsonObject]> = [];

    const pair = nativeMechanicsReplayPair("sparse_interactive", { profile: "preview" });
    const plain = await solve(structuredClone(pair.model) as PreviewModel, pair.bytes, "invented-by-handle-health-job");
    const health = await reportInput(plain, healthView());
    const rows = health.result_rows as Json[];
    expect(rows.slice(plain.result.results.length).map((row) => row.row_id)).toEqual(healthView().cases.map((c) => `numerical-health:${c.caseId}`));
    files.push(["health_lines.json", vector("health_lines", "DEL-08-01 report by handle: the local-private render input the desktop's builder writes for a plain pressure-free (preview-physics-2) result with one numerical-health line per state after the source rows, the session it was built from, and the Current builder's result document's summary. Invented health lines; unit transport replay of committed producer bytes.", plain, health, await documentSummary(plain))]);

    const excluded = await excludedSession("invented-by-handle-exclusion-job");
    files.push(["rule_pack_exclusion.json", vector("rule_pack_exclusion", "DEL-08-01 report by handle: a run whose model references two rule packs the solve left out of the input manifest (one unresolved, one with a checksum mismatch), as the session records it, with its render input and the Current builder's result document's summary, whose diagnostics name each exclusion once after the source's. Invented rule packs; unit transport replay of committed producer bytes.", excluded, await reportInput(excluded), await documentSummary(excluded))]);

    const carried = { id: "invented-producer-diagnostic", code: RULE_PACK_REF_UNRESOLVED, severity: "warning" as const, message: "Invented producer diagnostic.", source: "invented", affected_refs: ["invented-pack-missing@1.0.0"] };
    const carriedSession = await excludedSession("invented-by-handle-carried-job", (source) => { source.diagnostics.push(carried); });
    const carriedSummary = await documentSummary(carriedSession);
    expect((carriedSummary.diagnostics as Json[]).length).toBe(carriedSession.result.diagnostics.length + 1);
    files.push(["rule_pack_exclusion_carried.json", vector("rule_pack_exclusion_carried", "DEL-08-01 report by handle: the rule_pack_exclusion run with an invented producer diagnostic that already names the unresolved reference, so the document adds a diagnostic for the checksum mismatch only. Invented rule packs and diagnostic; unit transport replay of committed producer bytes.", carriedSession, await reportInput(carriedSession), carriedSummary)]);

    const witnesses: JsonObject[] = [];
    const sessions: Array<[string, Session, string | null]> = [];
    for (const item of STANDING) {
      const session = await standingSession(item);
      const runRecordSha256 = await canonicalSha256Hex(session.analysisRun);
      expect(runRecordSha256, item.name).toBe(json(`${WITNESSES}/${item.name}.package.json`).run_record_sha256);
      sessions.push([item.name, session, runRecordSha256]);
    }
    // The pressure-free Timoshenko render request: its model is the text the job received, its
    // manifest the one it names; the derivative its admission binds identifies the record.
    const pf = json(PF_REQUEST);
    const pfSession = await solve(JSON.parse(pf.exact_intake_text) as PreviewModel, text(pf.raw_path), "invented-by-handle-pf-job", { active: [], excluded: [] }, JSON.parse(pf.input_manifest_text).solver_basis.settings);
    expect(await canonicalJsonString(pfSession.inputManifest.manifest)).toBe(await canonicalJsonString(JSON.parse(pf.input_manifest_text)));
    expect((await documentSummary(pfSession)).derivative_sha256).toBe(pf.input.pf_timoshenko.admission.derivative_sha256);
    sessions.push([pf.shape, pfSession, null]);
    for (const [shape, session, runRecordSha256] of sessions) {
      // The whole record but its row-scale `result_refs` (about 1.5 KB a row), with their count.
      const { result_refs: resultRefs, ...run } = session.analysisRun.analysis_run;
      witnesses.push({
        shape,
        run_record_sha256: runRecordSha256,
        result_refs_count: resultRefs.length,
        run_record_without_result_refs: { ...session.analysisRun, analysis_run: run }
      });
    }
    files.push(["witness_run_records.json", {
      schema_version: "1.0.0",
      generator: GENERATOR,
      description: "DEL-08-01 report by handle: for each report standing witness and the pressure-free Timoshenko render request, the run record the desktop builds for it, whole but for its result_refs (whose count is given): a standing witness's after the whole record's canonical SHA-256 was checked against its committed run_record_sha256 (run_record_sha256 here), the Timoshenko request's after its document's derivative hash was checked against the one its admission binds (run_record_sha256 null). Unit transport replay of committed producer bytes; job ids invented.",
      name: "witness_run_records",
      witnesses
    }]);

    // The desktop's refusals, on the plain run above and an exact run.
    const exactPair = nativeMechanicsReplayPair("sparse_interactive", { profile: "pressure" });
    const exactSession = await solve(structuredClone(exactPair.model) as PreviewModel, exactPair.bytes, "invented-by-handle-exact-job");
    const reviewed: Array<[string, string]> = [
      ["record /analysis_run/diagnostics/0/source_annotation/message = \"invented changed\"", "record /analysis_run/load_basis_refs = []"],
      ["record /analysis_run/diagnostics/0/source_annotation/message = \"invented changed\"", "record /analysis_run/professional_boundary/human_review_required = false"],
      ["record /analysis_run/diagnostics/0/source_annotation/message = \"invented changed\"", "record /analysis_run/run_id = \"run:other-invented-run\""],
    ];
    const aggregateBlankMode = (session: Session): [string, string] => [aggregateContradiction(session).name, "manifest /solver_basis/solver_mode = \"\""];
    const diagnosticBlankJob: [string, string] = ["record /analysis_run/diagnostics/0/source_annotation/message = \"invented changed\"", "custody native_job_id = \" \""];
    const plainRefusals = await refusalEntries("plain", plain, false, [...reviewed, aggregateBlankMode(plain)]);
    const exactRefusals = await refusalEntries("exact", exactSession, true, [...reviewed, aggregateBlankMode(exactSession), diagnosticBlankJob]);
    // The pressure-free Timoshenko render request's session (above), which takes the admission.
    const pfRefusals = await refusalEntries("pf_timoshenko", pfSession, true, [...reviewed, aggregateBlankMode(pfSession), diagnosticBlankJob]);
    const custody = (session: Session) => ({
      native_job_id: deliveredMechanicsResultJob(session.result),
      received_bytes_sha256: createHash("sha256").update(session.bytes).digest("hex"),
      solver_mode: "sparse_interactive"
    });
    const changes: Record<string, Op[]> = {};
    for (const change of [...plainRefusals.changes, ...exactRefusals.changes, ...pfRefusals.changes]) {
      // One name is one change on every run (its ops may name a run's own member index).
      if (changes[change.name]) expect(changes[change.name], change.name).toEqual(change.ops);
      changes[change.name] = change.ops;
    }
    files.push(["desktop_refusals.json", {
      schema_version: "1.0.0",
      generator: GENERATOR,
      description: "DEL-08-01 report by handle: the desktop's own answers to changed sessions. On a plain pressure-free run (the health_lines vector's session), an exact run (the pressure replay pair) and the pressure-free Timoshenko render request's run (both carried here whole), each named change (JSON-pointer operations on the record, the manifest, the source or the custody's job id) alone and chosen pairs of them, with the code the desktop's real builder gives (buildCurrentResultExport, purpose report, on the plain run; admitExactReportSource on the two runs that take the admission), the record re-sealed and, where the manifest changed, re-bound to its rebuilt evidence; null is an admission. Pairs: one change per distinct code ordered by the desktop's own pair answers, every adjacent pair of that order, and the five pairs the reviews reproduced. On the plain run, each admitted change states whether it reaches the desktop's render input (web_view_reads). Unit transport replay of committed producer bytes; invented changes.",
      name: "desktop_refusals",
      runs: [
        { run: "plain", session_vector: "health_lines", custody: custody(plain), order: plainRefusals.order },
        { run: "exact", model: exactSession.model, source_text: exactSession.bytes, input_manifest: exactSession.inputManifest.manifest, run_record: exactSession.analysisRun, custody: custody(exactSession), order: exactRefusals.order },
        { run: "pf_timoshenko", model: pfSession.model, source_text: pfSession.bytes, input_manifest: pfSession.inputManifest.manifest, run_record: pfSession.analysisRun, custody: custody(pfSession), order: pfRefusals.order }
      ],
      changes,
      entries: [...plainRefusals.entries, ...exactRefusals.entries, ...pfRefusals.entries]
    }]);

    for (const [name, value] of files) {
      const body = `${JSON.stringify(value)}\n`;
      if (outDir) {
        mkdirSync(outDir, { recursive: true });
        writeFileSync(resolve(outDir, name), body);
        continue;
      }
      expect(text(`${DIR}/${name}`) === body, `${DIR}/${name} is stale; regenerate it with ${WRITE}=<dir>`).toBe(true);
    }
  }, 600_000);
});
