import { assert, click, client, example, fireEvent, page, ready, render, row, screen } from "./test/window.js";
import { frameOrder, frameRows } from "./frameOracle.testData.js";
import { ResultsPanel } from "./ResultsPanel.js";

example("frame and magnitude requests start at the first row and keep the reader's order across pages", async () => {
  const { props, calls } = await client((_, { query }) => {
    const frame: keyof typeof frameOrder = query.filter.frame ?? "all";
    const order: keyof typeof frameOrder.all = query.sort?.direction ?? "publication";
    const ordinals = frameOrder[frame][order];
    const { offset, limit } = query;
    return page({ offset, total: ordinals.length,
      rows: ordinals.slice(offset, offset + limit).map(index => frameRows[index]) });
  });
  render(<ResultsPanel {...props}/>);

  async function wholeTable(frame: keyof typeof frameOrder, order: keyof typeof frameOrder.all) {
    const expected = frameOrder[frame][order];
    for (let offset = 0; offset < expected.length; offset += 8) {
      if (offset) click("Next");
      const table = await ready();
      assert.deepEqual(calls.at(-1)?.args.query, {
        offset, limit: 8, filter: frame === "all" ? {} : { frame },
        ...(order === "publication" ? {} : { sort: { column: "value", direction: order } }),
      });
      assert.deepEqual(Array.from(table.querySelectorAll("tbody tr"), tr =>
        Array.from(tr.children, cell => cell.textContent)),
      expected.slice(offset, offset + 8).map(index => frameRows[index].cells));
      assert.equal(screen.getByText("Next").hasAttribute("disabled"), offset + 8 >= expected.length);
    }
  }

  await wholeTable("all", "publication");
  click("Sort by Value");
  await wholeTable("all", "descending");
  click("This frame");
  await wholeTable("model", "descending");
  click("Sort by Value");
  await wholeTable("model", "ascending");
  click("Publication order");
  await wholeTable("model", "publication");
  click("Clear frame filter");
  await wholeTable("all", "publication");
  click("Previous");
  await ready();
  fireEvent.click(screen.getByText("row-14", { selector: "td" }));
  click("This frame");
  await wholeTable("member", "publication");
  click("Reset");
  await ready();
  fireEvent.click(screen.getByText("row-2", { selector: "td" }));
  click("This frame");
  await wholeTable("unstated", "publication");
  assert.equal(screen.getByLabelText("Frame filter").textContent, "unstated");
  assert.equal(screen.getByLabelText("Location").textContent, "Unstated");
});

example("an empty intersection still lets the person clear just the frame or reset the entire view", async () => {
  const reading = row();
  const cells = [...reading.cells];
  cells[4] = "'+axes";
  const { props, calls } = await client((_, { query: { filter } }) =>
    filter.text && filter.frame ? page({ total: 0, rows: [] }) : page({ rows: [{ ...reading, cells }] }));
  render(<ResultsPanel {...props}/>);
  await ready();
  click("This case");
  await ready();
  click("Sort by Frame");
  await ready();
  click("This frame");
  await ready();
  const search = screen.getByLabelText("Search results");
  fireEvent.change(search, { target: { value: "  TiP  " } });
  await ready();
  const sort = { column: "frame", direction: "ascending" };
  const filter = { case: "load_case:A", text: "  TiP  " };
  assert.deepEqual(calls.at(-1)?.args.query, { offset: 0, limit: 8, sort, filter: { ...filter, frame: "+axes" } });
  assert.ok(screen.getByText("No matching rows"));
  assert.equal(screen.getByLabelText("Frame filter").textContent, "+axes");
  click("Clear frame filter");
  await ready();
  assert.deepEqual(calls.at(-1)?.args.query, { offset: 0, limit: 8, sort, filter });
  click("This frame");
  await ready();
  click("Reset");
  await ready();
  assert.deepEqual(calls.at(-1)?.args.query, { offset: 0, limit: 8, filter: {} });
  assert.equal(screen.queryByLabelText("Frame filter"), null);
});
