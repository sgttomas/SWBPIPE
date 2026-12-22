// DEL-07-03: one reading of a case's stored test condition and condition use (`storedValues.ts`), shared by
// the Hydrostatic test section, the Conditions control and their summaries. Over the reviewers' malformed
// stored values (a null or non-record test condition; a null, string or wrong-typed condition use; nested rows
// that are not records), both controls mounted on both document routes: nothing throws, nothing reads
// "undefined", and the current line, the controls offered and the actions agree with the one reading.
// Actual candidate wasm services; invented data.
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import type { PreviewModel } from "../../types";
import { loadWasmEngine } from "../../services/wasmEngine/loadWasmEngine";
import { corpusBase } from "../../test-support/conditionSetCorpus";
import { ConditionUseControl, describeUse } from "../condition-sets/ConditionUseControl";
import { HydrostaticTestControl, describeTestCondition } from "./HydrostaticTestControl";
import { readConditionUse, readTestCondition, storedJson } from "./storedValues";

vi.mock("../workspace/WorkspaceSessionContext", () => ({ useOptionalModelChecks: () => null }));

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any
const root = resolve(__dirname, "../../../../../");
const FIXTURE = JSON.parse(readFileSync(resolve(root, "fixtures/reference_system/reference_system.json"), "utf8")) as PreviewModel;

const TEST_CONDITIONS: unknown[] = [
  undefined, null, "", "hydrostatic", 7, true, [], {}, { kind: "hydrostatic" }, { kind: "hydrostatic", held_supports: null },
  { kind: "hydrostatic", held_supports: "all" }, { kind: "other", held_supports: "none" }, { kind: "hydrostatic", held_supports: "none", extra: 1 },
  { kind: "hydrostatic", held_supports: "none" }, { kind: "hydrostatic", held_supports: "springs_and_constant_effort" }
];
const CONDITION_USES: unknown[] = [
  undefined, null, "", "bogus", 3, false, [], {}, { contents_density: "" }, { contents_density: "   " }, { contents_density: 17 },
  { temperature: null }, { added_weight: "yes" }, { wind_exposure: 1 }, { unknown: "x" }, { contents_density: "RS-HYD-TEST" }, { temperature: "T1", added_weight: false }
];
/** Nested rows of the case that are not records. */
const NESTED: Array<[string, (model: Json, target: Json) => void]> = [
  ["load_sources not a list", (_model, target) => { target.analysis_state = { load_sources: "bad" }; }],
  ["support_states holding null", (_model, target) => { target.analysis_state = { ...target.analysis_state, support_states: [null] }; }],
  ["primitive_loads holding null", (_model, target) => { target.primitive_loads = [null]; }]
];

/** The two documents and the case each control is mounted on. */
function documents(): Array<[string, () => { model: Json; target: Json }]> {
  return [
    ["exact", () => { const model = structuredClone(FIXTURE) as Json; return { model, target: model.load_cases.find((item: Json) => item.id === "load:RS-HYD") }; }],
    ["pressure-free", () => { const model = corpusBase("s3a_07") as Json; for (const pipe of model.pipe_segments) pipe.condition_set_ref = model.condition_sets[0].id; return { model, target: model.load_cases[0] }; }]
  ];
}
const set = (target: Json, member: string, value: unknown) => { if (value === undefined) delete target[member]; else target[member] = value; };

beforeAll(async () => { await loadWasmEngine(); });
afterEach(cleanup);

function expectHydrostaticAgrees(label: string, model: Json, target: Json) {
  const read = readTestCondition(target.test_condition);
  const section = screen.getByTestId("load-hydrostatic-test");
  expect(section.textContent, label).not.toContain("undefined");
  const current = screen.getByTestId("load-hydrostatic-test-current").textContent;
  const name = target.label || target.id;
  const mark = screen.queryByTestId("load-hydrostatic-test-mark") as HTMLInputElement | null;
  const queue = screen.queryByTestId("load-hydrostatic-test-queue") as HTMLButtonElement | null;
  const pressureFree = model.pressure_contract === undefined;
  if (read.state === "absent") {
    expect(current, label).toBe(`${name} is not marked as a hydrostatic test case.`);
    expect(describeTestCondition(target.test_condition), label).toBe("not a test case");
    if (pressureFree) expect(mark, label).toBeNull(); else expect(mark?.checked, label).toBe(false);
  } else if (read.state === "not-form") {
    expect(current, label).toBe(`${name} stores a test condition, ${storedJson(target.test_condition)}, which this form does not read.`);
    expect(describeTestCondition(target.test_condition), label).toBe(`test condition stored as ${storedJson(target.test_condition)}, which this form does not read`);
    expect(mark, label).toBeNull();
    expect(queue?.textContent, label).toBe("Check and queue clearing the test");
    expect(queue?.disabled, label).toBe(false);
  } else {
    expect(current, label).toMatch(new RegExp(`^${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")} is a hydrostatic test case\\. Supports held during the test: `));
    if (pressureFree) {
      expect(mark, label).toBeNull();
      expect(queue?.textContent, label).toBe("Check and queue clearing the test");
    } else expect(mark?.checked, label).toBe(true);
  }
}

