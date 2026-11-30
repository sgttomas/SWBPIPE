// Rules R3, R4 and R5 of the second round of pull request 639, on what a case holds (`replacementText`, the
// self-weight guidance and the planner's existing-case words). Invented data throughout.
// - R3: the desktop keeps no copy of the engine's rule for a case's own generated weight. Every load of the
//   case is named; a load carrying the plan's provenance is named as that, and where the model checks name
//   one, the words say so beside it.
// - R4: no instruction to enter something again unless the control it names offers that input for that case
//   on that document: for every member, on both kinds of document, for a test case and an ordinary one, the
//   words name a control exactly when that control, mounted for a new case of that kind, offers the input.
// - R5: every sentence about a stored value is total over what can be stored.
import { cleanup, render, screen, within } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import type { PreviewModel } from "../../types";
import { loadWasmEngine } from "../../services/wasmEngine/loadWasmEngine";
import { computeModelHash } from "../../services/hashService";
import { generateSelfWeightPlan } from "../../services/selfWeightPlanService";
import { runModelChecks } from "../diagnostics/modelChecks";
import { corpusBase } from "../../test-support/conditionSetCorpus";
import { ConditionUseControl } from "../condition-sets/ConditionUseControl";
import { PressureRegionsEditor } from "../pressure-authoring/PressureAuthoringPanel";
import { ModelDataAnnotations } from "../model-data/ModelDataAnnotations";
import { SelfWeightPlanPanel } from "../self-weight-authoring/SelfWeightPlanPanel";
import { editorFieldOptions } from "../model-tree/PropertyInspector";
import { HydrostaticTestControl } from "./HydrostaticTestControl";
import { LoadReferenceStateInputs } from "./LoadReferenceStateInputs";
import { LoadCaseManagerPanel } from "./LoadCaseManagerPanel";
import { HOLDING_MEMBERS, replacementText } from "./hydrostaticTest";
import { inputFor, newCaseKind } from "./caseInputs";

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any
const root = resolve(__dirname, "../../../../../");
const read = (file: string) => readFileSync(resolve(root, file), "utf8");
const FIXTURE = JSON.parse(read("fixtures/reference_system/reference_system.json")) as PreviewModel;
const SCHEMA = JSON.parse(read("schemas/model.schema.yaml")) as { $defs: { LoadCase: { properties: Record<string, unknown>; required: string[] } } };
const FOUR_SPAN = () => (JSON.parse(read("fixtures/hydrostatic_test/four_span_reader_models.json")) as { models: { journey: PreviewModel } }).models.journey;
const HYD = "load:RS-HYD";
const caseOf = (model: PreviewModel, id: string) => model.load_cases.find((item) => item.id === id) as Json;
const PROVENANCE = "invented review input";

beforeAll(async () => { await loadWasmEngine(); });
afterEach(cleanup);

describe("rule R3: every load is named, and whether one is the case's own weight is the model checks' to say", () => {
  const loadIds = (model: PreviewModel, id: string) => (caseOf(model, id).primitive_loads as Json[]).map((load) => String(load.id));

  it("names a weight load whose id runs on past the plan's (\":extra\"), and what the model checks say of it", async () => {
    const model = FOUR_SPAN() as Json;
    const own = model.load_cases[0];
    own.primitive_loads[0].id += ":extra";
    const run = await runModelChecks(model);
    const findings = run.findings.map((item) => item.diagnostic);
    const extra = own.primitive_loads[0].id;
    expect(findings.some((item) => item.code === "LOAD_CASE_TEST_CONTENTS_SELF_WEIGHT_INVALID" && item.affected_refs?.includes(extra))).toBe(true);
    const words = replacementText(model, own.id, findings);
    expect(words).toContain(`${extra} (the model checks name it: LOAD_CASE_TEST_CONTENTS_SELF_WEIGHT_INVALID)`);
    for (const id of loadIds(model, own.id)) expect(words).toContain(id);
  }, 120000);

  it("names the planner's own weight for a case whose id has non-ASCII characters", async () => {
    const model = FOUR_SPAN() as Json;
    const newId = "case:Δ/β";
    const plan = await generateSelfWeightPlan(model, { case_id: newId, label: "Second fill", pipe_refs: [model.pipe_segments[0].id], gravity: { value: -9.80665, unit: "m/s^2", axis: "global_z" }, provenance: PROVENANCE, source_model_hash: (await computeModelHash(model))!.value });
    expect(plan.status).toBe("ready");
    const generated = JSON.parse(plan.plan!.changes[1].after);
    model.load_cases.push({ id: newId, label: "Second fill", kind: "primitive_user_load", status: "draft", provenance: PROVENANCE, primitive_loads: [generated] });
    const words = replacementText(model, newId);
    expect(words).toContain(`its 1 load ${generated.id}, which carries the self-weight plan's provenance: the plan generates the new case's own weight, and this is not copied`);
  }, 120000);

  it("names a weight load whose target differs from its id's pipe, and what the model checks say of it", async () => {
    const model = structuredClone(FIXTURE) as Json;
    const load = caseOf(model, HYD).primitive_loads[0];
    load.target = { type: "element", pipe: "pipe:RS-P050" };
    const run = await runModelChecks(model);
    const findings = run.findings.map((item) => item.diagnostic);
    expect(findings.some((item) => item.code === "LOAD_CASE_TEST_CONTENTS_SELF_WEIGHT_INVALID" && item.affected_refs?.includes(load.id))).toBe(true);
    const words = replacementText(model, HYD, findings);
    expect(words).toContain(`${load.id} (the model checks name it: LOAD_CASE_TEST_CONTENTS_SELF_WEIGHT_INVALID)`);
  }, 120000);

  it("names every load id of every case of both reference models", () => {
    for (const model of [structuredClone(FIXTURE), FOUR_SPAN(), corpusBase("s3a_07")]) {
      for (const loadCase of model.load_cases) {
        const words = replacementText(model, loadCase.id);
        for (const id of loadIds(model, loadCase.id)) expect(words, `${loadCase.id} ${id}`).toContain(id);
      }
    }
  });
});

