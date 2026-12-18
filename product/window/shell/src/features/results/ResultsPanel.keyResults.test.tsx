import { example, assert, client, render, screen, ready, click } from "./test/window.js";
import { ResultsPanel } from "./ResultsPanel.js";

example("largest magnitudes are a table order and do not create a separate result summary", async () => {
  const {props,calls}=await client();
  render(<ResultsPanel {...props}/>);
  await ready();
  click("Sort by Value");
  await ready();
  assert.equal(calls.at(-1)?.args.query.sort.direction,"descending");
  assert.ok(screen.getByText("Magnitude within each stored unit. Equal magnitudes keep their original order."));
  assert.ok(screen.queryByText(/Key results|Largest displacement|Maximum stress/) === null);
  assert.equal(screen.getAllByRole("table").length,1);
});
