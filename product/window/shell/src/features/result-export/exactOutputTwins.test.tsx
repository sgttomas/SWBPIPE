import { example, assert, client, render, screen, ready, page, row, fireEvent, click } from "../results/test/window.js";
import { ResultsPanel } from "../results/ResultsPanel.js";

example("CSV text markers are visible and filters keep the original identifiers", async () => {
  const cells = [...row().cells];
  cells[1] = "'-N1";
  cells[2] = "'@type:case";
  cells[9] = "''kind";
  const {props, calls} = await client(() => page({rows: [{...row(), cells}]}));
  render(<ResultsPanel {...props}/>);
  await ready();
  assert.equal(screen.getByLabelText("Entity").textContent, "'-N1");
  assert.ok(screen.getByText(/initial apostrophe/));
  for (const label of ["This entity", "This case", "This quantity"]) {
    click(label);
    await ready();
  }
  assert.deepEqual(calls.at(-1)?.args.query.filter,
    {entities: ["-N1"], case: "@type:case", kinds: ["'kind"]});
});

example("two signed readings sharing a local id keep their own case and source", async () => {
  const first = { ...row(6), sources:["base load"] };
  const other = { ...row(7), sources:["base load","wind"],
    cells:first.cells.map((value,i)=> i===2?"combination:W1":i===1?"N-7":value) };
  const {props, calls}=await client(()=>page({total:2,rows:[first,other]}));
  render(<ResultsPanel {...props}/>);
  await ready();
  assert.equal(screen.queryAllByText(/initial apostrophe/).length, 0);
  assert.equal(screen.getByText("Sources", {selector:"dt"}).nextElementSibling?.textContent,"base load");
  fireEvent.click(screen.getByText("N-7"));
  assert.equal(screen.getByLabelText("Case").textContent,"combination:W1");
  assert.ok(screen.getByText("base load, wind"));
  click("This case");
  await ready();
  assert.equal(calls.at(-1)?.args.query.filter.case,"combination:W1");
  click("This entity");
  await ready();
  click("This quantity");
  await ready();
  assert.deepEqual(calls.at(-1)?.args.query.filter,
    {case:"combination:W1", entities:["N-7"], kinds:["global_nodal_displacement_y"]});
  click("Reset");
  await ready();
  assert.equal(screen.getByLabelText("Case").textContent,"load_case:A");
  assert.deepEqual(calls.at(-1)?.args.query.filter,{});
});
