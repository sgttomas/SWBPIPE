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
