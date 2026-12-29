import { act, assert, click, client, example, fireEvent, identity, page, ready, render, screen, view, waitFor, within } from "./test/window.js";
import { service } from "../../test/session.js";
import { useModelSelection } from "../workspace/modelSelection.js";
import { ResultsPanel } from "./ResultsPanel.js";
import { locateResult } from "./locateResult.js";

const kind = "support_reaction_component_v2";
const sign = "The support acts on the pipe at the attached node. Positive force follows the named model axis and a positive couple follows the right-hand rule about it.";
const basis = { ref_type: "load_case", ref_id: "back" };
const quantity = "Support reaction component";
const metadata = { component: "Mz", coordinate_system: "global", location: "node" };
const source = { id: "moment", entity_ref: "fixed", kind, basis_ref: basis, value: -240, unit: "N*m", metadata };
const reading = { ordinal: 17, row: source, shown: "-240.000 N*m", si_shown: "-240.000 N*m" };
const array = { identity, current: false, place: "support", quantity, sign, combine: "signed_component", entries: [reading] };
const moment = { ordinal: 17, value: -240, sign, sources: [],
  cells: [quantity, "fixed", "load_case:back", "node", "global", "Mz", "-240.000", "N*m", "-240 N*m", kind, "moment", sign] };
const force = { ordinal: 13, value: 120, sign, sources: [],
  cells: [quantity, "fixed", "load_case:back", "node", "global", "Fy", "120.000", "N", "120 N", kind, "force", sign] };
const earlier = page({ current: false, rows: [force, moment], total: 2 });

example("an earlier reaction with reused identifiers must match the solved component and signed reading", async () => {
  const { session } = await client();
  const locate = (reply: object) => locateResult({ ...session, send: async () => reply }, earlier, moment, 3);
  const link = await locate(array);
  assert.deepEqual(link?.source, identity);
  assert.deepEqual(link?.key, { kind: "support", id: "fixed" });
  assert.deepEqual(link?.basis, basis);
  assert.equal(link?.reading?.ordinal, 17);
  assert.equal(link?.reading?.value, "-240.000 N*m");
  for (const other of [
    { identity: { ...identity, revision: 3 } }, { identity: { ...identity, state: "edited" } },
    { identity: { ...identity, solve: "other" } }, { current: true },
    { entries: [reading, reading] }, { entries: [{ ...reading, ordinal: 13 }] },
    { entries: [{ ...reading, row: { ...source, basis_ref: { ...basis, ref_id: "out" } } }] },
    { entries: [{ ...reading, row: { ...source, value: 240 } }] },
    { entries: [{ ...reading, shown: "240.000 N*m" }] }, { sign: "Unsigned magnitude" }, { place: "node" },
    ...[{ component: "My" }, { coordinate_system: "local" }, { location: "other" }].map(change =>
      ({ entries: [{ ...reading, row: { ...source, metadata: { ...metadata, ...change } } }] })),
  ]) await assert.rejects(locate({ ...array, ...other }), /different solves|missing or ambiguous|disagree/);
});

example("the raw reaction and rounded SI reading keep a legacy ID and a case containing a colon", async () => {
  const { session } = await client();
  const cells = [...moment.cells];
  cells[2] = "load_case:case:back";
  cells[8] = "-240.00003 N*m";
  cells[10] = "'-legacy";
  const item = { ...moment, cells, value: -240.00003 };
  const table = page({ rows: [item], columns: earlier.columns.map(([key, title]) =>
    [key === "unit" ? "si_unit" : key, title] as const) });
  const row = { ...source, id: "-legacy", value: item.value, basis_ref: { ...basis, ref_id: "case:back" } };
  const lookup = (si_shown: string) => locateResult({ ...session, send: async () => ({
    ...array, current: true, entries: [{ ...reading, row, si_shown }],
  }) }, table, item, 2);
  const target = await lookup("-240.000 N*m");
  assert.deepEqual(target?.basis, row.basis_ref);
  assert.equal(target?.reading?.row?.value, item.value);
  await assert.rejects(lookup("240.000 N*m"), /disagree/);
  assert.equal(await locateResult({ ...session, send: async () => assert.fail("No array needed") },
    table, { ...item, value: null }, 2), undefined);
});

