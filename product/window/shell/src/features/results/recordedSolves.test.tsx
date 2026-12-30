import { act, example, assert, render, screen, waitFor, outcome, view } from "./test/window.js";
import { ResultsPanel } from "./ResultsPanel.js";
import { cleanup } from "@testing-library/react";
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
  const {asked} = await results(() => ({revision:1, states:[{solves:[{saved:true}]},{solves:[{saved:true}]}]}));
  assert.equal(screen.getByLabelText("Recorded solves").textContent,
    "2 recorded solves are kept in this project. Open History to inspect the results.");
  assert.ok(screen.getByText(PROMPT));
  assert.deepEqual(asked().map(call => JSON.parse(call.source).expected), [{model:1}]);
});

example("a project with no recorded solve keeps the ordinary invitation", async () => {
  await results(() => ({revision:1, states:[{solves:[]}]}));
  assert.equal(screen.queryByLabelText("Recorded solves"), null);
  assert.ok(screen.getByText(PROMPT));
});

example("the same Results panel drops the prior count on an empty or damaged replacement", async () => {
  let revision = 1;
  const {emit, again, asked} = await results(() => {
    if (revision === 3) throw Error("It has 2 of its 3 solve records.");
    return {revision, states:[{solves:revision === 2 ? [] : [{saved:true}]}]};
  });
  assert.match(screen.getByLabelText("Recorded solves").textContent!, /1 recorded solve is kept/);
  for (revision of [2, 3]) {
    await act(async () => {
      emit({event:"view", view:view(revision), opened_at:revision});
      again();
    });
    assert.equal(screen.queryByLabelText("Recorded solves"), null);
    if (revision === 2) assert.equal(screen.queryByRole("alert"), null);
    else assert.match(screen.getByRole("alert").textContent!, /2 of its 3 solve records/);
  }
  assert.deepEqual(asked().map(call => JSON.parse(call.source).expected.model), [1, 2, 3]);
});

example("a solve that is only in the open session is never called kept", async () => {
  for (const [saved, text] of [
    [[false], "1 recorded solve is not saved yet. Open History to inspect the results."],
    [[false, false], "2 recorded solves are not saved yet. Open History to inspect the results."],
    [[true, false], "2 recorded solves are kept in this project, but 1 is not saved yet. Open History to inspect the results."],
    [[true, false, false], "3 recorded solves are kept in this project, but 2 are not saved yet. Open History to inspect the results."],
  ] as const) {
    await results(() => ({revision:1, states:[{solves:saved.map(value => ({saved:value}))}]}));
    assert.equal(screen.getByLabelText("Recorded solves").textContent, text);
    cleanup();
  }
});

example("an unreadable history is reported and never taken for an empty one", async () => {
  await results(() => { throw Error("The project file is damaged."); });
  assert.match(screen.getByRole("alert").textContent!, /recorded solves could not be read.*damaged/);
  assert.equal(screen.queryByLabelText("Recorded solves"), null);
});

example("an absent or stale revision cannot supply the count for the open model", async () => {
  for (const revision of [undefined, 2, "1"]) {
    await results(() => ({revision,states:[{solves:[{saved:true}]}]}));
    assert.equal(screen.queryByLabelText("Recorded solves")?.textContent, undefined);
    assert.match(screen.getByRole("alert").textContent!, /recorded solves could not be read.*revision/);
    cleanup();
  }
});

example("a live result takes the place of the notice", async () => {
  const {emit, asked, again} = await results(() => ({revision:1, states:[{solves:[{saved:true}]}]}));
  assert.ok(screen.getByLabelText("Recorded solves"));
  emit({event:"outcome", revision:1, current:true, report:outcome("solve-1", 1)});
  again();
  assert.equal(screen.queryByLabelText("Recorded solves"), null);
  assert.ok(screen.getByLabelText("Result solve"));
  assert.equal(asked().length, 1);
});
