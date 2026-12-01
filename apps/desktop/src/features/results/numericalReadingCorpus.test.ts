// DEL-07-05 REQ-023: a reading made without a model (a reopened or recorded run) raises findings of
// itself that are the reading's, not the result's. Which ones is held here, not by a list in the rule:
// every committed result document on the ordinary routes (`fixtures/results/numerical_reading_corpus.json`)
// is read through the actual reader (the wasm build) with its model and without, and, where a recorded
// table reads it, under that table without a model as a recorded run is reopened; the findings the
// reading without a model raises beyond the reading with its model are exactly
// `READING_WITHOUT_MODEL_FINDINGS`. A third finding appearing there fails this test. The native twin is
// `core/model_operations/operation_applier/tests/numerical_reading_corpus.rs`.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import type { MechanicsResult, PreviewModel } from "../../types";
import { RECORDED_PRE_RT_A4_TABLES } from "../../services/recordedPreRtA4";
import { READING_WITHOUT_MODEL_FINDINGS } from "./numericalHealth";
import { loadedWasmEngine } from "../../services/wasmEngine/loadWasmEngine";
import { readerDispatch, recordedReaderDispatch, rememberReceivedText } from "./resultReader";
import { numericalResultStanding, recordedResultStanding } from "./resultStanding";

const ROOT = resolve(__dirname, "../../../../..");
type Entry = { result: string; contract: string; model: { path: string; pointer: string } | null; set?: Record<string, unknown> };
const CORPUS = JSON.parse(readFileSync(resolve(ROOT, "fixtures/results/numerical_reading_corpus.json"), "utf8")) as { documents: Entry[]; recorded_bindings: { id: string; sha256: string }[] };
const ORDINARY = new Set(["preview-physics-2", "preview-physics-timoshenko-1", "pressure-3"]);

function pointer(value: unknown, path: string): unknown {
  return path === "" ? value : path.slice(1).split("/").reduce((at, token) => (at as Record<string, unknown>)[token.replace(/~1/g, "/").replace(/~0/g, "~")], value);
}
/** The document as the reader reads it from its committed text. */
function document(path: string): MechanicsResult {
  const text = readFileSync(resolve(ROOT, path), "utf8");
  const result = JSON.parse(text) as MechanicsResult;
  rememberReceivedText(result, text);
  return result;
}
/** Its model: the committed one with the members its `set` names, or one naming exactly its own load cases. */
function corpusModel(entry: Entry, result: MechanicsResult): PreviewModel {
  if (entry.model) return { ...pointer(JSON.parse(readFileSync(resolve(ROOT, entry.model.path), "utf8")), entry.model.pointer) as object, ...entry.set } as PreviewModel;
  return { load_cases: (result.numerical_quality?.cases ?? []).map((c) => ({ id: c.basis_ref.ref_id })) } as unknown as PreviewModel;
}
const beyond = (without: readonly string[], withModel: readonly string[]) => [...new Set(without.filter((f) => !withModel.includes(f)))].sort();
const EXPECTED = ["NUMERICAL_CASE_COVERAGE_INCOMPLETE", "REQUESTED_NUMERICAL_BASIS_UNAVAILABLE"];

/** Every committed result envelope on an ordinary route under the roots the corpus covers. */
function committedOrdinaryEnvelopes(): string[] {
  const found: string[] = [];
  const visit = (relative: string) => {
    for (const entry of readdirSync(resolve(ROOT, relative), { withFileTypes: true })) {
      const path = `${relative}/${entry.name}`;
      if (entry.isDirectory()) { visit(path); continue; }
      if (!entry.name.endsWith(".json") || statSync(resolve(ROOT, path)).size > 60_000_000) continue;
      let value: unknown;
      try { value = JSON.parse(readFileSync(resolve(ROOT, path), "utf8")); } catch { continue; }
      const d = value as Record<string, any>; // eslint-disable-line @typescript-eslint/no-explicit-any
      if (!d || typeof d !== "object" || Array.isArray(d)) continue;
      const cases = d.numerical_quality?.cases;
      if (!Array.isArray(cases) || cases.length === 0 || !Array.isArray(d.results) || d.results.length === 0 || !("status" in d || "analysis_status" in d)) continue;
      if (ORDINARY.has(String(d.producer?.semantic_contract_id ?? "").split("/").pop() ?? "")) found.push(path);
    }
  };
  visit("fixtures");
  visit("core/reporting/result_export/tests/fixtures");
  return found.sort();
}

