import { test } from "node:test";
import { assert, click, client, columns, example, page, ready, render } from "./test/window.js";
import { checkOrders } from "./test/wholeTable.js";
import { frameOrder, frameRows } from "./frameOracle.testData.js";
import { ResultsPanel } from "./ResultsPanel.js";

const pages = (indices: readonly number[]) => [0, 8, 16].map(start =>
  indices.slice(start, start + 8).map(i => frameRows[i].cells));

example("changing columns on the last page keeps complete groups and original signed sources", async () => {
  // Supply the same three similar case labels as the native trial. The remaining
  // cells, including missing numbers and axes, come from the supplied fixture.
  const cases = ["RunB", "RunA", "RunC"];
  const rows = frameRows.map(row => {
    const cells = [...row.cells];
    cells[2] = "load_case:" + cases[row.ordinal % cases.length];
    return { ...row, cells };
  });
  // Group in first-seen order wherever the specification leaves collation open.
  // Put unstated first for Frame to distinguish it from the initial model row.
  const frames = [frameOrder.unstated.publication, frameOrder.model.publication, frameOrder.member.publication];
  function groups(column: string) {
    if (column === "frame") return frames;
    const i = columns.findIndex(([key]) => key === column);
    assert.ok(i >= 0, column);
    const labels = [...new Set(rows.map(row => row.cells[i]))];
    if (column === "case") labels.sort();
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

test("the whole-table comparison rejects a false match, repetition, omission, a split group and a reordered tie", () => {
  const {ascending, descending} = frameOrder.all;
  const up = pages(ascending), down = pages(descending);
  checkOrders(frameRows, "Value", up, down);
  const foreign = pages(descending);
  foreign[0][0] = foreign[0][0].map((cell, i) => i === 10 ? "outside-the-selection" : cell);
  assert.throws(() => checkOrders(frameRows, "Value", up, foreign), /unexpected or repeated row/);
  const repeated = pages(descending);
  repeated[1][0] = repeated[0][7];
  assert.throws(() => checkOrders(frameRows, "Value", up, repeated), /repeated row/);
  assert.throws(() => checkOrders(frameRows, "Value", up, down.slice(0, 2)), /missing or extra pages/);
  assert.throws(() => checkOrders(frameRows, "Frame", up, down), /split Frame group/);
  const swapped = [...descending];
  [swapped[6], swapped[7]] = [swapped[7], swapped[6]];
  assert.throws(() => checkOrders(frameRows, "Value", up, pages(swapped)), assert.AssertionError);
});