// ------------------------------------------------------------------ R4

const MEMBERS_OFFERED_BY_MOUNT = async (model: PreviewModel, fresh: string, old: string): Promise<Record<string, boolean>> => {
  const selection = { type: "load" as const, id: fresh };
  const loadCase = caseOf(model, fresh);
  const props = { model, selection, onQueueIntent: () => undefined };
  const offered: Record<string, boolean> = {};
  let view = render(<ConditionUseControl {...props} loadCase={loadCase} />);
  offered["condition_use.temperature"] = screen.queryByTestId("load-condition-use-temperature") !== null;
  offered["condition_use.added_weight"] = screen.queryByTestId("load-condition-use-added-weight") !== null;
  offered["condition_use.wind_exposure"] = screen.queryByTestId("load-condition-use-wind-exposure") !== null;
  offered["condition_use.contents_density"] = screen.queryByTestId("load-condition-use-contents") !== null;
  offered["condition_use.pressure"] = screen.queryByLabelText(/pressure condition key/i) !== null;
  view.unmount();
  view = render(<HydrostaticTestControl {...props} loadCase={loadCase} />);
  offered.test_condition = screen.queryByTestId("load-hydrostatic-test-mark") !== null;
  view.unmount();
  view = render(<PressureRegionsEditor {...props} loadCase={loadCase} />);
  const pressure = screen.queryByLabelText("Copy pressure regions from case") as HTMLSelectElement | null;
  offered.pressure_regions = pressure !== null && [...pressure.options].some((option) => option.value === old);
  view.unmount();
  view = render(<LoadReferenceStateInputs {...props} loadCase={loadCase} />);
  const state = screen.queryByLabelText("Copy analysis state from case") as HTMLSelectElement | null;
  offered.analysis_state = state !== null && [...state.options].some((option) => option.value === old);
  view.unmount();
  view = render(<ModelDataAnnotations {...props} />);
  offered.tags = screen.queryByLabelText(`Tags and notes: ${fresh}: tags`) !== null;
  offered.notes = screen.queryByLabelText(`Tags and notes: ${fresh}: notes`) !== null;
  view.unmount();
  view = render(<SelfWeightPlanPanel model={model} selection={selection} onQueueBatch={() => undefined} />);
  offered.label = screen.queryByLabelText("Self-weight case label") !== null;
  offered.provenance = screen.queryByLabelText("Self-weight provenance") !== null;
  view.unmount();
  view = render(<LoadCaseManagerPanel model={model} selection={selection} onSelect={() => undefined} onQueueIntent={() => undefined} />);
  const field = within(screen.getByTestId("load-case-manager")).queryByTestId("load-manager-metadata-field") as HTMLSelectElement | null;
  offered.kind = field !== null && [...field.options].some((option) => option.value === "kind");
  offered.status = field !== null && [...field.options].some((option) => option.value === "status");
  offered.primitive_loads = screen.queryByTestId("load-manager-add-load") !== null;
  view.unmount();
  const paths = editorFieldOptions(model, selection).map((item) => item.fieldPath);
  offered.modulus_basis_ref = paths.includes("modulus_basis_ref");
  offered.modulus_basis_temperature = paths.some((path) => path.startsWith("modulus_basis_temperature"));
  offered.equivalent_static = paths.some((path) => path.startsWith("equivalent_static"));
  return offered;
};

