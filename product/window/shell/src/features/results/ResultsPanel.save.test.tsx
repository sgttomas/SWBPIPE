import { act, assert, click, example, fireEvent, outcome, render, screen, view, within } from "./test/window.js";
import { Window } from "../../Window.js";
import { service, trial } from "../../test/session.js";
import files from "../model-file/ModelDocumentSaveDialog.js";
import activity from "../solve/SolvePanel.js";
import results from "./ResultsPanel.js";

const state = "a".repeat(64);
const save = {revision:2, replaced:true, durability:"synced",
  file:{name:"Study.swbpipe", state, bytes:8192, schema_version:"1.0.0", sha256:"b".repeat(64)}};
const history = (saved:boolean) => ({revision:2, states:[{state, solves:[{solve:"job", saved}]}]});
const count = () => screen.getByLabelText("Recorded solves").textContent!;

async function command(name:string) {
  click("Commands");
  await act(async () => { fireEvent.click(screen.getByRole("menuitem", {name})); });
}

async function mounted(reply: (name:string) => unknown, savedBeforeSolve = false) {
  const {session,emit,calls} = await trial({
    prepare_result_table:service("Table"), read_project_history:service("History"),
    discard_solve_preview:service("Discard"), save_project:service("Save project"),
  }, name => {
    if (name === "discard_solve_preview") {
      const event = {event:"preview_discarded", solve:"job", revision:2, current:true};
      emit(event);
      return event;
    }
    return reply(name);
  });
  emit({event:"view", view:{...view(2),state}});
  render(<Window session={session} additions={[files,activity,results]}/>);
  if (savedBeforeSolve) await command("Save project");
  act(() => emit({event:"outcome", current:true, revision:2, report:outcome("job",2)}));
  await act(async () => { click("Discard preview job"); });
  click("Panels");
  await act(async () => { click("Results"); });
  const panel = screen.getByRole("complementary", {name:"Results"});
  const reads = () => calls.filter(call => call.name === "read_project_history");
  return {panel, reads, session};
}

example("saving a recorded solve refreshes the open Results notice without a new model revision", async () => {
  let saved = false;
  const {panel, reads, session} = await mounted(name => {
    if (name === "read_project_history") return history(saved);
    assert.equal(name, "save_project");
    saved = true;
    return save;
  });
  const before = session.snapshot();
  assert.match(count(), /1 recorded solve is not saved yet/);
  await command("Save project");
  assert.match(within(screen.getByRole("banner")).getByRole("status").textContent!, /Saved project, revision 2/);
  assert.ok(panel.isConnected);
  assert.ok(session.snapshot() === before);
  assert.match(count(), /1 recorded solve is kept in this project/);
  assert.deepEqual(reads().map(call => JSON.parse(call.source).expected), [{model:2},{model:2}]);
});

example("cancelled and refused saves leave the same recorded solve unsaved", async () => {
  let attempt = 0;
  const {reads} = await mounted(name => {
    if (name === "read_project_history") return history(false);
    if (++attempt === 1) return save;
    if (attempt === 2) return null;
    throw Error("Nothing was saved.");
  }, true);
  const before = count();
  assert.match(before, /not saved yet/);
  await command("Save project");
  assert.equal(within(screen.getByRole("banner")).getByRole("status").textContent, "Save cancelled");
  assert.equal(count(), before);
  await command("Save project");
  assert.match(screen.getByRole("alert").textContent!, /Nothing was saved/);
  assert.equal(count(), before);
  assert.equal(reads().length, 1);
});

example("a late history reply cannot undo the refresh after an uncertain folder sync", async () => {
  let finish!: (value:unknown) => void;
  const pending = new Promise(resolve => { finish=resolve; });
  let saved = false;
  const {reads} = await mounted(name => {
    if (name === "read_project_history") return saved ? history(true) : pending;
    saved = true;
    return {...save, durability:"uncertain"};
  });
  await command("Save project");
  assert.match(screen.getByRole("alert").textContent!, /folder sync is unconfirmed/);
  await act(async () => { finish(history(false)); });
  assert.match(count(), /kept in this project/);
  assert.equal(reads().length, 2);
});
