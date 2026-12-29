import { act, assert, click, client, example, fireEvent, identity, page, ready, render, row, screen, waitFor, within } from "./test/window.js";
import { ResultsPanel } from "./ResultsPanel.js";
import { service } from "../../test/session.js";
import { useModelSelection } from "../workspace/modelSelection.js";
import type { View } from "../result-export/csvTable.js";

// Why: Equal readings at one node in nine cases make a link by value or entity ambiguous.
async function open(current: boolean, delaySecond = false) {
  const rows = Array.from({length: 9}, (_, i) => {
    const item = row(i);
    return {...item, cells: item.cells.map((v, j) => j === 1 ? "N-7" : j === 2 ? "load_case:" + i : v)};
  });
  let release!: () => void;
  const held = new Promise<void>(resolve => { release = resolve; });
  const {props} = await client(async (_, {query, units}: {query: View; units: string}) => {
    const {filter, offset, limit, sort} = query;
    if (filter.text === "pending") await held;
    const matches = rows.filter(item => item.cells[10].includes(filter.text ?? ""));
    if (sort?.direction === "descending") matches.reverse();
    const slice = matches.slice(offset, offset + limit);
    const table = page({current, offset, total: matches.length, rows: slice});
    return units === "stored" ? table : {...table,
      columns: table.columns.map(([k, title]) => [k === "unit" ? "si_unit" : k, title]),
      rows: slice.map(item => ({...item, cells: item.cells.map((v, j) => j === 6 ? "-0.00237505" : j === 7 ? "m" : v)})),
    };
  });
  const snapshot = {...props.snapshot, view: {...props.snapshot.view!, revision: current ? 2 : 3},
    runs: props.snapshot.runs.map(run => ({...run, outcome: {...run.outcome!, current}}))};
  const session = {...props.session, snapshot: () => snapshot,
    offered: new Map([...props.session.offered, ["read_view_array", service("Read")]]),
    send: async (name: string, text: string) => {
      if (name !== "read_view_array") return props.session.send(name, text);
      const {basis, kind} = JSON.parse(text);
      const ordinal = Number(basis.ref_id);
      if (delaySecond && ordinal === 1) await held;
      return {identity, current, place: "node", quantity: "Displacement Y", entries: [
        {ordinal, row: {id: "row-" + ordinal, kind, entity_ref: "N-7", basis_ref: basis}},
      ]};
    },
  };
  function Window({mount}: {mount: number}) {
    const nav = useModelSelection(session, snapshot);
    return <>
      <button onClick={() => nav.pick({kind: "node", id: "live"})}>Pick live node</button>
      <button onClick={nav.returnToModel}>Dismiss</button>
      <button onClick={() => nav.request && nav.locate({...nav.request})}>Follow again elsewhere</button>
      <output aria-label="Live">{nav.selected?.id}</output>
      <output aria-label="Drawing">{nav.request?.key.id}</output>
      <output aria-label="Label">{nav.request?.reading?.ordinal}</output>
      <output aria-label="Linked value">{nav.request?.reading?.value}</output>
      <ResultsPanel key={mount} {...props} session={session} snapshot={snapshot}
        selected={nav.selected} onLocateResult={nav.locate}/>
    </>;
  }
  const ui = render(<Window mount={1}/>);
  if (!current) click("Pick live node");
  fireEvent.click(within(await ready()).getAllByRole("row")[1]);
  await waitFor(() => assert.equal(read("Label"), "0"));
  return {release, remount: () => ui.rerender(<Window mount={2}/>)};
}

const read = (label: string) => screen.getByLabelText(label).textContent;
async function change(value: string, label = "Search results") {
  fireEvent.change(screen.getByLabelText(label), {target: {value}});
  await ready();
}

for (const current of [true, false]) {
  const age = current ? "current" : "earlier";
  for (const action of ["filter", "empty", "page", "sort"]) {
    example(age + " drawing loses only its table label after exclusion by " + action, async () => {
      await open(current);
      await change("row-");
      click("Sort by ID");
      await ready();
      assert.equal(read("Label"), "0");
      if (action === "filter") await change("row-8");
      if (action === "empty") await change("absent");
      if (action === "page" || action === "sort") {
        click(action === "page" ? "Next" : "Sort by ID");
        await ready();
      }
      if (action === "empty") assert.equal(read("Result rows"), "No matching rows");
      else assert.equal(read("Case"), "load_case:8");
      assert.equal(read("Label"), "");
      assert.equal(read("Drawing"), "N-7");
      assert.equal(read("Live"), current ? "N-7" : "live");
      click("Reset");
      await ready();
      await change("si", "Display units");
      assert.equal(read("Label"), "");
    });
  }

  example(age + " exclusion while the next row is still loading retires the last confirmed label", async () => {
    const {release} = await open(current, true);
    fireEvent.click(within(await ready()).getAllByRole("row")[2]);
    assert.equal(read("Case"), "load_case:1");
    await change("absent");
    assert.equal(read("Label"), "");
    await act(async () => release());
    assert.equal(read("Label"), "");
    assert.equal(read("Drawing"), "N-7");
    assert.equal(read("Live"), current ? "N-7" : "live");
  });

  example(age + " exclusion cannot retire a newer link to the very same row", async () => {
    const {release} = await open(current);
    fireEvent.change(screen.getByLabelText("Search results"), {target: {value: "pending"}});
    click("Follow again elsewhere");
    await act(async () => release());
    await ready();
    assert.equal(read("Result rows"), "No matching rows");
    assert.equal(read("Label"), "0");
  });

  example(age + " label cannot be dismissed by an unmounted page", async () => {
    const {release, remount} = await open(current);
    await change("si", "Display units");
    await waitFor(() => assert.equal(read("Linked value"), "-0.00237505 m"));
    fireEvent.change(screen.getByLabelText("Search results"), {target: {value: "pending"}});
    remount();
    await ready();
    fireEvent.click(within(await ready()).getAllByRole("row")[2]);
    await waitFor(() => assert.equal(read("Label"), "1"));
    await act(async () => release());
    assert.equal(read("Label"), "1");
    click("Dismiss");
    await change("absent");
    assert.equal(read("Drawing"), "");
    assert.equal(read("Label"), "");
  });
}
