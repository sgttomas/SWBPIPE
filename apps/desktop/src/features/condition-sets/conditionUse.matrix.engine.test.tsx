// The first reviewer's matrix of stored uses for the Conditions control (both document routes; no mark, either
// held choice; no use and every subset of the five members: 198 rows), extended with 21 malformed stored values
// (a contents key that is a number, an empty string or a key no condition has; a temperature key that is a
// number or an empty string). For each, mounted against the actual candidate wasm services:
// - every engine code the control shows is among the engine's own diagnostics for that model (its condition
//   preview), or, for a use the control shows as not available on this document (DEL-07-03 REQ-017), among
//   the engine's for a model storing that use;
// - "Retained as authored" lists exactly the stored members the control in its present mode does not edit;
// - a disabled action's reason is visible text the button names with aria-describedby;
// - nothing throws and nothing reads "undefined".
// The engine judges an operation on the press; this matrix makes none. Invented data.
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import type { PreviewModel } from "../../types";
import { loadWasmEngine } from "../../services/wasmEngine/loadWasmEngine";
import { previewOperatingConditions } from "../../services/operatingConditionPreviewService";
import { validateModelOperation } from "../../services/operationService";
import { canonicalJsonString, computeModelHash } from "../../services/hashService";
import { corpusBase } from "../../test-support/conditionSetCorpus";
import { ConditionUseControl } from "./ConditionUseControl";
import { readConditionUse } from "../load-cases/storedValues";
import { HydrostaticTestControl } from "../load-cases/HydrostaticTestControl";
import { testConditionIntent } from "../load-cases/hydrostaticTest";

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any
const root = resolve(__dirname, "../../../../../");
const FOUR_SPAN = () => (JSON.parse(readFileSync(resolve(root, "fixtures/hydrostatic_test/four_span_reader_models.json"), "utf8")) as { models: { journey: PreviewModel } }).models.journey;
const CODE = /\b[A-Z][A-Z0-9]*(?:_[A-Z0-9]+){2,}\b/g;

beforeAll(async () => { await loadWasmEngine(); });
afterEach(cleanup);

function document(exact: boolean): Json {
  const model = (exact ? FOUR_SPAN() : corpusBase("s3a_07")) as Json;
  if (!exact) for (const pipe of model.pipe_segments) pipe.condition_set_ref = model.condition_sets[0].id;
  return model;
}
const codesOf = async (model: PreviewModel) => ((await previewOperatingConditions(model)).diagnostics ?? []).map((item) => item.code);

/** The codes the engine returns for a model storing a use the control shows as not available (REQ-017). */
async function unavailableCodes(exact: boolean): Promise<Set<string>> {
  const codes = new Set<string>();
  const key = document(exact).condition_sets[0].conditions[0].key;
  const uses = exact ? [{ temperature: key }, { pressure: key }, { added_weight: true }, { wind_exposure: true }] : [{ pressure: key }, { contents_density: key }];
  for (const use of uses) {
    for (const test of exact ? [false, true] : [false]) {
      const model = document(exact);
      const loadCase = model.load_cases[0];
      if (test) loadCase.test_condition = { kind: "hydrostatic", held_supports: "none" }; else delete loadCase.test_condition;
      loadCase.condition_use = use;
      (await codesOf(model)).forEach((code) => codes.add(code));
    }
  }
  return codes;
}

/** Every combination of the matrix: route, held choice, stored use. */
function matrix(): Array<{ exact: boolean; held?: string; use?: Record<string, unknown>; label: string }> {
  const rows: Array<{ exact: boolean; held?: string; use?: Record<string, unknown>; label: string }> = [];
  for (const exact of [false, true]) {
    const key = document(exact).condition_sets[0].conditions[0].key;
    const members: Array<[string, unknown]> = [["temperature", key], ["pressure", key], ["added_weight", true], ["wind_exposure", true], ["contents_density", key]];
    for (const held of [undefined, "none", "springs_and_constant_effort"]) {
      for (const mask of [-1, ...Array.from({ length: 32 }, (_, index) => index)]) {
        const use = mask < 0 ? undefined : Object.fromEntries(members.filter((_, index) => mask & (1 << index)));
        rows.push({ exact, held, use, label: `${exact ? "exact" : "pressure-free"} ${held ?? "unmarked"} ${use ? JSON.stringify(use) : "no use"}` });
      }
      for (const malformed of exact ? [{ contents_density: 17 }, { contents_density: "" }, { contents_density: "UNKNOWN" }, { contents_density: 17, temperature: key }] : [{ temperature: 17 }, { temperature: "" }, { temperature: "UNKNOWN", added_weight: true }]) {
        rows.push({ exact, held, use: malformed, label: `${exact ? "exact" : "pressure-free"} ${held ?? "unmarked"} malformed ${JSON.stringify(malformed)}` });
      }
    }
  }
  return rows;
}

