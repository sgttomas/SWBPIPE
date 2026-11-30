// Rule R2 of the second round of pull request 639: a finding is attributed to a case by the engine's roles,
// from one table (`findingRoles.ts`). Family tests:
// (a) for every shape of every code in the table, a real finding produced by the engine (the operating
//     conditions preview, which runs the same judgement as the solve and the model checks) on a model built
//     for it, read in its roles and checked against the row, each identity read at its own role;
// (b) the engine's source: every diagnostic code `hydrostatic.rs`, `operating_conditions.rs` and its
//     `resolution.rs` emit is either in the table or in the list of codes said only to exist;
// (c) the reviewers' witnesses: another case using this case's id as its condition key; a temperature lookup
//     failing on a condition that states only a contents density, read in its final `temperature` role.
//     Invented data throughout.
import { cleanup, render, screen } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import type { Diagnostic, PreviewModel } from "../../types";
import { loadWasmEngine } from "../../services/wasmEngine/loadWasmEngine";
import { previewOperatingConditions } from "../../services/operatingConditionPreviewService";
import { runModelChecks, type ModelCheckRun } from "../diagnostics/modelChecks";
import { corpusBase } from "../../test-support/conditionSetCorpus";
import { FINDING_ROLES, SAID_ONLY_TO_EXIST, readFinding, type ReadFinding } from "./findingRoles";
import { caseFindings } from "./hydrostaticTest";
import { TestCaseNeeds } from "./HydrostaticTestControl";

const checks = vi.hoisted(() => ({ value: null as null | { modelCheckRun: ModelCheckRun | null; modelCheckBusy: boolean; handleRunModelChecks: () => Promise<void> } }));
vi.mock("../workspace/WorkspaceSessionContext", () => ({ useOptionalModelChecks: () => checks.value }));

const root = resolve(__dirname, "../../../../../");
const read = (file: string) => readFileSync(resolve(root, file), "utf8");
const FIXTURE = JSON.parse(read("fixtures/reference_system/reference_system.json")) as PreviewModel;
const FOUR_SPAN = () => (JSON.parse(read("fixtures/hydrostatic_test/four_span_reader_models.json")) as { models: { journey: PreviewModel } }).models.journey;
const HYD = "load:RS-HYD";
type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any
const caseOf = (model: PreviewModel, id: string) => model.load_cases.find((item) => item.id === id) as Json;
const PROVENANCE = "invented review input";

beforeAll(async () => { await loadWasmEngine(); });
afterEach(() => { cleanup(); checks.value = null; });

const exact = () => structuredClone(FIXTURE);
/** The pressure-free corpus document, every pipe naming its set. */
const pressureFree = () => { const model = corpusBase("s3a_07") as Json; for (const pipe of model.pipe_segments) pipe.condition_set_ref = "cs:a"; return model as PreviewModel; };
const generatedOf = (model: PreviewModel) => (caseOf(model, HYD).primitive_loads as Json[]).filter((load) => String(load.id).startsWith("load:self-weight:"));

