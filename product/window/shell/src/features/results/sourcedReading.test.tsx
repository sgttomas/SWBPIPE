import { act, assert, click, client, example, fireEvent, identity, page, ready, render, screen, view, waitFor, within } from "./test/window.js";
import { service } from "../../test/session.js";
import { useModelSelection } from "../workspace/modelSelection.js";
import { ResultsPanel } from "./ResultsPanel.js";
import { locateResult } from "./locateResult.js";

// Why: Node B in the supplied skew combination has two signed Y operands and a different SI unit.
const ordinal = 266;
const basis = { ref_type: "combination", ref_id: "C_SIGNED" };
const metadata = { location: "node", component: "nodal_displacement_y", coordinate_system: "global" };
const sources = ["result:disp:B:uy", "result:loadcase:case-b:disp:B:uy"];
const row = {
  id: "result:combination:C_SIGNED:disp:B:uy", entity_ref: "B", basis_ref: basis, metadata,
  kind: "global_nodal_displacement_y", value: -0.0026470282431158556, unit: "mm", source_result_refs: sources,
};
const close = -0.002647028243115856;
const entry = { ordinal, row, shown: "-0.00264703 mm", si_shown: "-2.64703e-6 m", si_unit: "m", si_value: row.value / 1000 };
const quantity = "Nodal displacement Y";
const sign = "Linear combination of factored values.";
const array = { identity, current: true, place: "node", quantity, entries: [entry], combine: "signed_component",
  sign: "Check each row. Unsigned values have no direction. Different sources can govern different components. " +
    "The following applies only to signed values. Positive along model Y." };

function table(si: boolean) {
  const item = { ordinal, value: row.value, sign, sources, cells: [
    quantity, "B", "combination:C_SIGNED", "node", "global", "nodal_displacement_y",
    si ? "-2.64703e-6" : "-0.00264703", si ? "m" : "mm", row.value + " mm", row.kind, row.id, sign,
  ] };
  return page({ rows: [item], columns: page().columns.map(([key, title]) =>
    [si && key === "unit" ? "si_unit" : key, title] as const) });
}

for (const si of [false, true]) {
  example("a sourced displacement must match the exact reading in " + (si ? "SI" : "stored units"), async () => {
    const { session } = await client();
    const t = table(si), item = t.rows[0];
    const lookup = (record: object, change: object = {}) => locateResult({ ...session, send: async () => ({
      ...array, entries: [{ ...entry, ...change, row: { ...row, ...record } }],
    }) }, t, item, 2);
    assert.equal((await lookup({}))?.reading?.value, si ? entry.si_shown : entry.shown);
    assert.notEqual(close, row.value);
    assert.equal(close.toPrecision(6), row.value.toPrecision(6));
    await assert.rejects(lookup({ value: close }, { si_value: close / 1000 }), /disagree/);
    for (const record of [
      { value: -row.value }, { unit: "m" }, { source_result_refs: undefined }, { source_result_refs: [] },
      { source_result_refs: [...sources].reverse() }, { source_result_refs: [sources[0]] },
      { source_result_refs: ["result:disp:B:ux", sources[1]] },
      ...[{ location: "end_i" }, { component: "X" }, { coordinate_system: "local" }].map(m => ({ metadata: { ...metadata, ...m } })),
    ]) await assert.rejects(lookup(record), /disagree/);
    await assert.rejects(lookup({}, si ? { si_shown: "1.00000 m" } : { shown: "1.00000 mm" }), /disagree/);
    if (si) await assert.rejects(lookup({}, { si_unit: "mm" }), /disagree/);
    await assert.rejects(locateResult({ ...session, send: async () => array }, t, { ...item, sources: [] }, 2), /disagree/);
    await assert.rejects(lookup({ basis_ref: { ...basis, ref_id: "C_ABS" } }), /missing or ambiguous/);
    await assert.rejects(lookup({}, { ordinal: ordinal + 1 }), /missing or ambiguous/);
  });
}