/** R8: a disabled button's reason is visible text that the button names. */
function expectReasonReachable(button: HTMLElement) {
  if (!(button as HTMLButtonElement).disabled) return;
  const described = button.getAttribute("aria-describedby");
  expect(described, `${button.dataset.testid} names no reason`).toBeTruthy();
  const reason = window.document.getElementById(described!);
  expect(reason?.textContent).toBe(button.getAttribute("title"));
}

describe("the Conditions control over the matrix of stored uses", () => {
  it("shows only the engine's codes, lists what it retains, gives every disabled reason as text, and throws on none", async () => {
    const unavailable = { true: await unavailableCodes(true), false: await unavailableCodes(false) };
    const rows = matrix();
    expect(rows.length).toBe(198 + 21);
    const failures: string[] = [];
    for (const row of rows) {
      const model = document(row.exact);
      const loadCase = model.load_cases[0];
      if (row.held) loadCase.test_condition = { kind: "hydrostatic", held_supports: row.held }; else delete loadCase.test_condition;
      if (row.use) loadCase.condition_use = row.use; else delete loadCase.condition_use;
      const engine = new Set(await codesOf(model));
      const view = render(<ConditionUseControl model={model} loadCase={loadCase} onQueueIntent={() => undefined} />);
      await waitFor(() => expect(screen.queryByText("Resolving through the engine…")).toBeNull(), { timeout: 20000 });
      const text = screen.getByTestId("load-condition-use").textContent ?? "";
      if (text.includes("undefined")) failures.push(`${row.label}: reads "undefined"`);
      const shown = new Set(text.match(CODE) ?? []);
      const allowed = new Set([...engine, ...unavailable[String(row.exact) as "true" | "false"]]);
      const foreign = [...shown].filter((code) => !allowed.has(code));
      if (foreign.length) failures.push(`${row.label}: shows ${foreign.join(", ")}, which the engine did not return`);
      const read = readConditionUse(loadCase.condition_use);
      // The members the control edits: the temperature key and the two marks on a pressure-free document (a mark
      // stored as other than true is listed too); a test case's contents key on the exact route; else none.
      const edits = !row.exact ? ["temperature", "added_weight", "wind_exposure"] : row.held ? ["contents_density"] : [];
      const retained = read.state === "form"
        ? Object.entries(read.value).filter(([key]) => !edits.includes(key)).concat(!row.exact ? Object.entries(read.value).filter(([key, value]) => (key === "added_weight" || key === "wind_exposure") && value !== true) : [])
        : [];
      const listed = screen.queryByTestId("load-condition-use-retained")?.textContent ?? null;
      const expected = retained.length
        ? `Retained as authored (not edited here${!row.exact ? ", or a mark stored as a value other than true" : ""}): ${retained.map(([key, value]) => `${key}: ${JSON.stringify(value)}`).join("; ")}.`
        : null;
      if (listed !== expected) failures.push(`${row.label}: retained ${JSON.stringify(listed)}, expected ${JSON.stringify(expected)}`);
      const queue = screen.queryByTestId("load-condition-use-queue");
      if (queue) expectReasonReachable(queue);
      const clear = screen.getByTestId("load-condition-use-clear");
      expect((clear as HTMLButtonElement).disabled).toBe(loadCase.condition_use === undefined);
      expectReasonReachable(clear);
      view.unmount();
    }
    expect(failures).toEqual([]);
  }, 600000);

  it("gives the hydrostatic test form's disabled reasons as text, and names only codes the engine returns for what it shows as not available", async () => {
    for (const exact of [true, false]) {
      const model = document(exact);
      const loadCase = model.load_cases[0];
      delete loadCase.test_condition;
      delete loadCase.condition_use;
      render(<HydrostaticTestControl model={model} loadCase={loadCase} onQueueIntent={() => undefined} />);
      const queue = screen.queryByTestId("load-hydrostatic-test-queue");
      if (queue) expectReasonReachable(queue);
      const shown = new Set((screen.getByTestId("load-hydrostatic-test").textContent ?? "").match(CODE) ?? []);
      // The code beside a test shown as not available is the engine's for marking this case on this document;
      // the code the scope line names is the engine's for a combination that includes a marked case.
      const marking = await validateModelOperation(model, await testConditionIntent(canonicalJsonString, loadCase, { kind: "hydrostatic", held_supports: "none" }), await computeModelHash(model));
      const allowed = new Set(marking.diagnostics.map((item) => item.code));
      if (exact) {
        const combined = document(true);
        combined.load_cases[0].test_condition = { kind: "hydrostatic", held_supports: "none" };
        combined.combinations = [{ id: "combination:REVIEW-WITH-TEST", label: "invented", basis: "mechanics", terms: [{ load_case: combined.load_cases[0].id, factor: 1 }], provenance: "invented review input" }];
        for (const item of (await previewOperatingConditions(combined)).diagnostics ?? []) allowed.add(item.code);
      }
      expect([...shown].filter((code) => !allowed.has(code)), exact ? "exact" : "pressure-free").toEqual([]);
      cleanup();
    }
  }, 120000);
});
