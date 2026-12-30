import { assert, example, press, read, screen } from "../model-file/test/window.js";
import { cleanup, fireEvent } from "@testing-library/react";
import { prepareTable } from "../result-export/resultExportAdapter.js";
import { client, columns, firstView, page, row } from "../results/test/page.js";
import { mount, original, result, states } from "./fixture.js";

example("a saved solve keeps the ordinary table's signed and unsigned readings in both units", async () => {
  const signed = "+Y along the model axis.";
  const unsigned = "Absolute sum. Unsigned value with no direction. The components do not establish a simultaneous load or displaced shape.";
  const {solve, state, revision} = original;
  const {session} = await client((_, {units}) => {
    const si = units === "si";
    const rows = [signed, unsigned].map((sign, i) => {
      const cells = [...row(i).cells];
      cells[1] = "N-0";
      cells[2] = i ? "combination:sum" : "load_case:weight";
      cells[6] = si ? "0.00237505" : "2.37505";
      cells[7] = si ? "m" : "mm";
      cells[8] = "2.375046 mm";
      cells[11] = i ? sign : "'" + sign;
      return {ordinal:i, value:2.375046, cells, sign, sources:i ? ["row-0","row-A"] : []};
    });
    return page({identity:{solve,state,revision}, current:false, rows, total:rows.length,
      columns:columns.map(([key,title]) => [si && key === "unit" ? "si_unit" : key, title])});
  });
  const stored = await prepareTable(session, original, firstView());
  const si = await prepareTable(session, original, {...firstView(), units:"si"});
  const run = {...original, rows:2, cases:[...original.cases, {basis:"combination", id:"sum", result:{end:"solved"}}]};
  await mount(() => ({revision:1, states:[{...states[0], solves:[run]}]}), ({query}) => {
    const {selection, ...table} = query.units === "si" ? si : stored;
    return {...table, project_revision:1,
      names:{"N-0":{kind:"node",name:"Rack A, 'east' · +Y"}},
      places:{"N-0":{id:"N-0",metres:[1,2,3],shown_metres:["1.00000","2.00000","3.00000"]}}};
  });
  await read("Project history");
  press("Inspect solve 1.1");
  async function check(table:typeof stored, i:number) {
    const {cells, sign, value} = table.rows[i];
    assert.equal(value, 2.375046);
    assert.equal(cells[6] + " " + cells[7], table === si ? "0.00237505 m" : "2.37505 mm");
    assert.equal(await read("Result ID"), "row-" + i);
    assert.equal(await read("Solved entity"), "Rack A, 'east' · +Y · N-0");
    assert.equal(await read("Recorded value"), cells[6] + " " + cells[7]);
    assert.equal(await read("Source value"), "2.375046 mm");
    assert.equal(await read("Recorded sign"), sign);
    assert.equal(screen.getAllByText(sign).length, 1);
    if (i) assert.equal(await read("Source results"), "row-0, row-A");
    else assert.equal(screen.queryAllByLabelText("Source results").length, 0, "Unexpected source results");
  }
  await check(stored,0);
  fireEvent.click(screen.getByRole("button", {pressed:false}));
  await check(stored,1);
  fireEvent.change(screen.getByLabelText("Recorded units"), {target:{value:"si"}});
  await check(si,1);
  fireEvent.click(screen.getByRole("button", {pressed:false}));
  await check(si,0);
});

example("missing, repeated or substituted sign evidence invalidates the entire recorded page", async () => {
  const damage: Record<string, (page:ReturnType<typeof result>) => void> = {
    "old eleven fields": ({columns,rows}) => { columns.pop(); rows.forEach(row => row.cells.pop()); },
    "another field": ({columns}) => { columns[11] = ["other","Sign convention"]; },
    "repeated key": ({columns}) => { columns[10] = ["sign_convention","ID"]; },
    "wrong heading": ({columns}) => { columns[11] = ["sign_convention","Direction"]; },
    "swapped headings": ({columns}) => { columns[10] = ["id","Sign convention"]; columns[11] = ["sign_convention","ID"]; },
    "duplicate before sign": ({columns}) => { columns[10] = ["id","Sign convention"]; },
    "duplicate after sign": ({columns,rows}) => {
      columns[10] = columns[11];
      columns[11] = ["id","Sign convention"];
      for (const {cells} of rows) [cells[10],cells[11]] = [cells[11],cells[10]];
    },
    "extra field": ({columns,rows}) => { columns.push(["other","Other"]); rows.forEach(row => row.cells.push("")); },
    "wrong unit": ({columns}) => { columns[7] = ["si_unit","Unit"]; },
    "missing cell": ({rows}) => { rows.at(-1)!.cells.pop(); },
    "missing raw sign": ({rows}) => { Reflect.deleteProperty(rows.at(-1)!, "sign"); },
    "different sign": ({rows}) => { rows.at(-1)!.cells[11] = "Unsigned"; },
    "extra prefix": ({rows}) => { rows.at(-1)!.cells[11] = "''Signed in Y"; },
    "blank sign": ({rows}) => { rows.at(-1)!.sign = rows.at(-1)!.cells[11] = " "; },
  };
  for (const [fault, change] of Object.entries(damage)) {
    await mount(undefined, args => {
      const page = result(args);
      change(page);
      return page;
    });
    await read("Project history");
    press("Inspect solve 1.1");
    await screen.findByRole("alert");
    assert.equal(screen.queryAllByLabelText("Recorded sign").length, 0, fault);
    assert.equal(screen.queryAllByLabelText("Recorded value").length, 0, fault);
    cleanup();
  }
});

example("a stored page cannot stand in for SI and retry keeps the selected historical row", async () => {
  let wrong = true;
  const {sent} = await mount(undefined, args => {
    const page = result(args);
    assert.equal(page.rows[0].value, -0.4936472);
    if (wrong && args.query.units === "si") page.columns[7] = ["unit","Unit"];
    return page;
  });
  await read("Project history");
  press("Inspect solve 1.1");
  await read("Recorded rows");
  fireEvent.click(screen.getAllByRole("button", {pressed:false})[0]);
  assert.equal(await read("Result ID"), "reading-1");
  fireEvent.change(screen.getByLabelText("Recorded units"), {target:{value:"si"}});
  await screen.findByRole("alert");
  assert.equal(screen.queryAllByLabelText("Recorded sign").length, 0);
  assert.equal(screen.queryAllByLabelText("Recorded value").length, 0);
  wrong = false;
  press("Retry page");
  assert.equal(await read("Recorded value"), "-0.000493647 m");
  assert.equal(await read("Recorded sign"), "Signed in Y");
  assert.equal(await read("Result ID"), "reading-1");
  assert.deepEqual(sent.at(-1), sent.at(-2));
});
