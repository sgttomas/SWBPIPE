// G7/G8 draft helpers (DEL-07-03 design §3). Invented ids.
import {describe,it} from "node:test";
import assert from "node:assert/strict";
import { addEverySource, copyAnalysisState, copyPressureRegions, ELEMENT_STATE_UNEDITED, fillFromTemplate, fillTargets, rederiveRegionId, SUPPORT_STATE_UNEDITED, supportStateCopyRefusal } from "./bulkFill.js";

const PIPES = ["pipe:A", "pipe:B", "pipe:C", "pipe:D"];

describe("fill targets", () => {
  it("selects every target, an inclusive range in model order, or the chosen ones in model order", () => {
    assert.deepEqual(fillTargets(PIPES, { kind: "missing" }), PIPES);
    assert.deepEqual(fillTargets(PIPES, { kind: "range", from: "pipe:B", to: "pipe:C" }), ["pipe:B", "pipe:C"]);
    assert.deepEqual(fillTargets(PIPES, { kind: "chosen", ids: ["pipe:D", "pipe:A"] }), ["pipe:A", "pipe:D"]);
  });
  it("selects nothing for a reversed range or an unknown end", () => {
    assert.deepEqual(fillTargets(PIPES, { kind: "range", from: "pipe:C", to: "pipe:B" }), []);
    assert.deepEqual(fillTargets(PIPES, { kind: "range", from: "pipe:X", to: "pipe:B" }), []);
  });
});

describe("fill from a template row", () => {
  const template = { pipe_ref: "pipe:A", material_selection: { kind: "exact_point", material_ref: "material:M" }, operating_temperature: { value: "210", unit: "degC" } };
  it("appends an independent copy per target the list does not name, and keeps existing rows in place", () => {
    const existing = { pipe_ref: "pipe:C", thermal_state: { kind: "unchanged_reference", provenance: "own" } };
    const { rows, added, skipped } = fillFromTemplate([template, existing], template, "pipe_ref", PIPES);
    assert.deepEqual(added, ["pipe:B", "pipe:D"]);
    assert.deepEqual(skipped, ["pipe:A", "pipe:C"]);
    assert.deepEqual(rows.map(r => r.pipe_ref), ["pipe:A", "pipe:C", "pipe:B", "pipe:D"]);
    assert.equal(rows[1], existing);
    assert.deepEqual(rows[2], { ...template, pipe_ref: "pipe:B" });
    (rows[2].material_selection as { kind: string }).kind = "changed";
    assert.equal(template.material_selection.kind, "exact_point");
    assert.equal((rows[3].material_selection as { kind: string }).kind, "exact_point");
  });
  it("copies only what the template holds: an absent member stays absent", () => {
    const { rows } = fillFromTemplate([{ pipe_ref: "pipe:A" }], { pipe_ref: "pipe:A" }, "pipe_ref", ["pipe:B"]);
    assert.deepEqual(rows[1], { pipe_ref: "pipe:B" });
  });
});

describe("every primitive of a case", () => {
  it("adds each unlisted primitive with the entered factor, and requires the factor", () => {
    const { rows, added } = addEverySource([{ source_ref: "p:2", factor: "0.5" }], ["p:1", "p:2", "p:3"], "1");
    assert.deepEqual(added, ["p:1", "p:3"]);
    assert.deepEqual(rows, [{ source_ref: "p:2", factor: "0.5" }, { source_ref: "p:1", factor: "1" }, { source_ref: "p:3", factor: "1" }]);
    assert.throws(() => addEverySource([], ["p:1"], ""), /factor/);
    assert.throws(() => addEverySource([], ["p:1"], "one"), /finite/);
  });
});

describe("copy from another case", () => {
  it("copies an analysis state and leaves out load sources naming primitives this case does not hold", () => {
    const source = { contract: "c", element_states: [{ pipe_ref: "pipe:A" }], load_sources: [{ source_ref: "p:sus:1", factor: 1 }, { source_ref: "p:shared", factor: 2 }] };
    const { draft, dropped } = copyAnalysisState(source, ["p:shared", "p:sam:1"]);
    assert.deepEqual(draft.load_sources, [{ source_ref: "p:shared", factor: 2 }]);
    assert.deepEqual(dropped, ["p:sus:1"]);
    assert.deepEqual(draft.element_states, source.element_states);
    assert.notEqual(draft.element_states, source.element_states);
  });
  it("re-derives region ids where the source case's token is a whole segment, and keeps other ids", () => {
    assert.equal(rederiveRegionId("region:RS-SUS-RG-1", "load:RS-SUS", "load:RS-OPE"), "region:RS-OPE-RG-1");
    assert.equal(rederiveRegionId("region:RS-SUSX-RG-1", "load:RS-SUS", "load:RS-OPE"), "region:RS-SUSX-RG-1");
    assert.equal(rederiveRegionId("region:main", "load:RS-SUS", "load:RS-OPE"), "region:main");
    const copied = copyPressureRegions([{ id: "region:RS-SUS-RG-1", member_pipe_ids: ["pipe:A"] }], "load:RS-SUS", "load:RS-SAM");
    assert.deepEqual(copied, [{ id: "region:RS-SAM-RG-1", member_pipe_ids: ["pipe:A"] }]);
  });
});

describe("review findings (PR #38)", () => {
  it("N1: never copies a row's own unshown override or reference, and reports it", () => {
    const template = { pipe_ref: "pipe:A", analysis_basis_override: { reason: "only pipe:A" }, mass_state_ref: "mass:A", material_selection: { kind: "exact_point" } };
    const { rows, omitted } = fillFromTemplate([template], template, "pipe_ref", ["pipe:B"], ELEMENT_STATE_UNEDITED);
    assert.deepEqual(rows[1], { pipe_ref: "pipe:B", material_selection: { kind: "exact_point" } });
    assert.deepEqual(omitted, ["analysis_basis_override", "mass_state_ref"]);
    const copied = copyAnalysisState({
      element_states: [template],
      support_states: [
        { support_ref: "support:S", participation: { kind: "active_model_device" }, base_motion: { x: 1 }, device_reference: "d" },
        { support_ref: "support:L", participation: { kind: "locked_equivalent_support", components: ["UX"] } }
      ]
    }, []);
    assert.deepEqual(copied.draft.element_states, [{ pipe_ref: "pipe:A", material_selection: { kind: "exact_point" } }]);
    assert.deepEqual(copied.draft.support_states, [{ support_ref: "support:S", participation: { kind: "active_model_device" } }]);
    assert.deepEqual(copied.omitted.sort(), [...ELEMENT_STATE_UNEDITED, ...SUPPORT_STATE_UNEDITED].sort());
    assert.deepEqual(copied.supportsLeftOut, ["support:L"]);
    assert.match(supportStateCopyRefusal({ participation: { kind: "locked_equivalent_support" } })!, /components/);
  });
  it("N2/N4: refuses a source without regions and ids that would collide, so the draft is never replaced", () => {
    assert.throws(() => copyPressureRegions([], "load:A", "load:B"), /no pressure regions/);
    assert.throws(() => copyPressureRegions(undefined, "load:A", "load:B"), /no pressure regions/);
    assert.throws(() => copyPressureRegions([{ id: "region:A-RG-1" }, { id: "region:B-RG-1" }], "load:A", "load:B"), /region:B-RG-1/);
  });
});