function expectConditionsAgree(label: string, target: Json) {
  const read = readConditionUse(target.condition_use);
  const section = screen.getByTestId("load-condition-use");
  expect(section.textContent, label).not.toContain("undefined");
  const current = screen.getByTestId("load-condition-use-current").textContent;
  const clear = screen.getByTestId("load-condition-use-clear") as HTMLButtonElement;
  if (read.state === "absent") {
    expect(current, label).toBe("This case uses no conditions.");
    expect(describeUse(target.condition_use), label).toBe("none");
    expect(clear.disabled, label).toBe(true);
  } else if (read.state === "not-form") {
    expect(current, label).toBe(`Stored use: ${storedJson(target.condition_use)}, which this form does not read.`);
    expect(describeUse(target.condition_use), label).toBe(`stored as ${storedJson(target.condition_use)}, which this form does not read`);
    for (const id of ["load-condition-use-contents", "load-condition-use-temperature", "load-condition-use-added-weight", "load-condition-use-wind-exposure", "load-condition-use-queue"]) {
      expect(screen.queryByTestId(id), `${label} ${id}`).toBeNull();
    }
    expect(clear.disabled, label).toBe(false);
  } else {
    expect(current, label).toBe(`Stored use: ${describeUse(target.condition_use)}.`);
    expect(clear.disabled, label).toBe(false);
  }
}

async function mountBoth(label: string, model: Json, target: Json) {
  const hydrostatic = render(<HydrostaticTestControl model={model} loadCase={target} onQueueIntent={() => undefined} />);
  expectHydrostaticAgrees(label, model, target);
  hydrostatic.unmount();
  const conditions = render(<ConditionUseControl model={model} loadCase={target} onQueueIntent={() => undefined} />);
  await waitFor(() => expect(screen.queryByText("Resolving through the engine…")).toBeNull(), { timeout: 20000 });
  expectConditionsAgree(label, target);
  conditions.unmount();
}

describe("the one reading of stored values", () => {
  it("reads a test condition as absent, in the form, or not in it", () => {
    expect(TEST_CONDITIONS.map((value) => readTestCondition(value).state)).toEqual([
      "absent", "not-form", "not-form", "not-form", "not-form", "not-form", "not-form", "not-form", "not-form", "not-form",
      "not-form", "not-form", "not-form", "form", "form"
    ]);
  });
  it("reads a condition use as absent, in the form, or not in it", () => {
    expect(CONDITION_USES.map((value) => readConditionUse(value).state)).toEqual([
      "absent", "not-form", "not-form", "not-form", "not-form", "not-form", "not-form", "form", "not-form", "not-form", "not-form",
      "not-form", "not-form", "not-form", "not-form", "form", "form"
    ]);
  });
});

describe("both controls mounted over malformed stored values", () => {
  it("every test condition, on both routes, with no use stored", async () => {
    for (const [route, make] of documents()) {
      for (const value of TEST_CONDITIONS) {
        const { model, target } = make();
        set(target, "test_condition", value);
        delete target.condition_use;
        await mountBoth(`${route} test_condition ${storedJson(value)}`, model, target);
      }
    }
  }, 300000);
  it("every condition use, on both routes, on a test case and on an ordinary case", async () => {
    for (const [route, make] of documents()) {
      for (const test of [undefined, { kind: "hydrostatic", held_supports: "none" }]) {
        for (const value of CONDITION_USES) {
          const { model, target } = make();
          set(target, "test_condition", test);
          set(target, "condition_use", value);
          await mountBoth(`${route} ${test ? "test" : "ordinary"} condition_use ${storedJson(value)}`, model, target);
        }
      }
    }
  }, 300000);
  it("nested rows that are not records, on both routes", async () => {
    for (const [route, make] of documents()) {
      for (const [name, change] of NESTED) {
        const { model, target } = make();
        change(model, target);
        await mountBoth(`${route} ${name}`, model, target);
      }
    }
  }, 300000);
});
