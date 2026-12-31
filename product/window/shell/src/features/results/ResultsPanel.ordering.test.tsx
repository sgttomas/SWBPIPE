import { assert, click, client, columns, example, page, ready, render } from "./test/window.js";
import { checkOrders } from "./test/wholeTable.js";
import { frameOrder, frameRows } from "./frameOracle.testData.js";
import { ResultsPanel } from "./ResultsPanel.js";

example("changing columns on the last page keeps complete groups and original signed sources", async () => {
  // Why: The native trial publishes RunB before RunA to distinguish sorting from publication order.
  const cases = ["RunB", "RunA", "RunC"];
  const rows = frameRows.map(row => {
    const cells = [...row.cells];
    cells[1] = ["NodeB", "NodeA", "NodeC"][Math.floor(row.ordinal / 2) % 3];
    cells[2] = "load_case:" + cases[row.ordinal % cases.length];
    return { ...row, cells, unit: cells[7] };
  });
  // Why: The reader can put unstated first because the specification leaves frame collation open.
  const frames = [frameOrder.unstated.publication, frameOrder.model.publication, frameOrder.member.publication];
  function groups(column: string) {
    if (column === "frame") return frames;
    const i = columns.findIndex(([key]) => key === column);
    assert.ok(i >= 0, column);
    const labels = [...new Set(rows.map(row => row.cells[i]))];
    if (column === "case" || column === "entity") labels.sort();
    return labels.map(label => rows.filter(row => row.cells[i] === label).map(row => row.ordinal));
  }
  const { props } = await client((_, {query: {sort, offset, limit}}) => {
    let order: readonly number[] = frameOrder.all.publication;
    if (sort) {
      const {column, direction} = sort;
      if (column === "value" || column === "source_value") {
        order = direction === "ascending" ? frameOrder.all.ascending : frameOrder.all.descending;
      } else {
        const keys = groups(column);
        order = (direction === "ascending" ? keys : [...keys].reverse()).flat();
      }
    }
    return page({ offset, total: order.length, rows: order.slice(offset, offset + limit).map(i => rows[i]) });
  });
  render(<ResultsPanel {...props}/>);
  await ready();
  async function sorted(column: string) {
    const shown = [];
    for (const action of ["Sort by " + column, "Next", "Next"]) {
      click(action);
      const table = await ready();
      shown.push(Array.from(table.querySelectorAll("tbody tr"), row =>
        Array.from(row.children, cell => cell.textContent ?? "")));
    }
    return shown;
  }
  for (const [key, title] of columns) {
    const first = await sorted(title), second = await sorted(title);
    const numeric = key === "value" || key === "source_value";
    checkOrders(rows, title, numeric ? second : first, numeric ? first : second);
  }
});