/** For each code and shape (by index in its row): a model on which the engine emits it. */
const BUILDERS: Array<[code: string, shape: number, build: () => PreviewModel]> = [
  ["LOAD_CASE_TEST_CONDITION_PRESSURE_FREE", 0, () => { const model = pressureFree(); caseOf(model, "SUS").test_condition = { kind: "hydrostatic", held_supports: "none" }; return model; }],
  ["LOAD_CASE_TEST_PRESSURE_REGION_REQUIRED", 0, () => { const model = exact(); caseOf(model, HYD).pressure_regions = []; return model; }],
  ["LOAD_CASE_TEST_HELD_SUPPORT_UNFORMED", 0, () => { const model = exact() as Json; model.supports.find((item: Json) => item.id === "support:RS-CE1").node = "node:RS-NOWHERE"; return model; }],
  ["LOAD_CASE_TEST_HELD_SUPPORT_UNFORMED", 1, () => { const model = exact() as Json; model.supports.find((item: Json) => item.id === "support:RS-CE1").restraints = ["UZ", "UX"]; return model; }],
  ["LOAD_CASE_TEST_HELD_SUPPORT_DUPLICATE", 0, () => { const model = exact() as Json; model.supports.push({ ...structuredClone(model.supports.find((item: Json) => item.id === "support:RS-VS1")), id: "support:RS-VS1-DUP" }); return model; }],
  ["LOAD_CASE_TEST_HELD_SUPPORT_RESTRAINED", 0, () => { const model = exact() as Json; model.supports.push({ id: "support:RS-EXTRA", family: "vertical_support", node: "node:RS-120", restraints: ["UZ"], provenance: PROVENANCE }); return model; }],
  ["LOAD_CASE_TEST_HELD_SUPPORT_MOTION", 0, () => {
    const model = exact();
    caseOf(model, HYD).primitive_loads.push({ id: "load:RS-HYD-MOVE", category: "imposed_displacement", dimension: "displacement", direction: "UZ", magnitude: { value: 0.001, unit: "m" }, target: { type: "support", support: "support:RS-CE1", dof: "UZ" }, provenance: PROVENANCE });
    return model;
  }],
  ["LOAD_CASE_TEST_CONTENTS_UNSELECTED", 0, () => { const model = exact(); delete caseOf(model, HYD).condition_use; return model; }],
  ["LOAD_CASE_TEST_CONTENTS_SELF_WEIGHT_INVALID", 0, () => { const model = exact(); generatedOf(model)[0].id += ":extra"; return model; }],
  ["LOAD_CASE_TEST_SELF_WEIGHT_MISSING", 0, () => {
    const model = exact(); const hyd = caseOf(model, HYD); const generated = generatedOf(model).map((load) => load.id);
    hyd.primitive_loads = hyd.primitive_loads.filter((load: Json) => !generated.includes(load.id));
    hyd.analysis_state.load_sources = hyd.analysis_state.load_sources.filter((source: Json) => !generated.includes(source.source_ref));
    return model;
  }],
  ["OPERATING_CONDITION_SET_MISSING", 0, () => { const model = exact() as Json; delete model.pipe_segments.find((pipe: Json) => pipe.id === "pipe:RS-P010").condition_set_ref; return model; }],
  ["OPERATING_CONDITION_KEY_MISSING", 0, () => { const model = exact(); caseOf(model, HYD).condition_use = { contents_density: "RS-NO-SUCH-KEY" }; return model; }],
  ["OPERATING_CONDITION_VALUE_MISSING", 0, () => { const model = exact() as Json; delete model.condition_sets[0].conditions[0].contents_density; return model; }],
  ["OPERATING_CONDITION_INSTALLATION_TEMPERATURE_MISSING", 0, () => { const model = pressureFree() as Json; delete model.condition_sets[0].installation_temperature; caseOf(model, "SUS").condition_use = { temperature: "OPE1" }; return model; }],
  ["OPERATING_CONDITION_SET_UNRESOLVED", 0, () => { const model = pressureFree() as Json; model.pipe_segments[0].condition_set_ref = "cs:none"; return model; }],
  ["COMBINATION_HYDROSTATIC_TEST_WITHHELD", 0, () => { const model = exact() as Json; model.combinations = [...(model.combinations ?? []), { id: "combination:RS-WITH-HYD", label: "invented", basis: "mechanics", terms: [{ load_case: HYD, factor: 1 }], provenance: PROVENANCE }]; return model; }],
  ["LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED", 0, () => { const model = exact(); caseOf(model, "load:RS-SUS").condition_use = { temperature: "RS-HYD-TEST" }; return model; }],
  ["LOAD_CASE_CONDITION_USE_EMPTY", 0, () => { const model = pressureFree(); caseOf(model, "SUS").condition_use = {}; return model; }],
  ["LOAD_CASE_CONDITION_PRESSURE_WITHOUT_PRESSURE_CONTRACT", 0, () => { const model = pressureFree(); caseOf(model, "SUS").condition_use = { pressure: "OPE1" }; return model; }],
  ["LOAD_CASE_CONDITION_CONTENTS_UNSUPPORTED", 0, () => { const model = pressureFree(); caseOf(model, "SUS").condition_use = { contents_density: "OPE1" }; return model; }],
  ["LOAD_CASE_CONDITION_TEMPERATURE_CONFLICT", 0, () => {
    const model = pressureFree(); const sus = caseOf(model, "SUS");
    sus.condition_use = { temperature: "OPE1" };
    sus.primitive_loads = [{ id: "load:SUS-T", category: "thermal", dimension: "temperature_change", direction: "global_z", magnitude: { value: 10, unit: "K" }, target: { type: "element", pipe: "P1" }, provenance: PROVENANCE }];
    return model;
  }],
  ["LOAD_CASE_CONDITION_WIND_INPUT_MISSING", 0, () => { const model = pressureFree(); const sus = caseOf(model, "SUS"); sus.condition_use = { wind_exposure: true }; delete sus.equivalent_static; return model; }]
];