example("a stale earlier support lookup cannot clear the edited model's selection or reopen a dismissed reading", async () => {
  const { props } = await client(() => earlier);
  const snapshot = { ...props.snapshot, view: view(3),
    runs: props.snapshot.runs.map(run => ({ ...run, outcome: { ...run.outcome!, current: false } })) };
  const pending: ((reply: unknown) => void)[] = [];
  const session = { ...props.session, snapshot: () => snapshot,
    offered: new Map([...props.session.offered, ["read_view_array", service("Read")]]),
    send: async (name: string, text: string, expected?: object) => {
      if (name !== "read_view_array") return props.session.send(name, text);
      assert.deepEqual(JSON.parse(text), { solve: identity.solve, revision: 2, kind, basis });
      assert.deepEqual(expected, { model: 3 });
      return new Promise(resolve => pending.push(resolve));
    },
  };
  function Window() {
    const nav = useModelSelection(session, snapshot);
    return <>
      <button onClick={() => nav.pick({ kind: "node", id: "b" })}>Pick live node</button>
      <button onClick={nav.returnToModel}>Return to model</button>
      <output aria-label="Current selection">{nav.selected?.id}</output>
      <output aria-label="Drawing reading">{nav.request?.reading?.component}</output>
      <ResultsPanel {...props} session={session} snapshot={snapshot} selected={nav.selected} onLocateResult={nav.locate}/>
    </>;
  }
  render(<Window/>);
  const target = within(await ready()).getAllByRole("row")[2];
  const check = (component = "") => {
    assert.equal(screen.getByLabelText("Current selection").textContent, "b");
    assert.equal(screen.getByLabelText("Drawing reading").textContent, component);
  };
  const answer = async (reply: unknown) => act(async () => pending.shift()!(reply));
  click("Pick live node");
  fireEvent.click(target);
  await answer({ ...array, current: true });
  assert.ok(screen.getByText(/different solves/));
  check();
  fireEvent.click(target);
  await answer(array);
  check("Mz");
  fireEvent.click(target);
  await answer({ ...array, entries: [] });
  check();
  fireEvent.click(target);
  await answer(array);
  check("Mz");
  fireEvent.click(target);
  click("Return to model");
  await answer(array);
  check();
  fireEvent.click(target);
  await answer({ ...array, entries: [] });
  await waitFor(() => assert.ok(screen.getByText(/missing or ambiguous/)));
  check();
});

example("a case-level iteration count has no drawing location and leaves the live edit selected", async () => {
  const count = "nonlinear_support_active_set_iteration_count";
  const statement = "A count of completed iterations or remaining state changes, as labelled.";
  const item = { ordinal: 2, value: 3, sign: statement, sources: [], cells: [
    "Nonlinear support active set iteration count", "nonlinear_supports", "load_case:back", "load_case",
    "solver_iteration", "active_set_iteration_count", "3.00000", "count", "3 count", count, "iterations", statement,
  ] };
  const { props } = await client(() => page({ current: false, rows: [item] }));
  const snapshot = { ...props.snapshot, view: view(3),
    runs: props.snapshot.runs.map(run => ({ ...run, outcome: { ...run.outcome!, current: false } })) };
  const session = { ...props.session, snapshot: () => snapshot,
    offered: new Map([...props.session.offered, ["read_view_array", service("Read")]]),
    send: async (name: string, text: string) => name === "read_view_array" ? {
      identity, current: false, place: "case", quantity: item.cells[0], sign: statement, combine: "separate",
      entries: [{ ordinal: 2, row: { id: "iterations", kind: count, entity_ref: "nonlinear_supports",
        basis_ref: basis, value: 3, unit: "count" }, shown: "3.00000 count" }],
    } : props.session.send(name, text),
  };
  function Window() {
    const nav = useModelSelection(session, snapshot);
    return <>
      <button onClick={() => nav.pick({ kind: "support", id: "fixed" })}>Pick edited support</button>
      <output aria-label="Current selection">{nav.selected?.id}</output>
      <ResultsPanel {...props} session={session} snapshot={snapshot} selected={nav.selected} onLocateResult={nav.locate}/>
    </>;
  }
  render(<Window/>);
  await ready();
  click("Pick edited support");
  click("Show in model");
  await screen.findByText("This reading has no location on the drawing.");
  assert.equal(screen.getByLabelText("Current selection").textContent, "fixed");
});
