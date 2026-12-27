import { example, assert, client, render, screen, ready, page, row, click, fireEvent, within } from "./test/window.js";
import { ResultsPanel } from "./ResultsPanel.js";

example("all displayed headers order the selection natively without re-ranking rows on the page", async () => {
  const {props, calls} = await client(() => page({total:2,rows:[row(4),row(1)]}));
  render(<ResultsPanel {...props}/>);
  for (const [column,title] of page().columns) {
    for (const index of [0,1]) {
      const table = await ready();
      const head = within(table).getByRole("button",{name:"Sort by " + title});
      if (index === 0) assert.equal(head.textContent, title + " ↕");
      fireEvent.click(head);
      await ready();
      const numeric = ["value","source_value"].includes(column);
      const direction = numeric === (index === 0) ? "descending" : "ascending";
      assert.deepEqual(calls.at(-1)?.args.query.sort, {column,direction});
      const active = screen.getByRole("button",{name:"Sort by " + title});
      assert.equal(active.parentElement!.getAttribute("aria-sort"),direction);
      assert.equal(active.textContent, title + (direction === "ascending" ? " ↑" : " ↓"));
      assert.equal(screen.getByLabelText("Entity").textContent,"N-4");
      assert.equal(!!screen.queryByText("Sorted by column"),!numeric);
    }
  }
  click("Publication order");
  await ready();
  assert.equal(calls.at(-1)?.args.query.sort,undefined);
  assert.ok(screen.queryByText("Publication order") === null);
});

example("equal readings keep their own sign in the grid and selection when sorted", async () => {
  const statements = ["Positive along model Y.", "Absolute sum. Unsigned value with no direction."];
  const rows = statements.map((sign, i) => {
    const item = row(i);
    const cells = [...item.cells, sign];
    cells[2] = i ? "combination:B" : "load_case:A";
    cells[6] = "2.37505";
    cells[8] = "2.375046 mm";
    return { ...item, value: 2.375046, cells, sign };
  });
  const {props, calls} = await client((_, {query}) => page({
    total: 2, columns: [...page().columns, ["sign_convention", "Sign convention"]],
    rows: query.sort ? [...rows].reverse() : rows,
  }));
  render(<ResultsPanel {...props}/>);
  const table = await ready();
  const statement = () => screen.getByLabelText("Sign convention").textContent;
  assert.equal(statement(), statements[0]);
  const unsigned = within(table).getByRole("cell", {name: statements[1]});
  fireEvent.click(unsigned);
  assert.equal(statement(), statements[1]);
  click("Sort by Sign convention");
  const sorted = await ready();
  assert.deepEqual(calls.at(-1)?.args.query.sort, {column: "sign_convention", direction: "ascending"});
  assert.equal(within(sorted).getByRole("columnheader", {name: "Sign convention"}).getAttribute("aria-sort"), "ascending");
  assert.equal(within(sorted).getAllByRole("row")[1].lastElementChild?.textContent, statements[1]);
  assert.equal(statement(), statements[1]);
});