example("an unsigned magnitude keeps its three immediate sources without inventing a frame", async () => {
  const { session } = await client();
  const id = "result:combination:C_SIGNED:disp:B";
  const refs = ["ux", "uy", "uz"].map(axis => id + ":" + axis);
  const magnitude = { id, kind: "displacement_magnitude", entity_ref: "B", basis_ref: basis,
    value: 0.00448029035219333, unit: "mm", source_result_refs: refs };
  const label = "Displacement magnitude";
  const meaning = "Unsigned length of the node translation vector.";
  const item = { ordinal: 261, value: magnitude.value, sign: meaning, sources: refs, cells: [
    label, "B", "combination:C_SIGNED", "", "unstated", "", "0.00448029", "mm",
    magnitude.value + " mm", magnitude.kind, id, meaning,
  ] };
  const reply = { ...array, quantity: label, combine: "magnitude",
    sign: meaning + " Do not infer a simultaneous load or shape.", entries: [
    { ordinal: 261, row: magnitude, shown: "0.00448029 mm", si_shown: "4.48029e-6 m", si_value: magnitude.value / 1000, si_unit: "m" },
  ] };
  const lookup = (ids: string[]) => locateResult({ ...session, send: async () => reply },
    page({ rows: [item] }), { ...item, sources: ids }, 2);
  const target = await lookup(refs);
  assert.equal(target?.reading?.frame, "unstated");
  assert.equal(target?.reading?.component, "");
  assert.equal(target?.reading?.station, "");
  await assert.rejects(lookup(sources), /disagree/);
});

example("a sourced zero retains its sign through SI conversion", async () => {
  const { session } = await client();
  const t = table(true);
  const cells = [...t.rows[0].cells];
  cells[6] = "-0.00000";
  cells[8] = "-0 mm";
  const item = { ...t.rows[0], value: -0, cells };
  const lookup = (value: number, converted: number) => locateResult({ ...session, send: async () => ({
    ...array, entries: [{ ...entry, shown: "-0.00000 mm", si_shown: "-0.00000 m",
      si_value: converted, row: { ...row, value } }],
  }) }, t, item, 2);
  assert.equal((await lookup(-0, -0))?.reading?.value, "-0.00000 m");
  await assert.rejects(lookup(0, -0), /disagree/);
  await assert.rejects(lookup(-0, 0), /disagree/);
});

for (const earlier of [false, true]) {
  example("a refused " + (earlier ? "earlier" : "current") + " source link keeps the number and offers a retry", async () => {
    const { props } = await client((_, args) => ({ ...table(args.units === "si"), current: !earlier }));
    const revision = earlier ? 3 : 2;
    const snapshot = { ...props.snapshot, view: view(revision), runs: props.snapshot.runs.map(run =>
      ({ ...run, outcome: { ...run.outcome!, current: !earlier } })) };
    let reply = entry, calls = 0;
    const session = { ...props.session, snapshot: () => snapshot,
      offered: new Map([...props.session.offered, ["read_view_array", service("Read")]]),
      send: async (name: string, text: string, expected?: object) => {
        if (name !== "read_view_array") return props.session.send(name, text);
        calls++;
        assert.deepEqual(JSON.parse(text), { solve: identity.solve, revision: 2, kind: row.kind, basis });
        assert.deepEqual(expected, { model: revision });
        return { ...array, current: !earlier, entries: [reply] };
      } };
    function Host() {
      const nav = useModelSelection(session, snapshot);
      return <>
        <button onClick={() => nav.pick({ kind: "node", id: "live" })}>Live pick</button>
        <output aria-label="Picked">{nav.selected?.id}</output>
        <output aria-label="Linked">{nav.request?.reading?.value}</output>
        <ResultsPanel {...props} session={session} snapshot={snapshot}
          selected={nav.selected} onLocateResult={nav.locate}/>
      </>;
    }
    render(<Host/>);
    if (earlier) click("Live pick");
    const chosen = within(await ready()).getAllByRole("row")[1];
    await act(async () => fireEvent.click(chosen));
    const read = (k: string) => screen.getByLabelText(k).textContent;
    assert.equal(read("Linked"), entry.shown);
    for (const si of [false, true]) {
      const shown = si ? entry.si_shown : entry.shown;
      if (si) {
        fireEvent.change(screen.getByLabelText("Display units"), { target: { value: "si" } });
        await ready();
        await waitFor(() => assert.equal(read("Linked"), shown));
      }
      reply = { ...entry, row: { ...row, source_result_refs: [...sources].reverse() } };
      click("Show in model");
      await waitFor(() => assert.equal(read("Linked"), ""));
      assert.match(read("Result location")!, /disagree/);
      assert.equal(read("Picked"), earlier ? "live" : "");
      assert.equal(within(await ready()).getAllByRole("row")[1].getAttribute("aria-selected"), "true");
      assert.equal(read("Shown value"), shown);
      reply = entry;
      click("Show in model");
      await waitFor(() => assert.equal(read("Linked"), shown));
      assert.equal(screen.queryByLabelText("Result location"), null);
    }
    assert.equal(calls, 6);
  });
}

