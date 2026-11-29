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
 *   `timoshenkoReportAnyStanding.app.test.tsx`), the members of its run record the result
 *   document's base reads. A standing witness's record built here is shown to be the witness's by
 *   its committed canonical SHA-256 (`<name>.package.json`, `run_record_sha256`); the Timoshenko
 *   request commits no record hash, so its record is shown to be the request's by the derivative
 *   hash its admission binds, which the record's run hashes enter.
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
import type { MechanicsResult, PreviewModel, RulePackReference } from "../../types";
import { createSolveJobTransport, nativeMechanicsReplayPair } from "../../test/nativeMechanicsReplay";
import { hex, inventedEnvelope, inventedReference } from "../../test/inventedRulePacks";
import { buildAnalysisRunPreview, resetSessionResultCustodyForTests, runPreviewMechanics } from "../../services/previewService";
import { buildCurrentSessionInputManifest } from "../../services/inputManifestService";
import { resolveModelRulePacks } from "../../services/modelRulePackResolution";
import { RULE_PACK_REF_UNRESOLVED } from "../../services/rulePackRefDiagnostics";
import { canonicalJsonString, canonicalSha256Hex } from "../../services/hashService";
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
      const run = session.analysisRun.analysis_run;
      witnesses.push({
        shape,
        run_record_sha256: runRecordSha256,
        analysis_run: {
          run_id: run.run_id,
          diagnostics: run.diagnostics,
          load_basis_refs: run.load_basis_refs,
          hashes: run.hashes,
          analysis_status: run.analysis_status,
          professional_boundary: run.professional_boundary,
          reproducibility: { input_manifest_refs: run.reproducibility.input_manifest_refs, input_manifest_hashes: run.reproducibility.input_manifest_hashes }
        }
      });
    }
    files.push(["witness_run_records.json", {
      schema_version: "1.0.0",
      generator: GENERATOR,
      description: "DEL-08-01 report by handle: for each report standing witness and the pressure-free Timoshenko render request, the members of the run record the desktop builds for it that the result document's base reads (and the input manifest it names): a standing witness's after the whole record's canonical SHA-256 was checked against its committed run_record_sha256 (run_record_sha256 here), the Timoshenko request's after its document's derivative hash was checked against the one its admission binds (run_record_sha256 null). Unit transport replay of committed producer bytes; job ids invented.",
      name: "witness_run_records",
      witnesses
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
  }, 180_000);
});
