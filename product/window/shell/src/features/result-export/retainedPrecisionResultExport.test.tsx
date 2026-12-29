import { within, example, assert, client, render, screen, ready, page, row, fireEvent, click } from "../results/test/window.js";
import { ResultsPanel } from "../results/ResultsPanel.js";

example("discarding a unit sort returns to the first page while a value sort keeps the current page", async () => {
  const {props, calls} = await client((_, {query, units}) => page({
    columns: page().columns.map(([key, title]) => [units === "si" && key === "unit" ? "si_unit" : key, title]),
    offset: query.offset, total: 10,
    rows: Array.from({length: Math.min(query.limit, 10 - query.offset)}, (_, i) => row(query.offset + i)),
  }));
  render(<ResultsPanel {...props}/>);
  await ready();
  for (const [column, units, expected] of [["Unit", "si", 0], ["Value", "stored", 8]] as const) {
    click("Sort by " + column);
    await ready();
    click("Next");
    await ready();
    assert.equal(calls.at(-1)?.args.query.offset, 8);
    fireEvent.change(screen.getByLabelText("Display units"), {target: {value: units}});
    await ready();
    assert.equal(calls.at(-1)?.args.query.offset, expected);
  }
});

example("the exact source stays visible as filters, units and displayed precision change", async () => {
  const {props,calls}=await client((_, {units}) => {
    const si = units === "si";
    const cells = [...row().cells];
    cells[3] = "";
    if (si) {
      cells[6] = "-0.00237505";
      cells[7] = "m";
    }
    return page({
      columns: page().columns.map(([key,title]) => [si && key === "unit" ? "si_unit" : key, title]),
      rows: [{...row(), cells}],
    });
  });
  render(<ResultsPanel {...props}/>);
  await ready();
  assert.equal(screen.getByLabelText("Location").textContent,"Unstated");
  assert.equal(screen.getByLabelText("Shown value").textContent,"-2.37505 mm");
  assert.ok(screen.getByText("-2.375046 mm",{selector:"dd"}));
  assert.ok(screen.getByText("6 significant digits"));
  assert.equal(screen.getByLabelText("Sign convention").textContent, "Positive along model Y.");
  const selected = within(await ready()).getByRole("row", {selected: true});
  assert.equal(within(selected).getAllByRole("cell")[11].textContent, "Positive along model Y.");
  const family = screen.getByLabelText("Result family") as HTMLSelectElement;
  assert.equal(family.value, "all");
  fireEvent.change(family,{target:{value:"reaction"}});
  await ready();
  assert.equal(calls.at(-1)?.args.query.filter.family,"reaction");
  assert.equal(family.value,"reaction");
  click("Sort by Unit");
  await ready();
  const units=screen.getByLabelText("Display units");
  fireEvent.change(units,{target:{value:"si"}});
  await ready();
  assert.equal(calls.at(-1)?.args.units,"si");
  assert.equal(calls.at(-1)?.args.query.sort,undefined);
  assert.equal(screen.getByLabelText("Shown value").textContent,"-0.00237505 m");
  assert.ok(screen.getByText("-2.375046 mm",{selector:"dd"}));
  click("Sort by Unit");
  await ready();
  assert.equal(calls.at(-1)?.args.query.sort.column,"si_unit");
  fireEvent.change(units,{target:{value:"stored"}});
  await ready();
  assert.equal(calls.at(-1)?.args.query.sort,undefined);
  fireEvent.change(units,{target:{value:"si"}});
  await ready();
  assert.equal(calls.at(-1)?.args.query.sort,undefined);
  click("Sort by Value");
  await ready();
  fireEvent.change(units,{target:{value:"stored"}});
  await ready();
  assert.equal(calls.at(-1)?.args.units,"stored");
  assert.equal(calls.at(-1)?.args.query.sort.direction,"descending");
  assert.equal(family.value,"reaction");
  click("Reset");
  await ready();
  assert.equal(family.value,"all");
});
