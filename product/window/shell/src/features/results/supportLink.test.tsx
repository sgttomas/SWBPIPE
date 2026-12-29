import { assert, click, client, example, fireEvent, identity, page, ready, render, screen, waitFor, within } from "./test/window.js";
import { service } from "../../test/session.js";
import { useModelSelection } from "../workspace/modelSelection.js";
import { ResultsPanel } from "./ResultsPanel.js";
import { locateResult } from "./locateResult.js";

// Why: The supplied range-envelope preview has a sliding support and a hanger governed by two cases.
const entity = "support:NL-130-FRIC";
const basis = { ref_type: "load_case", ref_id: "load:L-100" };
const nonlinear = [
  [12, "active_set_state_code", "state-code", 3, "state_code", "3.00000", "state",
    "Zero means inactive, one active, two sticking and three sliding."],
  [13, "final_displacement", "uz-displacement", 0.5806466359831349, "mm", "0.000580647", "separate",
    "Positive displacement follows the named model axis or the right-hand rotation about it."],
  [14, "final_reaction", "uz-reaction", -0.051019265769111415, "N", "-0.0510193", "separate",
    "The reaction on the pipe follows the named model degree of freedom, positive along its axis or by right-hand rotation about it."],
] as const;

for (const [ordinal, suffix, part, value, unit, number, combine, sign] of nonlinear) {
  example("a nonlinear support " + suffix + " must agree with its solved record", async () => {
    const { session } = await client();
    const kind = "nonlinear_support_" + suffix;
    const quantity = "Nonlinear support " + suffix.replaceAll("_", " ");
    const id = "result:nonlinear-support:support-NL-130-FRIC:" + part;
    const component = ordinal === 12 ? suffix : kind;
    const metadata = { component, coordinate_system: "solver_iteration", location: "uz" };
    const si_unit = unit === "mm" ? "m" : unit;
    const row = { id, kind, unit, value, entity_ref: entity, basis_ref: basis, metadata };
    const entry = { ordinal, row, si_unit, si_value: unit === "mm" ? 0.000580646635983135 : value,
      shown: (unit === "mm" ? "0.580647" : number) + " " + unit, si_shown: number + " " + si_unit };
    const names = { [entity]: { kind: "support" } };
    const item = { ordinal, value, sign, sources: [], cells: [quantity, entity, "load_case:load:L-100",
      "uz", "solver_iteration", component, number, si_unit, value + " " + unit, kind, id, sign] };
    const table = page({ rows: [item], names, columns: page().columns.map(([key, label]) =>
      [key === "unit" ? "si_unit" : key, label] as const) });
    const lookup = (record: object, patch: object = {}, array: object = {}) => locateResult({ ...session,
      send: async () => ({ identity, current: true, place: "support", quantity, names, sign, combine, ...array,
        entries: [{ ...entry, ...patch, row: { ...row, ...record } }] }) }, table, item, 2);
    assert.equal((await lookup({}))?.reading?.value, entry.si_shown);
    await assert.rejects(lookup({ value: ordinal === 12 ? 0 : 999 }), /disagree/);
    await assert.rejects(lookup({ metadata: { ...metadata, coordinate_system: "global" } }), /disagree/);
    await assert.rejects(lookup({}, { si_unit: "mm", si_value: -value, si_shown: "-0.580647 mm" }), /disagree/);
    for (const place of ["node", "member", "connector"]) {
      await assert.rejects(lookup({}, {}, { place }), /disagree/);
    }
    await assert.rejects(lookup({}, {}, { names: undefined, place: "node" }), /disagree/);
  });
}

example("a mismatched hanger load leaves the selected result available for retry", async () => {
  const ordinal = 1039, value = 430, kind = "variable_spring_hanger_applied_load";
  const id = "result:combination:combination-U4B-RANGE-MAX:spring-hanger:support-SH-140:applied-load";
  const sources = ["result:spring-hanger:support-SH-140:applied-load",
    "result:loadcase:load-L-200:spring-hanger:support-SH-140:applied-load"];
  const quantity = "Variable spring hanger applied load";
  const metadata = { location: "node:N-140:UZ applied load", component: kind, coordinate_system: "global" };
  const entity = "support:SH-140";
  const names = { [entity]: { kind: "support" } };
  const basis = { ref_type: "combination", ref_id: "combination:U4B-RANGE-MAX" };
  const row = { id, entity_ref: entity, kind, basis_ref: basis, metadata, value, unit: "N", source_result_refs: sources };
  const meaning = "Positive force acts on the pipe along the support's named translational axis.";
  const sign = "Envelope. Maximum for this row, keeping the source sign. Different sources can govern each row. " +
    "An unsigned source has no direction. Do not infer a simultaneous load or shape. This convention applies only to signed sources. " + meaning;
  const group = "Check each row. Unsigned values have no direction. Different sources can govern different components. " +
    "The following applies only to signed values. " + meaning;
  const item = { ordinal, value, sources, sign, cells: [quantity, entity, "combination:" + basis.ref_id, metadata.location,
    "global", kind, "430.000", "N", "430 N", kind, id, sign] };
  const table = page({ rows: [item], names });
  const { props } = await client(() => table);
  const entry = { ordinal, row, si_unit: "N", si_value: value, shown: "430.000 N", si_shown: "430.000 N" };
  const array = { identity, current: true, quantity, sign: group, combine: "signed_component", place: "support", names };
  let reply = { ...entry, row: { ...row, value: -430 } };
  const session = { ...props.session, snapshot: () => props.snapshot,
    offered: new Map([...props.session.offered, ["read_view_array", service("Read")]]),
    send: async (name: string, text: string) => name === "read_view_array"
      ? { ...array, entries: [reply] } : props.session.send(name, text) };
  function Host() {
    const nav = useModelSelection(session, props.snapshot);
    return <>
      <output aria-label="Linked">{nav.request?.reading?.row?.value}</output>
      <ResultsPanel {...props} session={session} selected={nav.selected} onLocateResult={nav.locate}/>
    </>;
  }
  render(<Host/>);
  const selected = within(await ready()).getAllByRole("row")[1];
  fireEvent.click(selected);
  assert.match((await screen.findByLabelText("Result location")).textContent!, /disagree/);
  assert.equal(screen.getByLabelText("Linked").textContent, "");
  assert.equal(screen.getByLabelText("Shown value").textContent, entry.shown);
  assert.equal(selected.getAttribute("aria-selected"), "true");
  reply = entry;
  click("Show in model");
  await waitFor(() => assert.equal(screen.getByLabelText("Linked").textContent, "430"));
  assert.equal(screen.queryByLabelText("Result location"), null);
  for (const patch of [{ sign: " " }, { combine: "state" }, { combine: "separate" }]) {
    await assert.rejects(locateResult({ ...session, send: async () => ({
      ...array, ...patch, entries: [entry],
    }) }, table, item, 2), /disagree/);
  }
});