describe("the findings a reading without a model raises of itself", () => {
  it("the rule subtracts exactly the two this test holds", () => {
    expect([...READING_WITHOUT_MODEL_FINDINGS].sort()).toEqual(EXPECTED);
  });

  it("the corpus names every committed result document on the ordinary routes, and the recorded tables of those routes", () => {
    expect(CORPUS.documents.map((entry) => entry.result).sort()).toEqual(committedOrdinaryEnvelopes());
    const ordinaryTables = RECORDED_PRE_RT_A4_TABLES.filter((table) => ORDINARY.has(table.id.split("/").pop()!)).map(({ id, sha256 }) => ({ id, sha256 }));
    expect(CORPUS.recorded_bindings).toEqual(ordinaryTables);
  });

  it("reads the recorded runs' documents under their recorded tables", () => {
    const read = CORPUS.documents.filter((entry) => {
      const result = document(entry.result);
      return CORPUS.recorded_bindings.some((b) => b.id === result.producer?.semantic_contract_id && recordedReaderDispatch(result, b).ok);
    }).map((entry) => entry.result);
    expect(read.filter((path) => path.startsWith("fixtures/persistence/recorded_pre_rt_")).length).toBeGreaterThan(0);
  });

  it.each(CORPUS.documents)("$result", (entry) => {
    const result = document(entry.result);
    const model = corpusModel(entry, result);
    expect(["preview_physics", "pressure"]).toContain(readerDispatch(result).route);
    const withModel = numericalResultStanding(result, model).findings;
    const without = numericalResultStanding(result).findings;
    expect(beyond(without, withModel), JSON.stringify({ withModel, without })).toEqual(EXPECTED);
    // As a recorded run is reopened: under each recorded table that reads it, without a model.
    for (const binding of CORPUS.recorded_bindings.filter((b) => b.id === result.producer?.semantic_contract_id)) {
      if (!recordedReaderDispatch(result, binding).ok) continue;
      const recordedWith = recordedResultStanding(result, binding, model).findings;
      const recordedWithout = recordedResultStanding(result, binding).findings;
      expect(beyond(recordedWithout, recordedWith), JSON.stringify({ binding, recordedWith, recordedWithout })).toEqual(EXPECTED);
    }
  });
});

/** The given documents of REQ-023, built as the native twin builds them (`given_documents`): the
 * committed demo result altered in one way each. */
function givenDocuments(): [string, MechanicsResult][] {
  const demo = () => JSON.parse(readFileSync(resolve(ROOT, "fixtures/product_preview/invented_demo_result_preview_physics_1_sparse.json"), "utf8")) as MechanicsResult;
  const c1 = demo(); c1.numerical_quality!.status = "sensitive";
  const c2 = demo(); for (const c of c2.numerical_quality!.cases) (c as { evidence_refs: string[] }).evidence_refs = ["diagnostic:absent"];
  const m = demo(); (m.numerical_quality!.cases[0] as { evidence_refs: string[] }).evidence_refs = ["diagnostic:absent"];
  return [["C1", c1], ["C2", c2], ["M", m]];
}

describe("the wasm build against the native reader (form A's parity)", () => {
  type Reading = { document: string; eligible: boolean; findings: string[]; health: unknown };
  const PARITY = JSON.parse(readFileSync(resolve(ROOT, "fixtures/results/numerical_health_parity.json"), "utf8")) as { documents: Reading[] };
  const demoModel = JSON.parse(readFileSync(resolve(ROOT, "fixtures/product_preview/invented_demo_model.json"), "utf8")) as PreviewModel;
  const given = new Map(givenDocuments());

  it("covers every corpus document and the three given ones, in order", () => {
    expect(PARITY.documents.map((d) => d.document)).toEqual([...CORPUS.documents.map((e) => e.result), "C1", "C2", "M"]);
  });

  it.each(PARITY.documents)("$document: the same findings and the same projection, each case's record flag included", (reading) => {
    const entry = CORPUS.documents.find((e) => e.result === reading.document);
    // The text the reader reads: the committed document's own, or the given document written out.
    const text = entry ? readFileSync(resolve(ROOT, entry.result), "utf8") : JSON.stringify(given.get(reading.document)!);
    const result = JSON.parse(text) as MechanicsResult;
    rememberReceivedText(result, text);
    const model = entry ? corpusModel(entry, result) : demoModel;
    const standing = numericalResultStanding(result, model);
    expect({ eligible: standing.eligible, findings: standing.findings }).toEqual({ eligible: reading.eligible, findings: reading.findings });
    expect(JSON.parse(loadedWasmEngine()!.numericalHealthJson(text, JSON.stringify(standing.findings)))).toEqual(reading.health);
  });
});

/** The committed pressure-source result documents (`*.raw.json` under the pressure-source fixtures), each
 * with the request it was solved from (`<name>.request.json` beside it). */
function pressureSourceDocuments(): { path: string; request: string }[] {
  return ["fixtures/product_preview/pressure_source/physics_source", "fixtures/product_preview/pressure_source/load_reference_source"].flatMap((dir) =>
    readdirSync(resolve(ROOT, dir)).filter((name) => name.endsWith(".raw.json")).sort().map((name) => ({ path: `${dir}/${name}`, request: `${dir}/${name.split("-")[0]}.request.json` })));
}

describe("REQ-023, the reading-own findings off the ordinary routes: the reader raises neither on the pressure-source route", () => {
  // The argument and the browser's flag are set for every reopened run whatever its route; on the
  // pressure-source route they set nothing aside, because the reader raises neither finding there (it
  // raises them only in its ordinary checks). A finding added there later fails this test. The native twin
  // is result_summary_tests.rs `pressure_source_route`.
  it("finds the 24 committed pressure-source documents", () => {
    expect(pressureSourceDocuments()).toHaveLength(24);
  });
  it.each(pressureSourceDocuments())("$path, read with the model it was solved from and without one", ({ path, request }) => {
    const result = document(path);
    expect(result.producer?.semantic_contract_id).toMatch(/pressure-source-1$/u);
    const model = (JSON.parse(readFileSync(resolve(ROOT, request), "utf8")) as { model: PreviewModel }).model;
    for (const reading of [numericalResultStanding(result, model), numericalResultStanding(result)]) {
      expect(reading.findings.filter((f) => READING_WITHOUT_MODEL_FINDINGS.includes(f as never))).toEqual([]);
    }
    expect(readerDispatch(result).route).toBe("pressure_source");
  });
});
