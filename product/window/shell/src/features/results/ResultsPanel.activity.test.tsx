import { act, assert, click, client, example, fireEvent, outcome, page, ready, render, screen, view, within } from "./test/window.js";
import { Window } from "../../Window.js";
import { service, trial } from "../../test/session.js";
import activity from "../solve/SolvePanel.js";
import results, { ResultsPanel } from "./ResultsPanel.js";

const tables = { prepare_result_table: service("Read tables") };
const finished = (id: string, revision: number) => ({
  event: "outcome", current: true, revision, report: outcome(id, revision),
});

example("open an earlier job directly, then enter Results normally for the newest preview", async () => {
  let identity = { solve: "older", revision: 1, state: "first" };
  const { session, calls, emit } = await trial(tables, () => page({ identity }));
  render(<Window session={session} additions={[activity, results]} />);
  act(() => emit(finished("older", 1)));
  act(() => emit({ event: "view", view: view(2) }));
  act(() => emit(finished("latest", 2)));
  const actions = screen.getAllByRole("button", { name: /View results/ });
  assert.deepEqual(actions.map(button => button.textContent), ["View results", "View results"]);
  click("Panels");
  click("View results for revision 1");
  await ready();
  assert.equal(screen.getByRole("button", {name: "Panels"}).getAttribute("aria-expanded"), "false");
  assert.equal(screen.getByLabelText("Table status").textContent, "Earlier revision");
  assert.ok(document.activeElement === screen.getByLabelText("Result solve"));
  assert.equal((screen.getByLabelText("Result solve") as HTMLSelectElement).value, "older");
  assert.deepEqual(JSON.parse(calls.at(-1)!.source).arguments, {
    solve: "older", revision: 1, units: "stored", query: { filter: {}, offset: 0, limit: 8 },
  });
  assert.equal(JSON.parse(calls.at(-1)!.source).expected.model, 2);
  click("Close panel");
  identity = { solve: "latest", revision: 2, state: "second" };
  click("Panels");
  click("Results");
  await ready();
  assert.equal(screen.getByLabelText("Table status").textContent, "Current revision");
  assert.equal((screen.getByLabelText("Result solve") as HTMLSelectElement).value, "latest");
  assert.ok(document.activeElement !== screen.getByLabelText("Result solve"));
  assert.deepEqual(calls.slice(3).map(call => call.name), ["prepare_result_table", "prepare_result_table"]);
});

example("jobs at one revision have different destinations", async () => {
  const { session, calls, emit } = await trial(tables, () =>
    page({ identity: { solve: "job-B", revision: 1, state: "common" } }));
  render(<Window session={session} additions={[results, activity]} />);
  act(() => emit(finished("job-A", 1)));
  act(() => emit(finished("job-B", 1)));
  act(() => emit(finished("job-C", 1)));
  const job = screen.getByText("job-B").closest("article")!;
  const action = within(job).getByRole("button", {name: "View results for revision 1"});
  assert.equal(action.getAttribute("aria-describedby"), within(job).getByText("Outcome for job-B").id);
  fireEvent.click(action);
  await ready();
  assert.equal(JSON.parse(calls.at(-1)!.source).arguments.solve, "job-B");
  assert.equal((screen.getByLabelText("Result solve") as HTMLSelectElement).value, "job-B");
});

example("a missing destination cannot silently open a different solve", async () => {
  const { props, calls } = await client();
  render(<ResultsPanel {...props} initialSolve="discarded" />);
  assert.equal(calls.length, 0);
  assert.ok(!screen.queryByRole("table"));
  const picker = screen.getByLabelText("Result solve") as HTMLSelectElement;
  assert.equal(picker.value, "");
  assert.equal(picker.selectedOptions[0].label, "Preview unavailable · Choose another solve");
  assert.ok(picker.selectedOptions[0].disabled);
  fireEvent.change(picker, {target: {value: "solve-1"}});
  await ready();
  assert.equal(picker.options.length, 1);
  assert.equal(calls.at(-1)?.args.solve, "solve-1");
});

example("do not open a result while it is being discarded", async () => {
  const { session, emit } = await trial({...tables, discard_solve_preview: service("Release")}, () =>
    new Promise(() => {}));
  render(<Window session={session} additions={[results, activity]} />);
  act(() => emit(finished("retiring", 1)));
  const action = screen.getByRole("button", { name: "View results for revision 1" });
  assert.ok(action.classList.contains("primary"));
  assert.equal(action.getAttribute("type"), "button");
  click("Discard preview retiring");
  assert.ok(action.hasAttribute("disabled"));
  fireEvent.click(action);
  assert.ok(screen.getByRole("complementary", { name: "Solve activity" }));
});

example("a shortcut needs a registered table, its native command and an available preview", async () => {
  for (const [installed, offered] of [[false, true], [true, false], [true, true]]) {
    const { session, emit } = await trial(offered ? tables : {});
    const ui = render(<Window session={session} additions={installed ? [activity, results] : [activity]} />);
    const action = () => screen.queryByRole("button", {name: /View results/});
    act(() => emit({event: "progress", solve: "busy", revision: 1, state: "running"}));
    assert.ok(!action());
    act(() => emit({...finished("busy", 1), report: {...outcome("busy"), result_available: false}}));
    assert.ok(!action());
    act(() => emit(finished("new", 1)));
    assert.equal(!!action(), installed && offered);
    act(() => emit({event: "preview_discarded", solve: "new"}));
    assert.ok(!action());
    ui.unmount();
  }
});