/** Shapes not built here, each with why: each is read by the same table, and the engine's own tests reach it. */
const UNBUILT: Array<[key: string, why: string]> = [
  ["LOAD_CASE_TEST_HELD_SUPPORT_MOTION#1", "boundary or base motion of a held support in the case's analysis state (H:364-366)"],
  ["LOAD_CASE_TEST_CONTENTS_SELF_WEIGHT_INVALID#1", "a pipe whose weight with the contents cannot be formed (H:476-478)"],
  ["LOAD_CASE_CONDITION_WIND_EXPOSURE_CONFLICT#0", "a wind input that also authors its exposed pipes or spans (R:222-224)"]
];

/** The references a read finding gives, rebuilt from the identity read at each role of its shape, in order. */
function refsOf(read: ReadFinding): string[] {
  const refs: string[] = [];
  let support = 0;
  for (const role of read.shape.roles) {
    if (typeof role === "object") { refs.push(read.member!); continue; }
    switch (role) {
      case "case": refs.push(read.case!); break;
      case "cases": refs.push(...read.cases); break;
      case "combination": refs.push(read.combination!); break;
      case "support": refs.push(read.supports[support++]); break;
      case "supports": refs.push(...read.supports.slice(support)); support = read.supports.length; break;
      case "node": case "absentNode": refs.push(read.node!); break;
      case "pipe": refs.push(read.pipe!); break;
      case "set": case "absentSet": refs.push(read.set!); break;
      case "key": refs.push(read.key!); break;
      case "load": refs.push(read.load!); break;
    }
  }
  return refs;
}

describe("rule R2 (a): every shape of every code in the table, from the engine itself", () => {
  it("lists a builder for every shape of every code in the table, but those named here with why", () => {
    const built = new Set(BUILDERS.map(([code, shape]) => `${code}#${shape}`));
    const unbuilt = Object.values(FINDING_ROLES).flatMap((row) => row.shapes.map((_, index) => `${row.code}#${index}`)).filter((key) => !built.has(key));
    expect(unbuilt).toEqual(UNBUILT.map(([key]) => key));
  });
  it.each(BUILDERS)("%s (shape %i) is read in the roles its row gives, each identity at its own role", async (code, shape, build) => {
    const model = build();
    const preview = await previewOperatingConditions(model);
    const found = (preview.diagnostics ?? []).filter((item) => item.code === code) as Diagnostic[];
    expect(found.length, `${code}: ${JSON.stringify(preview.diagnostics?.map((item) => [item.code, item.affected_refs]))}`).toBeGreaterThan(0);
    for (const finding of found) {
      const roles = readFinding(finding, model);
      expect(roles, `${code} ${JSON.stringify(finding.affected_refs)}`).not.toBeNull();
      expect(FINDING_ROLES[code].shapes.indexOf(roles!.shape)).toBe(shape);
      expect(refsOf(roles!)).toEqual(finding.affected_refs);
    }
  }, 60000);
});

