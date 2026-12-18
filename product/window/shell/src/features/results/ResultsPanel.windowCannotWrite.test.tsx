import { example, assert, client, render, screen, ready, click, page, receipt } from "./test/window.js";
import { ResultsPanel } from "./ResultsPanel.js";

example("the window supplies the prepared identity and no output bytes or destination", async () => {
  const {props,calls}=await client(name => name==="save_result_table"?receipt:page());
  render(<ResultsPanel {...props}/>);
  await ready();
  click("Save CSV");
  await screen.findByText("Saved 1 row to Results.csv");
  assert.deepEqual(calls.at(-1),{name:"save_result_table",args:{solve:"solve-1",revision:2,selection:3}});
  assert.equal(calls.length,2);
});