for (const model of [false, true]) {
  example("a sourced bend " + (model ? "input" : "case stress") + " requires the declared sign", async () => {
    const { session } = await client();
    const entity = "component:5:elbow";
    const names = { [entity]: { kind: "bend", member: "elbow" } };
    const kind = model ? "curved_bend_macro_element_review" : "component_equal_factor_intensified_bending_stress_v1";
    const label = model ? "Curved bend macro element review" : "Component equal factor intensified bending stress";
    const convention = model ? "The value is the entered flexibility factor for the bend." :
      "Nonnegative bending stress magnitude at the stated end or governing station, with the published intensification factors.";
    const unit = model ? "unitless" : "Pa";
    const location = model ? "elbow" : "end_i";
    const frame = model ? "component_local_preview" : "pipe_section";
    const component = model ? "curved_bend_flexibility" : "equal_factor_intensified_bending_stress";
    const refs = model ? ["result:bend:input:1"] : ["result:moment:elbow:my:end-i", "result:moment:elbow:mz:end-i"];
    const raw = { id: "bend-result", kind, entity_ref: entity, value: 2, unit, source_result_refs: refs,
      basis_ref: model ? undefined : { ref_type: "load_case", ref_id: "case:A" },
      metadata: { location, coordinate_system: frame, component } };
    const item = { ordinal: 0, value: 2, sign: convention, sources: refs, cells: [
      label, entity, model ? "unstated" : "load_case:case:A", location, frame, component,
      "2.00000", unit, "2 " + unit, kind, raw.id, convention,
    ] };
    const shown = "2.00000 " + unit;
    const t = page({ names, rows: [item], columns: table(true).columns });
    const lookup = (statement: string, siValue = 2) => locateResult({ ...session, send: async () => ({
      identity, current: true, place: "member", names, quantity: label, sign: statement,
      entries: [{ ordinal: 0, row: raw, shown, si_shown: shown, si_value: siValue, si_unit: unit }],
    }) }, t, item, 2);
    assert.deepEqual((await lookup(convention))?.key, { kind: "bend", id: "elbow" });
    await assert.rejects(lookup(convention, 2.0000001), /disagree/);
    await assert.rejects(lookup("Positive is compression."), /disagree/);
  });
}

example("a known table node cannot become a support when the array omits names", async () => {
  const { session } = await client();
  const t = { ...table(false), names: { B: { kind: "node" } } };
  const lookup = (place: string) => locateResult({ ...session, send: async () => ({ ...array, place }) }, t, t.rows[0], 2);
  assert.deepEqual((await lookup("node"))?.key, { kind: "node", id: "B" });
  await assert.rejects(lookup("support"), /no matching record/);
});

