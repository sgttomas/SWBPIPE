// Rules R7 and R8 of the second round of pull request 639, over the first reviewer's matrix of stored uses
// (both document routes; no mark, either held choice; no use and every subset of the five members), extended
// with malformed stored values (a contents key that is a number, an empty string or a key no condition has; a
// temperature key that is a number or an empty string). For each:
// - R7: every engine code the Conditions control shows is among the engine's own diagnostics for that model
//   (its condition preview), for the operation the control would submit, or, for a use the control shows as
//   not available on this document (DEL-07-03 REQ-017), for a model storing that use; and the queue button is
//   enabled exactly when the engine admits the operation it would submit, a value is chosen and it differs
//   from the stored use.
// - R8: a disabled action's reason is visible text the button names with aria-describedby.
// Actual candidate wasm services; invented data.
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import type { PreviewModel } from "../../types";
import { loadWasmEngine } from "../../services/wasmEngine/loadWasmEngine";
import { previewOperatingConditions } from "../../services/operatingConditionPreviewService";
import { validateModelOperation } from "../../services/operationService";
import { canonicalJsonString, computeModelHash } from "../../services/hashService";
import { corpusBase } from "../../test-support/conditionSetCorpus";
import { stableJson } from "../model-data/modelDataIntents";
import { conditionUseIntent } from "./conditionSetIntents";
import { ConditionUseControl, exactUseFromKey, useFromDraft } from "./ConditionUseControl";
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
async function admitted(model: PreviewModel, intent: Awaited<ReturnType<typeof conditionUseIntent>>): Promise<{ admitted: boolean; codes: string[] }> {
  const outcome = await validateModelOperation(model, intent, await computeModelHash(model));
  return { admitted: !outcome.diagnostics.some((item) => item.severity === "blocking" || item.severity === "error"), codes: outcome.diagnostics.map((item) => item.code) };
}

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

describe("rules R7 and R8 over the matrix of stored uses", () => {
  it("shows only the engine's codes, enables the queue exactly when the engine admits what it would submit, and gives every disabled reason as text", async () => {
    const unavailable = { true: await unavailableCodes(true), false: await unavailableCodes(false) };
    const rows = matrix();
    expect(rows.length).toBeGreaterThanOrEqual(198);
    const failures: string[] = [];
    for (const row of rows) {
      const model = document(row.exact);
      const loadCase = model.load_cases[0];
      if (row.held) loadCase.test_condition = { kind: "hydrostatic", held_supports: row.held }; else delete loadCase.test_condition;
      if (row.use) loadCase.condition_use = row.use; else delete loadCase.condition_use;
      const engine = new Set(await codesOf(model));
      const view = render(<ConditionUseControl model={model} loadCase={loadCase} onQueueIntent={() => undefined} />);
      await waitFor(() => expect(screen.queryByText("Resolving through the engine…")).toBeNull(), { timeout: 20000 });
      if (screen.queryByTestId("load-condition-use-retained-judgement")?.getAttribute("role") === "status") {
        await waitFor(() => expect(screen.getByTestId("load-condition-use-retained-judgement")).not.toHaveAttribute("role", "status"));
      }
      // What the control would submit, by its own functions, after the person chooses or changes a value.
      let next: Record<string, unknown> | null = null;
      const queue = screen.queryByTestId("load-condition-use-queue");
      if (queue && row.exact) {
        const select = screen.getByTestId("load-condition-use-contents") as HTMLSelectElement;
        const key = model.condition_sets[0].conditions[0].key as string;
        fireEvent.change(select, { target: { value: key } });
        next = exactUseFromKey(loadCase.condition_use, key) as Record<string, unknown>;
      } else if (queue) {
        const added = screen.getByTestId("load-condition-use-added-weight") as HTMLInputElement;
        fireEvent.click(added);
        next = useFromDraft({ temperature: typeof loadCase.condition_use?.temperature === "string" ? loadCase.condition_use.temperature : "", addedWeight: !(loadCase.condition_use?.added_weight === true), windExposure: loadCase.condition_use?.wind_exposure === true }, loadCase.condition_use) as Record<string, unknown>;
      }
      if (queue) await waitFor(() => expect(screen.getByTestId("load-condition-use-queue").getAttribute("title") ?? "").not.toContain("is checking"), { timeout: 20000 });
      const operation = next ? await admitted(model, await conditionUseIntent(canonicalJsonString, loadCase, next as never)) : null;
      const shown = new Set((screen.getByTestId("load-condition-use").textContent ?? "").match(CODE) ?? []);
      const allowed = new Set([...engine, ...(operation?.codes ?? []), ...unavailable[String(row.exact) as "true" | "false"]]);
      const foreign = [...shown].filter((code) => !allowed.has(code));
      if (foreign.length) failures.push(`${row.label}: shows ${foreign.join(", ")}, which the engine did not return`);
      if (queue && next) {
        const changed = loadCase.condition_use === undefined || stableJson(next) !== stableJson(loadCase.condition_use);
        const chosen = Object.keys(next).length > 0;
        const expected = operation!.admitted && changed && chosen;
        if ((queue as HTMLButtonElement).disabled === expected) failures.push(`${row.label}: queue ${expected ? "disabled" : "enabled"}, the engine ${operation!.admitted ? "admits" : "refuses"} ${JSON.stringify(next)} (${operation!.codes.join(", ")})`);
        expectReasonReachable(queue);
      }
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
      // The code beside a test shown as not available is the engine's for marking this case on this document.
      const marking = await validateModelOperation(model, await testConditionIntent(canonicalJsonString, loadCase, { kind: "hydrostatic", held_supports: "none" }), await computeModelHash(model));
      const allowed = new Set(marking.diagnostics.map((item) => item.code));
      expect([...shown].filter((code) => !allowed.has(code)), exact ? "exact" : "pressure-free").toEqual([]);
      cleanup();
    }
  }, 120000);
});
