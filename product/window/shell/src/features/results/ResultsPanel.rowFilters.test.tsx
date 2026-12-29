import { assert, click, client, example, fireEvent, page, ready, render, row, screen } from "./test/window.js";
import { ResultsPanel } from "./ResultsPanel.js";

example("clearing one row filter keeps the other filters, displayed units and order, even without a match", async () => {
  const sample = row();
  const cells = [...sample.cells];
  cells[1] = "'+Pier";
  cells[2] = "load_case:all";
  cells[6] = "-0.00237505";
  cells[7] = "m";
  const columns = page().columns.map(([key, label]) => [key === "unit" ? "si_unit" : key, label] as const);
  const { props, calls } = await client((_, { units, query }) => {
    if (units === "stored") return page();
    if (query.filter.text) return page({ columns, rows: [], total: 0 });
    return page({ columns, rows: [{ ...sample, cells }] });
  });
  render(<ResultsPanel {...props}/>);
  await ready();
  fireEvent.change(screen.getByLabelText("Display units"), { target: { value: "si" } });
  await ready();
  for (const action of ["This case", "This frame", "This quantity", "This entity", "Sort by Value"]) {
    click(action);
    await ready();
  }
  fireEvent.change(screen.getByLabelText("Search results"), { target: { value: "other" } });
  await ready();
  const active = {
    case: "load_case:all", frame: "model", kinds: ["global_nodal_displacement_y"], entities: ["+Pier"], text: "other",
  };
  const check = (filter: object) => {
    assert.ok(screen.getByText("No matching rows"));
    assert.equal(calls.at(-1)?.args.units, "si");
    assert.deepEqual(calls.at(-1)?.args.query, {
      offset: 0, limit: 8, sort: { column: "value", direction: "descending" }, filter,
    });
  };
  check(active);
  const remaining = new Map<string, unknown>(Object.entries(active));
  for (const [label, key, value] of [
    ["Case", "case", "load_case:all"], ["Entity", "entities", "+Pier"],
    ["Quantity", "kinds", "global_nodal_displacement_y"], ["Frame", "frame", "model"],
  ]) {
    assert.equal(screen.getByLabelText(label + " filter").textContent, value);
    click("Clear " + label.toLowerCase() + " filter");
    await ready();
    assert.equal(screen.queryByLabelText(label + " filter"), null);
    remaining.delete(key);
    check(Object.fromEntries(remaining));
  }
});