/** A model with an old case holding every member, and a new case of the same kind that holds nothing yet. */
function documentWithCases(kind: "exact" | "pressure-free", test: boolean): { model: PreviewModel; old: string; fresh: string } {
  const model = (kind === "exact" ? structuredClone(FIXTURE) : corpusBase("s3a_07")) as Json;
  model.components ??= [];
  const key = model.condition_sets[0].conditions[0].key;
  const old = "load:R4-OLD", fresh = "load:R4-NEW";
  const regions = kind === "exact" ? structuredClone(caseOf(model, HYD).pressure_regions) : [];
  const state = kind === "exact" ? structuredClone(caseOf(model, HYD).analysis_state) : { load_sources: [] };
  model.load_cases.push({
    id: old, label: "Old case", kind: "primitive_user_load", status: "draft", provenance: PROVENANCE, tags: ["r4"], notes: "invented",
    primitive_loads: [{ id: "load:R4-NODAL", category: "concentrated_force", target: { type: "node", node: model.nodes[0].id }, direction: "global_z", magnitude: { value: -1, unit: "N" }, dimension: "force", provenance: PROVENANCE }],
    pressure_regions: regions.map((region: Json) => ({ ...region, id: `${region.id}:r4` })),
    modulus_basis_ref: "point:R4", modulus_basis_temperature: { value: 20, unit: "degC" }, equivalent_static: { wind: { pressure: { value: 0.5, unit: "kPa" } } },
    analysis_state: state,
    condition_use: { temperature: key, pressure: key, added_weight: true, wind_exposure: true, contents_density: key },
    ...(test ? { test_condition: { kind: "hydrostatic", held_supports: "none" } } : {})
  });
  const offered = newCaseKind(model, caseOf(model, old));
  model.load_cases.push({ id: fresh, label: "New case", kind: "primitive_user_load", status: "draft", provenance: PROVENANCE, primitive_loads: [], ...(offered.test ? { test_condition: { kind: "hydrostatic", held_supports: "none" } } : {}) });
  return { model, old, fresh };
}

/** The words for one member, from the start of its description. */
const DESCRIPTIONS: Record<string, (key: string) => string> = {
  label: () => "its label, Old case",
  provenance: () => `its provenance, ${PROVENANCE}`,
  kind: () => "its kind, primitive_user_load",
  status: () => "its status, draft",
  tags: () => "its tags (r4)",
  notes: () => 'its notes ("invented")',
  primitive_loads: () => "its 1 load load:R4-NODAL",
  pressure_regions: () => "its ",
  modulus_basis_ref: () => "its modulus basis, point:R4",
  modulus_basis_temperature: () => "its modulus basis temperature, 20 degC",
  equivalent_static: () => "its wind or seismic generation inputs (wind)",
  analysis_state: () => "its analysis state with",
  test_condition: () => "its test mark, no supports held",
  "condition_use.temperature": (key) => `its condition use's temperature, condition ${key}`,
  "condition_use.pressure": (key) => `its condition use's pressure, condition ${key}`,
  "condition_use.added_weight": () => "its condition use's added weight",
  "condition_use.wind_exposure": () => "its condition use's wind exposure"
};

describe("rule R4: an instruction to enter something again names a control exactly when that control offers it", () => {
  for (const kind of ["exact", "pressure-free"] as const) for (const test of [true, false]) {
    it(`on a ${kind} document, for ${test ? "a test case" : "an ordinary case"}`, async () => {
      const { model, old, fresh } = documentWithCases(kind, test);
      const offered = await MEMBERS_OFFERED_BY_MOUNT(model, fresh, old);
      const words = replacementText(model, old);
      const key = (model as Json).condition_sets[0].conditions[0].key;
      const testCase = caseOf(model, old).test_condition !== undefined;
      const descriptions: Record<string, string> = Object.fromEntries(Object.entries(DESCRIPTIONS).map(([member, describe]) => [member, describe(key)]));
      descriptions["condition_use.contents_density"] = testCase ? `its test contents, condition ${key}` : `its condition use's contents density, condition ${key}`;
      const members = Object.keys(descriptions).filter((member) => !(member === "pressure_regions" && (caseOf(model, old).pressure_regions as unknown[]).length === 0));
      const checked: string[] = [];
      for (const member of members) {
        if (member === "test_condition" && !testCase) continue;
        const start = member === "pressure_regions" ? words.indexOf("pressure region") : words.indexOf(descriptions[member]);
        expect(start, `${member} is not described: ${words}`).toBeGreaterThanOrEqual(0);
        const after = words.slice(start, words.indexOf(";", start) < 0 ? undefined : words.indexOf(";", start + descriptions[member].length));
        const control = inputFor(member, model, newCaseKind(model, caseOf(model, old)));
        if (offered[member]) {
          expect(control, `${member}: offered by its control, but no control is named`).not.toBeNull();
          expect(after, `${member}: ${after}`).toContain(control!);
        } else {
          expect(control, `${member}: no control offers it, yet ${control} is named`).toBeNull();
          expect(after, `${member}: ${after}`).toContain("which no control on this document offers on a new case");
        }
        checked.push(member);
      }
      expect(checked.length).toBeGreaterThan(14);
    }, 120000);
  }
});

