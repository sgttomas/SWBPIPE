import { example, assert, client, render, screen, ready, page, row, fireEvent, click, act } from "../results/test/window.js";
import { ResultsPanel } from "../results/ResultsPanel.js";

example("a save response cannot be attributed to a different table after changing the search", async () => {
  let confirm!: (message: unknown) => void;
  let num=0;
  const {props,calls}=await client((name)=>name==="prepare_result_table"
    ? page({selection:++num,rows:[row(num)]})
    : new Promise(resolve=>{confirm=resolve;}));
  render(<ResultsPanel {...props}/>);
  await ready();
  click("Save CSV");
  fireEvent.change(screen.getByLabelText("Search results"),{target:{value:"2"}});
  await ready();
  await act(async()=>confirm(null));
  assert.ok(screen.queryByText("Save cancelled") === null);
  click("Save CSV");
  assert.equal(calls.at(-1)?.args.selection,2);
  await act(async()=>confirm(null));
  assert.ok(screen.getByText("Save cancelled"));
});
