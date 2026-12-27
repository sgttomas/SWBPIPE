import { example, assert, render, screen, waitFor, outcome } from "./test/window.js";
import { ResultsPanel } from "./ResultsPanel.js";
import { service, trial } from "../../test/session.js";

const offered = {prepare_result_table:service("Table"), read_project_history:service("History")};
const PROMPT = "Run Solve to see results for this model.";

async function results(reply: () => unknown) {
  const started = await trial(offered, name => name === "read_project_history" ? reply() : new Promise(() => {}));
  const panel = () => <ResultsPanel session={started.session} snapshot={started.session.snapshot()} close={() => {}}/>;
  const view = render(panel());
  const asked = () => started.calls.filter(call => call.name === "read_project_history");
  // Why: Comparing the element itself prints the whole page tree on every early poll and can use up the wait.
  await waitFor(() => assert.ok(!document.querySelector('[aria-busy="true"]')));
  return {...started, asked, again:() => view.rerender(panel())};
}

example("an opened project says its recorded solves are kept", async () => {
  const {asked} = await results(() => ({states:[{solves:[{}]},{solves:[{}]}]}));
  assert.equal(screen.getByLabelText("Recorded solves").textContent,
    "2 recorded solves are kept in this project. This version cannot show them yet.");
  assert.ok(screen.getByText(PROMPT));
  assert.deepEqual(asked().map(call => JSON.parse(call.source).expected), [{model:1}]);
});

example("a project with no recorded solve keeps the ordinary invitation", async () => {
  await results(() => ({states:[{solves:[]}]}));
  assert.equal(screen.queryByLabelText("Recorded solves"), null);
  assert.ok(screen.getByText(PROMPT));
});

example("an unreadable history is reported and never taken for an empty one", async () => {
  await results(() => { throw Error("The project file is damaged."); });
  assert.match(screen.getByRole("alert").textContent!, /recorded solves could not be read.*damaged/);
  assert.equal(screen.queryByLabelText("Recorded solves"), null);
});

example("a live result takes the place of the notice", async () => {
  const {emit, asked, again} = await results(() => ({states:[{solves:[{}]}]}));
  assert.ok(screen.getByLabelText("Recorded solves"));
  emit({event:"outcome", revision:1, current:true, report:outcome("solve-1", 1)});
  again();
  assert.equal(screen.queryByLabelText("Recorded solves"), null);
  assert.ok(screen.getByLabelText("Result solve"));
  assert.equal(asked().length, 1);
});