// ------------------------------------------------------------------ R5

/** For each member of the schema's load case: a value of the form the forms know, and one they do not. */
const VARIANTS: Record<string, { known: unknown; knownWords: string; odd: unknown }> = {
  id: { known: "load:R5", knownWords: "load:R5", odd: "load:R5" },
  label: { known: "R5 case", knownWords: "its label, R5 case", odd: 42 },
  provenance: { known: "invented", knownWords: "its provenance, invented", odd: ["not", "text"] },
  kind: { known: "operating", knownWords: "its kind, operating", odd: 7 },
  status: { known: "draft", knownWords: "its status, draft", odd: { a: 1 } },
  tags: { known: ["t1", "t2"], knownWords: "its tags (t1, t2)", odd: "t1" },
  notes: { known: "a note", knownWords: 'its notes ("a note")', odd: 3 },
  primitive_loads: { known: [{ id: "load:R5-L", category: "concentrated_force", provenance: "invented" }], knownWords: "its 1 load load:R5-L", odd: "loads" },
  pressure_regions: { known: [], knownWords: "its pressure regions, stated as an empty list", odd: { id: "region" } },
  modulus_basis_ref: { known: "point:R5", knownWords: "its modulus basis, point:R5", odd: 5 },
  modulus_basis_temperature: { known: { value: 20, unit: "degC" }, knownWords: "its modulus basis temperature, 20 degC", odd: { value: "20" } },
  equivalent_static: { known: { seismic: {} }, knownWords: "its wind or seismic generation inputs (seismic)", odd: "wind" },
  analysis_state: { known: { load_sources: [] }, knownWords: "its analysis state with 0 load sources", odd: "state" },
  condition_use: { known: { temperature: "K1" }, knownWords: "its condition use's temperature, condition K1", odd: {} },
  test_condition: { known: { kind: "hydrostatic", held_supports: "springs_and_constant_effort" }, knownWords: "its test mark, springs and constant-effort supports held", odd: { kind: "hydrostatic", held_supports: "bogus" } }
};

describe("rule R5: every sentence about a stored value is total over what can be stored", () => {
  it("covers every member of the schema's load case", () => {
    expect(Object.keys(VARIANTS).sort()).toEqual(Object.keys(SCHEMA.$defs.LoadCase.properties).sort());
    expect(Object.keys(HOLDING_MEMBERS).sort()).toEqual(Object.keys(SCHEMA.$defs.LoadCase.properties).sort());
    expect(SCHEMA.$defs.LoadCase.required).toEqual(["id"]);
  });
  for (const document of ["exact", "pressure-free"] as const) {
    it(`words every member absent, known and unknown, on a ${document} document, with nothing undefined, null or an object's name`, () => {
      const base = (document === "exact" ? structuredClone(FIXTURE) : corpusBase("s3a_07")) as Json;
      const outputs: string[] = [];
      const say = (loadCase: Json) => { const model = structuredClone(base); model.load_cases.push(loadCase); const words = replacementText(model, loadCase.id); outputs.push(words); return words; };
      // Only the id: no member produces words.
      expect(say({ id: "load:R5" })).toBe("Deleting load:R5 removes everything it holds.");
      for (const [member, variant] of Object.entries(VARIANTS)) {
        if (member === "id") continue;
        expect(say({ id: "load:R5", [member]: variant.known }), member).toContain(variant.knownWords);
        const odd = say({ id: "load:R5", [member]: variant.odd });
        if (member === "condition_use") expect(odd).toContain("its condition use, stored as an empty use ({})");
        else expect(odd, member).toContain(JSON.stringify(variant.odd));
        expect(odd, member).toContain("which is not a value this form knows");
      }
      // A held choice the form does not know is never worded as a known one.
      const bogus = say({ id: "load:R5", test_condition: { kind: "hydrostatic", held_supports: "bogus" } });
      expect(bogus).not.toContain("springs and constant-effort supports held");
      // A contents use on a case that is not a test is named as that, not as test contents.
      const contents = say({ id: "load:R5", condition_use: { contents_density: "K1" } });
      expect(contents).toContain("its condition use's contents density, condition K1, which a case that is not a test takes from no condition");
      expect(contents).not.toContain("test contents");
      // An explicit none is worded.
      expect(say({ id: "load:R5", analysis_state: null })).toContain("its analysis state, stated as an explicit none");
      for (const words of outputs) {
        expect(words).not.toMatch(/undefined|\bnull\b|\[object/);
      }
    });
  }
});