describe("rule R2 (b): the engine's source", () => {
  it("emits no code that is neither in the table nor said only to exist", () => {
    const sources = ["core/product_physics/src/hydrostatic.rs", "core/product_physics/src/operating_conditions.rs", "core/product_physics/src/operating_conditions/resolution.rs"];
    const emitted = new Set<string>();
    for (const file of sources) {
      const text = read(file).split(/#\[cfg\(test\)\]\s*mod tests/)[0];
      for (const match of text.matchAll(/"([A-Z][A-Z0-9]*(?:_[A-Z0-9]+)+)"/g)) emitted.add(match[1]);
      // Codes emitted through the shared finding constructors.
      if (/Finding::empty_id\(/.test(text)) emitted.add("EMPTY_ID");
      if (/Finding::duplicate_id\(/.test(text)) emitted.add("DUPLICATE_ID");
    }
    expect(emitted.size).toBeGreaterThan(25);
    const unread = [...emitted].filter((code) => !Object.hasOwn(FINDING_ROLES, code) && !Object.hasOwn(SAID_ONLY_TO_EXIST, code));
    expect(unread).toEqual([]);
    // And the table names no code the engine does not emit.
    expect([...Object.keys(FINDING_ROLES), ...Object.keys(SAID_ONLY_TO_EXIST)].filter((code) => !emitted.has(code))).toEqual([]);
  });
});

describe("rule R2 (c): the reviewers' witnesses", () => {
  it("does not read another case's finding as this case's when that case uses this case's id as its condition key", async () => {
    const model = FOUR_SPAN() as Json;
    const a = model.load_cases[0], b = structuredClone(a);
    b.id = "Gauge / Δ:2"; b.label = "Gauge"; b.condition_use.contents_density = a.id; b.primitive_loads = []; b.test_condition.held_supports = "none";
    model.load_cases.push(b);
    const run = await runModelChecks(model);
    expect(run.solve.kind).toBe("checked");
    const findings = run.findings.map((item) => item.diagnostic);
    const witness = findings.find((item) => item.code === "LOAD_CASE_TEST_SELF_WEIGHT_MISSING" && item.affected_refs?.[0] === b.id);
    expect(witness?.affected_refs).toEqual([b.id, a.id]);
    expect(caseFindings(findings, a.id, model).named).not.toContain(witness);
    expect(caseFindings(findings, a.id, model).unread).not.toContain(witness);
    expect(caseFindings(findings, b.id, model).named).toContain(witness);
    checks.value = { modelCheckRun: run, modelCheckBusy: false, handleRunModelChecks: async () => undefined };
    render(<TestCaseNeeds model={model} caseId={a.id} />);
    expect(screen.queryAllByTestId("load-hydrostatic-test-finding").map((item) => item.getAttribute("data-code"))).not.toContain("LOAD_CASE_TEST_SELF_WEIGHT_MISSING");
  }, 120000);

  it("reads a failed temperature lookup on a condition that states only a contents density in its temperature role, as the case's", async () => {
    const model = pressureFree() as Json;
    model.components = [];
    model.condition_sets[0].conditions.push({ key: "C_ONLY_DENSITY", contents_density: { value: 1000, unit: "kg/m^3" } });
    caseOf(model, "SUS").condition_use = { temperature: "C_ONLY_DENSITY" };
    const run = await runModelChecks(model);
    const findings = run.findings.map((item) => item.diagnostic);
    const missing = findings.filter((item) => item.code === "OPERATING_CONDITION_VALUE_MISSING");
    expect(missing.length).toBeGreaterThan(0);
    for (const item of missing) {
      expect(item.affected_refs?.at(-1)).toBe("temperature");
      const read = readFinding(item, model);
      expect(read?.member).toBe("temperature");
      expect(read?.case).toBe("SUS");
      expect(refsOf(read!)).toEqual(item.affected_refs);
    }
    expect(caseFindings(findings, "SUS", model).named).toEqual(expect.arrayContaining(missing));
    checks.value = { modelCheckRun: run, modelCheckBusy: false, handleRunModelChecks: async () => undefined };
    render(<TestCaseNeeds model={model} caseId="SUS" />);
    expect(screen.getAllByTestId("load-hydrostatic-test-finding").filter((item) => item.getAttribute("data-code") === "OPERATING_CONDITION_VALUE_MISSING").map((item) => item.textContent))
      .toEqual(missing.map((item) => `${item.code}: ${item.message}`));
  }, 120000);
});
