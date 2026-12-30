import { example, assert, client, render, screen, ready, fireEvent, page, row, click, within } from "./test/window.js";
import { ResultsPanel } from "./ResultsPanel.js";

example("the selection identifies the component even when reactions share a quantity and place", async () => {
  const rows = ["Fy", "Mz", ""].map((component, index) => ({
    ...row(index),
    sign: "The support acts on the pipe.",
    cells: ["Support reaction component", "fixed", "load_case:east", "node", "global", component,
      "-700.000", index === 0 ? "N" : "N*m", "-700", "support_reaction_component_v2", "row-" + index, "The support acts on the pipe."],
  }));
  const {props} = await client(() => page({rows, total:rows.length}));
  render(<ResultsPanel {...props}/>);
  const [, force, moment, unnamed] = within(await ready()).getAllByRole("row");
  const component = () => screen.getByLabelText("Component").textContent;
  assert.equal(component(), "Fy");
  assert.equal(screen.getByLabelText("Sign convention").textContent, rows[0].sign);
  fireEvent.click(moment);
  assert.equal(component(), "Mz");
  fireEvent.click(unnamed);
  assert.equal(component(), "Unstated");
  fireEvent.click(force);
  assert.equal(component(), "Fy");
});

example("navigate signed rows by position, by click and by arrows and move through native pages", async () => {
  const {props,calls} = await client((_, {query}) => page({
    total:10, offset:query.offset,
    rows:Array.from({length: Math.min(8,10-query.offset)}, (_,i) => row(query.offset+i)),
  }));
  render(<ResultsPanel {...props}/>);
  const table = await ready();
  assert.equal(screen.getByLabelText("Quantity").textContent,"Nodal displacement Y");
  assert.equal(screen.getByLabelText("Sign convention").textContent,"Positive along model Y.");
  assert.equal(screen.getByLabelText("Frame").textContent,"model");
  assert.equal(screen.getByLabelText("Location").textContent,"node");
  assert.equal(screen.getByLabelText("Case").textContent,"load_case:A");
  assert.equal(screen.getByText("Result", {selector:"dt"}).nextElementSibling?.textContent,"row-0");
  assert.equal(screen.getByText("State", {selector:"dt"}).nextElementSibling?.textContent,"state-2");
  assert.ok(screen.queryByText("Sources", {selector:"dt"}) === null);
  assert.equal(within(table).getAllByRole("row").length,9);
  assert.ok(screen.getByText("1–8 of 10"));
  assert.ok(screen.getByText("Previous").hasAttribute("disabled"));
  assert.ok(!screen.getByText("Next").hasAttribute("disabled"));
  const rows = within(table).getAllByRole("row").slice(1);
  assert.equal(rows[0].tabIndex,0);
  assert.equal(rows[1].tabIndex,-1);
  assert.equal(rows[0].getAttribute("aria-selected"),"true");
  assert.equal(rows[1].getAttribute("aria-selected"),"false");
  fireEvent.click(rows[2]);
  assert.equal(rows[0].getAttribute("aria-selected"),"false");
  assert.equal(rows[2].getAttribute("aria-selected"),"true");
  assert.equal(screen.getByLabelText("Entity").textContent,"N-2");
  const moved: unknown[] = [];
  rows[3].scrollIntoView = options => moved.push(options);
  assert.equal(fireEvent.keyDown(rows[2], {key:"ArrowDown"}),false);
  assert.equal(screen.getByLabelText("Entity").textContent, "N-3");
  assert.deepEqual(moved, [{block: "nearest"}]);
  assert.ok(document.activeElement === rows[3]);
  fireEvent.keyDown(rows[3], {key:"ArrowUp"});
  assert.equal(screen.getByLabelText("Entity").textContent, "N-2");
  assert.ok(document.activeElement === rows[2]);
  assert.equal(fireEvent.keyDown(rows[2], {key:"Tab"}),true);
  assert.ok(document.activeElement === rows[2]);
  fireEvent.keyDown(rows[0], {key:"ArrowUp"});
  assert.ok(document.activeElement === rows[2]);
  click("Next");
  await ready();
  assert.equal(calls.at(-1)?.args.query.offset,8);
  assert.equal(screen.getByLabelText("Entity").textContent,"N-8");
  assert.ok(screen.getByText("9–10 of 10"));
  assert.ok(screen.getByText("Next").hasAttribute("disabled"));
  assert.ok(screen.queryByText("N-1") === null);
  click("Previous");
  await ready();
  assert.equal(calls.at(-1)?.args.query.offset,0);
  assert.equal(screen.getByLabelText("Entity").textContent,"N-2");
});