example("a sourced SI reading rejects an inverted sign but permits conversion underflow", async () => {
  const { session } = await client();
  const t = table(true);
  const lookup = (value: number, source: string, siValue: number, shown: string) => {
    const cells = [...t.rows[0].cells];
    cells[6] = shown;
    cells[8] = source;
    const item = { ...t.rows[0], value, cells };
    const reading = { ...entry, row: { ...row, value }, si_value: siValue, si_shown: shown + " m" };
    return locateResult({ ...session, send: async () => ({ ...array, sign: "Group convention", entries: [reading] }) }, t, item, 2);
  };
  const tiny = "-0." + "0".repeat(323) + "5";
  assert.equal(Number(tiny), -Number.MIN_VALUE);
  assert.equal((await lookup(-Number.MIN_VALUE, tiny + " mm", -0, "-0.00000"))?.reading?.value, "-0.00000 m");
  // Why: The native conversion can add a zero offset after scaling a negative subnormal to zero.
  assert.equal((await lookup(-Number.MIN_VALUE, tiny + " mm", 0, "0.00000"))?.reading?.value, "0.00000 m");
  await assert.rejects(lookup(-Number.MIN_VALUE, tiny + " mm", 0, "-0.00000"), /disagree/);
  await assert.rejects(lookup(-Number.MIN_VALUE, tiny + " mm", -0, "0.00000"), /disagree/);
  await assert.rejects(lookup(row.value, row.value + " mm", -0, "-2.64703e-6"), /disagree/);
  for (const source of [close + " mm", row.value + " m", " mm"]) {
    await assert.rejects(lookup(row.value, source, entry.si_value, "-2.64703e-6"), /disagree/);
  }
  await assert.rejects(lookup(row.value, row.value + " mm", -entry.si_value, "-2.64703e-6"), /disagree/);
});

example("switching to SI clears a contradictory link until a successful retry", async () => {
  const { props } = await client((_, args) => table(args.units === "si"));
  let reply = entry;
  const session = { ...props.session, snapshot: () => props.snapshot,
    offered: new Map([...props.session.offered, ["read_view_array", service("Read")]]),
    send: async (name: string, text: string) => name === "read_view_array"
      ? { ...array, entries: [reply] } : props.session.send(name, text) };
  function Host() {
    const nav = useModelSelection(session, props.snapshot);
    return <>
      <output aria-label="Linked">{nav.request?.reading?.value}</output>
      <ResultsPanel {...props} session={session} selected={nav.selected} onLocateResult={nav.locate}/>
    </>;
  }
  render(<Host/>);
  const selected = async () => within(await ready()).getAllByRole("row")[1];
  const linked = () => screen.getByLabelText("Linked").textContent;
  fireEvent.click(await selected());
  await waitFor(() => assert.equal(linked(), entry.shown));
  reply = { ...entry, si_value: -entry.si_value };
  fireEvent.change(screen.getByLabelText("Display units"), { target: { value: "si" } });
  assert.match((await screen.findByLabelText("Result location")).textContent!, /disagree/);
  assert.equal(linked(), "");
  assert.equal((await selected()).getAttribute("aria-selected"), "true");
  assert.equal(screen.getByLabelText("Shown value").textContent, entry.si_shown);
  reply = entry;
  click("Show in model");
  await waitFor(() => assert.equal(linked(), entry.si_shown));
  assert.equal(screen.queryByLabelText("Result location"), null);
});

example("member and connector places require compatible solved records", async () => {
  const { session } = await client();
  const t = table(false);
  const lookup = (place: string, kind: string) => {
    const names = { B: { kind } };
    return locateResult({ ...session, send: async () => ({ ...array, names, place }) }, { ...t, names }, t.rows[0], 2);
  };
  for (const place of ["member", "connector"]) {
    for (const kind of ["node", "support", "case", "section", "project"]) {
      await assert.rejects(lookup(place, kind), /disagree/);
    }
    assert.equal((await lookup(place, "expansion_joint"))?.key.kind, "expansion_joint");
  }
  await assert.rejects(lookup("connector", "pipe"), /disagree/);
  assert.equal((await lookup("member", "pipe"))?.key.kind, "pipe");
});
